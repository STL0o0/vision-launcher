//! Vision's server, as far as Live POV needs it: it carries the question, the answer and the
//! addresses between two players, and says who they are. Nobody is asked before the mod is on.
use serde_json::{Value as Json, json};
use std::{
    io::ErrorKind,
    net::TcpStream,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, TryRecvError, channel},
    },
    time::{Duration, Instant},
};
use tungstenite::{Error, Message, WebSocket, client::IntoClientRequest, stream::MaybeTlsStream};

/// Where it is; another one for tests.
pub fn server() -> String {
    std::env::var("VISION_SERVER").unwrap_or_else(|_| "https://vision.stl0o0.workers.dev".into())
}

pub type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

/// Opens a WebSocket at `path`. Reading it waits `patience` at most.
pub fn socket(path: &str, token: Option<&str>, patience: Duration) -> Result<Socket, String> {
    let url = format!("{}{path}", server().replacen("http", "ws", 1));
    let mut request = url.as_str().into_client_request().map_err(|e| e.to_string())?;
    let headers = request.headers_mut();
    headers.insert("user-agent", tungstenite::http::HeaderValue::from_static("Vision"));
    if let Some(token) = token {
        headers.insert("authorization", format!("Bearer {token}").parse().map_err(|_| "a strange token")?);
    }
    let (host, port) = (request.uri().host().unwrap_or_default().to_owned(), request.uri().port_u16());
    let port = port.unwrap_or(if url.starts_with("wss") { 443 } else { 80 });
    let addresses = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port)).map_err(|e| e.to_string())?;
    let stream = addresses.into_iter().find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(6)).ok()).ok_or("the server doesn't answer")?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(10)));
    let _ = stream.set_nodelay(true);
    let (socket, _) = tungstenite::client_tls(request, stream).map_err(|e| match e {
        tungstenite::HandshakeError::Failure(Error::Http(answer)) => format!("HTTP {}", answer.status().as_u16()),
        other => other.to_string(),
    })?;
    // On this very one: Windows keeps the time for each copy of a stream.
    let stream = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::Rustls(stream) => &stream.sock,
        _ => return Err("a strange stream".into()),
    };
    stream.set_read_timeout(Some(patience)).map_err(|e| e.to_string())?;
    Ok(socket)
}

fn waits(error: &Error) -> bool {
    matches!(error, Error::Io(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
}

/// The next message; `None` when there is none yet.
pub fn read(socket: &mut Socket) -> Result<Option<Message>, String> {
    match socket.read() {
        Ok(message) => Ok(Some(message)),
        Err(error) if waits(&error) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

/// Whether `message` is on its way.
pub fn sent(socket: &mut Socket, message: Message) -> bool {
    let sent = socket.send(message);
    sent.is_ok() || sent.is_err_and(|e| waits(&e))
}

/// What shows the server who the player is, made from the `nonce` it gives (see `server/worker.js`).
pub type Badge = Arc<dyn Fn(&str) -> Option<Json> + Send + Sync>;

/// What came from the server.
#[derive(Debug)]
pub enum Came {
    /// It is there, and this is the token for it.
    Up(String),
    Down(&'static str),
    Say { from: u128, say: Json },
}

/// The connection to the server, on a thread of its own until this is dropped.
pub struct Post {
    go: Sender<String>,
    pub came: Receiver<Came>,
}

impl Post {
    pub fn start(badge: Badge) -> Self {
        let ((go, out), (tell, came)) = (channel(), channel());
        let _ = std::thread::Builder::new().name("vision-pov-post".into()).spawn(move || run(&badge, &out, &tell));
        Self { go, came }
    }
    pub fn say(&self, to: u128, say: Json) {
        self.sender()(to, say);
    }
    /// The same for a thread.
    pub fn sender(&self) -> impl Fn(u128, Json) + Send + 'static {
        let go = self.go.clone();
        move |to, say| drop(go.send(json!({"to": format!("{to:032x}"), "say": say}).to_string()))
    }
}

/// What the server is shown (`login` in `server/worker.js`): the account, its key with Mojang's word
/// for it, and the proof that the key is here.
pub fn badge(who: u128, until: i64, key: &[u8], by: &[u8], nonce: &str, proof: &[u8]) -> Json {
    json!({"who": format!("{who:032x}"), "until": until, "key": base64(key), "by": base64(by), "nonce": nonce, "proof": base64(proof)})
}

fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for three in bytes.chunks(3) {
        let all = three.iter().fold(0u32, |all, b| all << 8 | u32::from(*b)) << (8 * (3 - three.len()));
        for i in 0..4 {
            out.push(if i <= three.len() { LETTERS[(all >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Another player than the one signed in, for tests with a server of their own.
pub(crate) fn stand_in() -> Option<u128> {
    u128::from_str_radix(std::env::var("VISION_POV_TOKEN").ok()?.split('.').next()?, 16).ok()
}

fn token(badge: &Badge) -> Option<String> {
    if let Ok(token) = std::env::var("VISION_POV_TOKEN") {
        return Some(token);
    }
    let nonce = vision_net::json(&format!("{}/pov/nonce", server()))?;
    let badge = badge(nonce["nonce"].as_str()?)?;
    let answer = vision_net::post_json(&format!("{}/pov/login", server()), &badge)?;
    Some(answer["token"].as_str()?.to_owned())
}

/// Often enough that no router forgets the connection.
const PING: Duration = Duration::from_secs(45);
/// How quickly an answer leaves, and how often the thread wakes for nothing.
const LOOK: Duration = Duration::from_millis(100);

fn run(badge: &Badge, out: &Receiver<String>, tell: &Sender<Came>) {
    let mut wait = Duration::from_secs(5);
    let mut known: Option<(String, Instant)> = None;
    loop {
        known.take_if(|(_, since)| since.elapsed() > Duration::from_secs(11 * 3600));
        if known.is_none() {
            known = token(badge).map(|t| (t, Instant::now()));
        }
        let mut pause = wait;
        let why = match &known {
            None => "Vision's server doesn't know you yet. Live POV needs a Microsoft account that is signed in.",
            Some((token, _)) => match socket("/pov/hub", Some(token), LOOK) {
                Ok(mut socket) => {
                    if tell.send(Came::Up(token.clone())).is_err() {
                        return;
                    }
                    let since = Instant::now();
                    match carry(&mut socket, out, tell) {
                        Ended::Dropped => {
                            let _ = socket.close(None);
                            let _ = socket.flush();
                            return;
                        }
                        Ended::Elsewhere => {
                            pause = Duration::from_secs(600);
                            "Live POV is on in another Minecraft of yours."
                        }
                        Ended::Lost => {
                            if since.elapsed() > Duration::from_secs(60) {
                                (wait, pause) = (Duration::from_secs(5), Duration::from_secs(5));
                            }
                            "Vision's server can't be reached."
                        }
                    }
                }
                Err(error) => {
                    log::info!("Live POV: {error}");
                    if error == "HTTP 401" {
                        known = None;
                    }
                    "Vision's server can't be reached."
                }
            },
        };
        if tell.send(Came::Down(why)).is_err() {
            return;
        }
        wait = (wait * 2).min(Duration::from_secs(300));
        let end = Instant::now() + pause;
        while Instant::now() < end {
            // What is asked meanwhile can't be sent.
            match out.try_recv() {
                Err(TryRecvError::Disconnected) => return,
                _ => std::thread::sleep(Duration::from_millis(200)),
            }
        }
    }
}

enum Ended {
    Dropped,
    Elsewhere,
    Lost,
}

fn carry(socket: &mut Socket, out: &Receiver<String>, tell: &Sender<Came>) -> Ended {
    let mut pinged = Instant::now();
    loop {
        loop {
            match out.try_recv() {
                Ok(text) => {
                    if !sent(socket, Message::text(text)) {
                        return Ended::Lost;
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return Ended::Dropped,
            }
        }
        if pinged.elapsed() > PING {
            pinged = Instant::now();
            if !sent(socket, Message::text("ping")) {
                return Ended::Lost;
            }
        }
        match read(socket) {
            Ok(Some(Message::Text(text))) => {
                let Some(came) = heard(&text) else { continue };
                if tell.send(came).is_err() {
                    return Ended::Dropped;
                }
            }
            Ok(Some(Message::Close(why))) => {
                return if why.is_some_and(|w| u16::from(w.code) == 4000) { Ended::Elsewhere } else { Ended::Lost };
            }
            Ok(_) => {}
            Err(_) => return Ended::Lost,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The real server, over TLS: an answer comes at once, and waiting for none takes no longer
    /// than it may.
    #[test]
    #[ignore = "needs the internet"]
    fn the_real_server_answers() {
        let mut socket = socket("/here", None, Duration::from_millis(20)).unwrap();
        let start = Instant::now();
        assert_eq!(read(&mut socket), Ok(None));
        assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
        assert!(sent(&mut socket, Message::text("ping")));
        let start = Instant::now();
        loop {
            match read(&mut socket).unwrap() {
                Some(Message::Text(text)) => break assert_eq!(text.as_str(), "pong"),
                _ => assert!(start.elapsed() < Duration::from_secs(3)),
            }
        }
        eprintln!("there and back in {:?}", start.elapsed());
    }

    #[test]
    fn bytes_become_letters() {
        for (bytes, text) in [(&b""[..], ""), (b"f", "Zg=="), (b"fo", "Zm8="), (b"foo", "Zm9v"), (b"foob", "Zm9vYg=="), (&[0xFF, 0xEF], "/+8=")] {
            assert_eq!(base64(bytes), text);
        }
    }
}

fn heard(text: &str) -> Option<Came> {
    let json: Json = serde_json::from_str(text).ok()?;
    let from = u128::from_str_radix(json["from"].as_str()?, 16).ok()?;
    Some(Came::Say { from, say: json["say"].clone() })
}
