//! Going on as another account without starting the game again. Who there is and their logins come
//! from the Launcher that started the game: it is run once more, without a window, and answers on
//! its output. The login comes first. Only when it is there is the world left and the account
//! changed, so whatever goes wrong before leaves everything as it was.
use super::{Game, vision_hub::with, vision_menus, vision_wardrobe};
use horizon_client::{
    auth::{self, AuthSession},
    telemetry, title,
};
use serde_json::Value;
use std::{
    cell::RefCell,
    io::Read,
    process::{Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};
use vision_client::screens::{Account, Ask, Switching};

/// A login that is not there after this long is not coming.
const PATIENCE: Duration = Duration::from_secs(45);

type Said = Receiver<Result<Value, String>>;

#[derive(Default)]
struct State {
    looked: bool,
    /// Id, name and whether they have to sign in again.
    list: Vec<(String, String, bool)>,
    list_comes: Option<Said>,
    /// Who was asked for, and their login on its way.
    login_comes: Option<(String, Said)>,
    /// The login, until the world is closed.
    login: Option<AuthSession>,
    switching: Switching,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

fn state<T>(what: impl FnOnce(&mut State) -> T) -> T {
    STATE.with_borrow_mut(what)
}

/// Asks the Launcher away from the frame. Nothing it says is ever written down.
fn launcher(args: &[&str]) -> Option<Said> {
    let mut command = Command::new(std::env::var_os("VISION_LAUNCHER")?);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(NO_WINDOW);
    }
    let (send, comes) = channel();
    let ask = move || {
        let _ = send.send(run(command));
    };
    std::thread::Builder::new().name("Launcher accounts".into()).spawn(ask).ok()?;
    Some(comes)
}

fn run(mut command: Command) -> Result<Value, String> {
    let failed = || "The Launcher did not answer.".to_owned();
    let mut child = command.spawn().map_err(|_| "The Launcher could not be found.".to_owned())?;
    let mut out = child.stdout.take().ok_or_else(failed)?;
    let (send, comes) = channel();
    // By itself: a program that hangs leaves its output open.
    let _ = std::thread::Builder::new().name("Launcher answer".into()).spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        let _ = send.send(text);
    });
    let text = comes.recv_timeout(PATIENCE);
    if text.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let text = text.map_err(|_| failed())?;
    let said: Value = serde_json::from_str(text.trim()).map_err(|_| failed())?;
    match said["error"].as_str() {
        Some(error) => Err(error.to_owned()),
        None => Ok(said),
    }
}

/// What `said` lists.
fn listed(said: &Value) -> Vec<(String, String, bool)> {
    let accounts = said["accounts"].as_array().into_iter().flatten();
    let one = |a: &Value| {
        let text = |key: &str| a[key].as_str().map(str::to_owned);
        Some((text("id")?, text("name")?, a["signed_out"] == true))
    };
    accounts.filter_map(one).collect()
}

/// The login of the account `of`, and nobody else's.
fn login(said: &Value, of: &str) -> Result<AuthSession, String> {
    let wrong = || "The Launcher gave no login for that account.".to_owned();
    let session = AuthSession::parse(&said.to_string()).map_err(|_| wrong())?;
    (Some(session.uuid) == auth::parse_uuid(of)).then_some(session).ok_or_else(wrong)
}

fn come(said: &Said) -> Option<Result<Value, String>> {
    match said.try_recv() {
        Ok(said) => Some(said),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("The Launcher did not answer.".into())),
    }
}

fn look() {
    state(|s| {
        s.looked = true;
        if s.list_comes.is_none() {
            s.list_comes = launcher(&["--accounts"]);
        }
    });
}

/// Who can play, for the menus, and how far it is with one of them.
pub(super) fn shown() -> (Vec<Account>, Switching) {
    if state(|s| !s.looked) {
        look();
    }
    let now = auth::current().map(|session| session.uuid);
    state(|s| {
        let account = |(id, name, signed_out): &(String, String, bool)| Account {
            id: id.clone(),
            name: name.clone(),
            here: now.is_some() && auth::parse_uuid(id) == now,
            signed_out: *signed_out,
        };
        (s.list.iter().map(account).collect(), s.switching.clone())
    })
}

/// Another menu shows: what went wrong in the last one was read there.
pub(super) fn another_menu() {
    state(|s| {
        if matches!(s.switching, Switching::Failed(_)) {
            s.switching = Switching::No;
        }
    });
}

/// Does what the menus ask about accounts. Whether it was about them.
pub(super) fn asked(ask: &Ask) -> bool {
    match ask {
        Ask::Accounts => look(),
        Ask::Account(id) => state(|s| {
            let name = s.list.iter().find(|a| a.0 == *id).map_or("them", |a| &a.1).to_owned();
            s.login = None;
            s.login_comes = launcher(&["--session", id]).map(|comes| (id.clone(), comes));
            s.switching = match s.login_comes {
                Some(_) => Switching::Busy(name),
                None => Switching::Failed("The Launcher could not be found.".into()),
            };
        }),
        Ask::NoAccount => {
            state(|s| (s.login, s.login_comes, s.switching) = (None, None, Switching::No));
        }
        _ => return false,
    }
    true
}

impl Game<'_> {
    /// Between two frames: what the Launcher said, and the change itself once no world is open.
    pub(super) fn vision_accounts_frame(&mut self) -> horizon_client::Result<()> {
        let arrived = state(|s| {
            if let Some(said) = s.list_comes.as_ref().and_then(come) {
                s.list_comes = None;
                match said {
                    Ok(said) => s.list = listed(&said),
                    Err(error) => log::warn!("Vision: no accounts from the Launcher: {error}"),
                }
            }
            let said = s.login_comes.as_ref().and_then(|(of, said)| Some(login_of(come(said)?, of)));
            let Some(said) = said else { return false };
            s.login_comes = None;
            match said {
                Ok(session) => s.login = Some(session),
                Err(error) => s.switching = Switching::Failed(error),
            }
            s.login.is_some()
        });
        if arrived && self.title.is_none() {
            self.close_world()?;
        }
        if self.title.is_some()
            && self.remote.is_none()
            && self.integrated.is_none()
            && let Some(session) = state(|s| s.login.take())
        {
            state(|s| s.switching = Switching::No);
            self.vision_play_as(session);
        }
        Ok(())
    }

    /// The account this game goes on with. Everything that is kept by account id finds its own;
    /// what is not starts again.
    fn vision_play_as(&mut self, session: AuthSession) {
        let name = session.name.clone();
        telemetry::note_player(&name);
        self.options.player_name = Some(name.clone());
        auth::set_current(session);
        auth::prepare_chat_keys(true);
        title::forget_account();
        if let Some(title) = &mut self.title {
            title.allows_multiplayer = true;
        }
        vision_wardrobe::forget();
        vision_menus::front(|f| f.forget_player());
        with(|v| v.tell("Accounts", &format!("You play as {name} now.")));
    }
}

fn login_of(said: Result<Value, String>, of: &str) -> Result<AuthSession, String> {
    login(&said?, of)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ANN: &str = "00000000000000000000000000000001";

    #[test]
    fn vision_a_login_is_only_taken_for_who_was_asked_for() {
        let said = json!({"name": "Ann", "uuid": ANN, "access_token": "t", "user_type": "msa"});
        assert_eq!(login(&said, ANN).unwrap().name, "Ann");
        let other = "00000000000000000000000000000002";
        assert!(login(&said, other).is_err());
        assert!(login(&said, "").is_err());
        let empty = json!({"name": "Ann", "uuid": ANN, "access_token": "", "user_type": "msa"});
        let error = login(&empty, ANN).unwrap_err();
        assert!(!error.contains("token"), "{error}");
    }

    #[test]
    fn vision_the_list_leaves_out_what_it_cannot_read() {
        let said = json!({"accounts": [
            {"id": ANN, "name": "Ann", "signed_out": false}, {"name": "No id"}, 7,
        ]});
        assert_eq!(listed(&said), [(ANN.to_owned(), "Ann".to_owned(), false)]);
        assert!(listed(&json!({})).is_empty());
    }

    #[test]
    fn vision_a_launcher_that_says_nothing_is_an_error() {
        let quiet = Command::new(if cfg!(windows) { "whoami" } else { "true" });
        let mut quiet = quiet;
        quiet.stdout(Stdio::piped()).stderr(Stdio::null());
        assert!(run(quiet).is_err());
        let mut none = Command::new("vision-that-is-not-there");
        none.stdout(Stdio::piped());
        assert!(run(none).unwrap_err().contains("found"));
    }
}
