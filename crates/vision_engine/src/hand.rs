//! The accounts for a game that is open already: it runs Vision with `--accounts` to list them and
//! with `--session` and an id to play as one of them. The answer is one line on the standard
//! output, which only the program that started this one reads, so a login is never in a file.

use vision_auth::{AuthService, MinecraftAccount};
use vision_events::EventBus;
use vision_net::{NetConfig, RequestClient};

/// What to print for these arguments; none when Vision was started to be used
#[must_use]
pub fn answer(args: &[String]) -> Option<String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let id = match args[..] {
        ["--accounts"] => None,
        ["--session", id] => Some(id),
        _ => return None,
    };
    let answer = tokio::runtime::Runtime::new()
        .map_err(|err| err.to_string())
        .and_then(|runtime| runtime.block_on(ask(id)));
    Some(answer.unwrap_or_else(|err| serde_json::json!({ "error": err }).to_string()))
}

async fn ask(id: Option<&str>) -> Result<String, String> {
    let net = RequestClient::new(NetConfig::default()).map_err(|err| err.to_string())?;
    let auth = AuthService::load(net, EventBus::channel().0).await.map_err(|err| err.to_string())?;
    let Some(id) = id else {
        return Ok(list(auth.list_accounts().await));
    };
    let id = id.parse().map_err(|_| "There is no such account.".to_owned())?;
    let account = auth.account_for_launch(id).await.map_err(|err| err.to_string())?;
    if !account.is_microsoft() {
        return Err("Only a Microsoft account can be used here.".to_owned());
    }
    if account.needs_sign_in() || account.access_token.is_empty() {
        return Err(format!("{} has to sign in again in the Launcher.", account.username));
    }
    // An old login is what is left when no new one could be got
    if account.is_expired() {
        return Err("Microsoft could not be reached. Try again in a moment.".to_owned());
    }
    Ok(crate::horizon::session_json(&account))
}

/// Who there is, without anything that lets one sign in
fn list(mut accounts: Vec<MinecraftAccount>) -> String {
    accounts.retain(MinecraftAccount::is_microsoft);
    accounts.sort_by_key(|account| account.username.to_lowercase());
    let accounts: Vec<_> = accounts
        .iter()
        .map(|account| {
            serde_json::json!({
                "id": account.id.simple().to_string(),
                "name": account.username,
                "signed_out": account.needs_sign_in(),
            })
        })
        .collect();
    serde_json::json!({ "accounts": accounts }).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_these_arguments_are_questions() {
        assert!(answer(&[]).is_none());
        assert!(answer(&["--other".to_owned()]).is_none());
        assert!(answer(&["--session".to_owned()]).is_none());
    }

    #[test]
    fn the_list_has_no_login_in_it() {
        let account = |name: &str, kind| MinecraftAccount {
            id: uuid::Uuid::from_u128(7),
            username: name.to_owned(),
            access_token: "secret-a".to_owned(),
            refresh_token: "secret-b".to_owned(),
            expires: Default::default(),
            kind,
            signed_out: name == "bea",
        };
        use vision_auth::AccountKind::{Microsoft, Offline};
        let said = list(vec![account("bea", Microsoft), account("Ann", Microsoft), account("Off", Offline)]);
        assert!(!said.contains("secret"), "{said}");
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        let names: Vec<_> = said["accounts"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["Ann", "bea"]);
        assert_eq!(said["accounts"][1]["signed_out"], true);
        assert_eq!(said["accounts"][0]["id"], "00000000000000000000000000000007");
    }
}
