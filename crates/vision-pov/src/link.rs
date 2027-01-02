//! The way between two players: straight from one to the other when their networks let them, else
//! through Vision's server. Either way only the two can read what goes over it.
use crate::post;
use horizon_friends::{
    crypto::{self, Frame, Role, SecureReader, SecureWriter},
    deadline, direct,
    reach::{self, Reach},
    stun,
};
use std::{
    io::{self, Read, Write},
    net::{IpAddr, Shutdown, SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::{Receiver, RecvTimeoutError, Sender, SyncSender, channel, sync_channel},
    },
    time::{Duration, Instant},
};
use tungstenite::Message;

/// How long they try to reach each other directly. A router takes a few seconds to open a port.
const RACE: Duration = Duration::from_secs(9);
const USE: &[u8] = b"use";
const MAX_STREAMS: usize = 16;

/// What both know of the way before they look for it.
#[derive(Clone, Debug)]
pub struct Plan {
    pub role: Role,
    /// 32 hex digits, another for each time.
    pub session: String,
    pub secret: String,
    /// Neither wants to hide their address from the other.
    pub direct: bool,
    /// For Vision's server, when there is no direct way.
    pub token: String,
}

type Reading = SecureReader<Box<dyn Read + Send>>;
type Writing = SecureWriter<Box<dyn Write + Send>>;

pub struct Link {
    pub read: Reading,
    pub write: Writing,
    pub direct: bool,
    pub close: Box<dyn Fn() + Send + Sync>,
    /// The port the router opened, closed again with this.
    pub port: Opened,
}

#[derive(Default)]
pub struct Opened(Option<Reach>);

impl Drop for Opened {
    fn drop(&mut self) {
        if let Some(mut reach) = self.0.take() {
            // The router may take its time.
            let _ = std::thread::Builder::new().name("vision-pov-port".into()).spawn(move || reach.release());
        }
    }
}

struct Both<R, W>(R, W);
impl<R: Read, W> Read for Both<R, W> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}
impl<R, W: Write> Write for Both<R, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.1.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.1.flush()
    }
}

/// Agrees on a key and turns both ends into ones only the two can read.
fn secure(read: Box<dyn Read + Send>, write: Box<dyn Write + Send>, plan: &Plan) -> io::Result<(Reading, Writing)> {
    let mut both = Both(read, write);
    let key = crypto::exchange(&mut both, &plan.secret, &plan.session, number(&plan.session))?;
    crypto::secure(both.0, both.1, &key, plan.role)
}

fn number(session: &str) -> u64 {
    session.get(..16).and_then(|s| u64::from_str_radix(s, 16).ok()).unwrap_or_default()
}

/// Whether tests run both ends on one computer.
fn alone() -> bool {
    std::env::var_os("VISION_POV_LOOPBACK").is_some()
}

/// Nobody gets this computer to call itself.
fn callable(address: &SocketAddr) -> bool {
    let ip = address.ip();
    let odd = ip.is_unspecified() || ip.is_multicast() || matches!(ip, IpAddr::V4(v4) if v4.is_broadcast() || v4.is_link_local());
    address.port() >= 1024 && !odd && (alone() || !ip.is_loopback())
}

/// Finds a way. The other's addresses come from `theirs`, and this one's go to `tell`.
pub fn connect(plan: &Plan, theirs: &Receiver<Vec<SocketAddr>>, tell: impl Fn(Vec<SocketAddr>) + Send + 'static, stop: &AtomicBool) -> Result<Link, String> {
    if plan.direct
        && let Some(link) = straight(plan, theirs, tell, stop)
    {
        return Ok(link);
    }
    if stop.load(Relaxed) {
        return Err("stopped".into());
    }
    relayed(plan).map_err(|error| {
        log::info!("Live POV: no way through the server either: {error}");
        "You two can't reach each other right now.".into()
    })
}

fn straight(plan: &Plan, theirs: &Receiver<Vec<SocketAddr>>, tell: impl Fn(Vec<SocketAddr>) + Send + 'static, stop: &AtomicBool) -> Option<Link> {
    let (listeners, port) = direct::listen(0).ok()?;
    let end = Instant::now() + RACE;
    let session = number(&plan.session);
    let (over, (raw, came)) = (Arc::new(AtomicBool::new(false)), channel::<TcpStream>());
    direct::accept(listeners, session, end, over.clone(), raw.clone());
    // What is known at once goes first; the router's answer comes later.
    tell(reach::interface_addresses(alone()).into_iter().map(|ip| SocketAddr::new(ip, port)).collect());
    let (reached, reach) = channel();
    let look = move || {
        let options = reach::Options { map_port: !alone(), stun: if alone() { Vec::new() } else { stun::servers_from_env() }, loopback: alone() };
        let found = Reach::discover(port, &options);
        tell(found.endpoints());
        // Nobody waits for it any more: the port is closed right away.
        let _ = reached.send(Opened(Some(found)));
    };
    let _ = std::thread::Builder::new().name("vision-pov-reach".into()).spawn(look);
    let (safe, done) = channel::<(Reading, Writing, TcpStream)>();
    let (mut tried, mut called) = (0, Vec::new());
    let won = loop {
        if stop.load(Relaxed) || Instant::now() >= end {
            break None;
        }
        for addresses in theirs.try_iter() {
            let new: Vec<SocketAddr> = addresses.into_iter().filter(|a| callable(a) && !called.contains(a)).take(16_usize.saturating_sub(called.len())).collect();
            called.extend(&new);
            direct::dial(Some(port), new, session, end, over.clone(), raw.clone());
        }
        if let Ok(stream) = came.try_recv()
            && tried < MAX_STREAMS
        {
            tried += 1;
            let (plan, safe) = (plan.clone(), safe.clone());
            let check = move || {
                let limit = deadline(&stream, Duration::from_secs(6)).ok()?;
                let _ = stream.set_nodelay(true);
                let (read, write) = (stream.try_clone().ok()?, stream.try_clone().ok()?);
                // On each of them: Windows keeps the time for each copy of a stream.
                let _ = read.set_read_timeout(Some(QUIET));
                let _ = write.set_write_timeout(Some(QUIET));
                let (mut read, write) = secure(Box::new(read), Box::new(write), &plan).ok()?;
                // The guest says which one it is.
                if plan.role == Role::Host && !matches!(read.read_frame(), Ok(Some(Frame::Control(c))) if c == USE) {
                    return None;
                }
                drop(limit);
                safe.send((read, write, stream)).ok()
            };
            let _ = std::thread::Builder::new().name("vision-pov-check".into()).spawn(check);
        }
        match done.recv_timeout(Duration::from_millis(30)) {
            Ok((read, mut write, stream)) => {
                if plan.role == Role::Host || write.write_control(USE).is_ok() {
                    break Some((read, write, stream));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break None,
        }
    };
    over.store(true, Relaxed);
    let (read, write, stream) = won?;
    let close = move || drop(stream.shutdown(Shutdown::Both));
    Some(Link { read, write, direct: true, close: Box::new(close), port: reach.try_recv().unwrap_or_default() })
}

/// Who says nothing for this long is gone.
const QUIET: Duration = Duration::from_secs(15);

struct FromServer(Receiver<Vec<u8>>, io::Cursor<Vec<u8>>);
impl Read for FromServer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            let got = self.1.read(buf)?;
            if got > 0 || buf.is_empty() {
                return Ok(got);
            }
            match self.0.recv_timeout(QUIET) {
                Ok(bytes) => self.1 = io::Cursor::new(bytes),
                Err(RecvTimeoutError::Timeout) => return Err(io::ErrorKind::TimedOut.into()),
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
            }
        }
    }
}

struct ToServer(SyncSender<Vec<u8>>);
impl Write for ToServer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.send(buf.to_vec()).map_err(|_| io::ErrorKind::BrokenPipe)?;
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn relayed(plan: &Plan) -> Result<Link, String> {
    let side = if plan.role == Role::Host { "host" } else { "guest" };
    let mut socket = post::socket(&format!("/pov/relay?id={}&side={side}", plan.session), Some(&plan.token), Duration::from_millis(4))?;
    let (came, from): (Sender<Vec<u8>>, _) = channel();
    let (to, go) = sync_channel::<Vec<u8>>(64);
    let over = Arc::new(AtomicBool::new(false));
    let ends = over.clone();
    let carry = move || {
        // Ends with either side, and when the server ends it.
        'on: while !ends.load(Relaxed) {
            for _ in 0..64 {
                // Small pieces go together: the server counts messages.
                let Some(mut bytes) = go.try_iter().next() else { break };
                while bytes.len() < 48 * 1024
                    && let Ok(more) = go.try_recv()
                {
                    bytes.extend(more);
                }
                if !post::sent(&mut socket, Message::binary(bytes)) {
                    break 'on;
                }
            }
            match post::read(&mut socket) {
                Ok(Some(Message::Binary(bytes))) if came.send(bytes.to_vec()).is_err() => break,
                Ok(Some(Message::Close(_))) | Err(_) => break,
                Ok(_) => {}
            }
        }
        let _ = socket.close(None);
        let _ = socket.flush();
    };
    std::thread::Builder::new().name("vision-pov-relay".into()).spawn(carry).map_err(|e| e.to_string())?;
    let close = move || over.store(true, Relaxed);
    let made = secure(Box::new(FromServer(from, io::Cursor::default())), Box::new(ToServer(to)), plan);
    if made.is_err() {
        close();
    }
    let (read, write) = made.map_err(|e| e.to_string())?;
    Ok(Link { read, write, direct: false, close: Box::new(close), port: Opened::default() })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn pair() -> (Link, Link) {
        // SAFETY of the tests: every one that connects wants it set.
        let plan = |role| Plan { role, session: "00112233445566778899aabbccddeeff".into(), secret: "a secret".into(), direct: true, token: String::new() };
        let ((a, from_a), (b, from_b)) = (channel(), channel());
        let guest = std::thread::spawn(move || connect(&plan(Role::Guest), &from_a, move |at| drop(b.send(at)), &AtomicBool::new(false)));
        let host = connect(&plan(Role::Host), &from_b, move |at| drop(a.send(at)), &AtomicBool::new(false)).unwrap();
        (host, guest.join().unwrap().unwrap())
    }

    #[test]
    fn nobody_makes_this_computer_call_itself() {
        for bad in ["127.0.0.1:5000", "0.0.0.0:5000", "224.0.0.1:5000", "192.168.1.2:80", "[::1]:5000", "169.254.1.1:5000"] {
            assert!(!callable(&bad.parse().unwrap()), "{bad}");
        }
        assert!(callable(&"192.168.1.2:5000".parse().unwrap()));
        assert!(callable(&"8.8.8.8:25000".parse().unwrap()));
    }

    /// With a server of our own: `VISION_SERVER=http://127.0.0.1:8796 VISION_POV_TOKEN=... cargo
    /// test -p vision-pov -- --ignored`. The token is one of `server/test.mjs`.
    #[test]
    #[ignore = "needs the server"]
    fn the_server_carries_what_can_not_go_straight() {
        let token = std::env::var("VISION_POV_TOKEN").unwrap();
        let session = format!("{:032x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos());
        let plan = move |role| Plan { role, session: session.clone(), secret: "a secret".into(), direct: false, token: token.clone() };
        let other = plan.clone();
        let (_a, nothing) = channel();
        let guest = std::thread::spawn(move || connect(&other(Role::Guest), &nothing, |_| (), &AtomicBool::new(false)).map_err(|e| eprintln!("guest: {e}")).unwrap());
        let (_b, nothing) = channel();
        let mut host = connect(&plan(Role::Host), &nothing, |_| (), &AtomicBool::new(false)).unwrap();
        let mut guest = guest.join().unwrap();
        assert!(!host.direct && !guest.direct);
        let start = Instant::now();
        host.write.write_data(&[7; 400_000]).unwrap();
        let mut got = 0;
        while got < 400_000 {
            match guest.read.read_frame().unwrap() {
                Some(Frame::Data(bytes)) => got += bytes.len(),
                _ => panic!("something else"),
            }
        }
        eprintln!("400 KB took {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(3));
        guest.write.write_control(b"got").unwrap();
        assert!(matches!(host.read.read_frame().unwrap(), Some(Frame::Control(c)) if c == b"got"));
        (host.close)();
        assert!(!matches!(guest.read.read_frame(), Ok(Some(_))));
    }

    #[test]
    fn two_on_one_network_find_each_other() {
        if reach::interface_addresses(false).is_empty() {
            eprintln!("no network here: skipped");
            return;
        }
        let (mut host, mut guest) = pair();
        assert!(host.direct && guest.direct);
        host.write.write_data(&[7; 40_000]).unwrap();
        let mut got = 0;
        while got < 40_000 {
            match guest.read.read_frame().unwrap() {
                Some(Frame::Data(bytes)) => got += bytes.len(),
                _ => panic!("something else"),
            }
        }
        (host.close)();
        assert!(!matches!(guest.read.read_frame(), Ok(Some(_))));
    }
}
