//! Signing in and out from slot.'s own menu (the PS Vita has no easy way
//! to edit Config/retroachievements.toml). Signing in sends the password
//! once (login2) and keeps only the login token, under the account's own
//! Saves/RetroAchievements folder where the HTTP worker looks for it; the
//! config file then holds the username alone. Call these off the UI
//! thread, and only while no Service is running (they rewrite its files).

use std::path::Path;

use crate::network::{self, Failure, Transport};
use crate::storage::{self, Config, Store};

pub const CONFIG: &str = "Config/retroachievements.toml";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SignIn {
    /// Signed in, as the server spells the username.
    Done(String),
    /// Wrong username or password.
    Refused,
    /// RetroAchievements could not be reached.
    Offline,
    /// The server's answer, or saving the token, failed.
    Failed,
}

pub fn sign_in(root: &Path, username: &str, password: &str) -> SignIn {
    sign_in_with(root, username, password, &mut network::Http::new())
}

pub(crate) fn sign_in_with(
    root: &Path,
    username: &str,
    password: &str,
    http: &mut impl Transport,
) -> SignIn {
    let config = Config {
        enabled: true,
        username: username.trim().to_string(),
        password: password.to_string(),
        token: String::new(),
    };
    if config.username.is_empty() || config.password.is_empty() {
        return SignIn::Refused;
    }
    let auth = match network::login(http, &config, None) {
        Ok(auth) => auth,
        Err(Failure::Network) => return SignIn::Offline,
        Err(Failure::Rejected | Failure::Authentication) => return SignIn::Refused,
        Err(Failure::Invalid) => return SignIn::Failed,
    };
    let Ok(store) = Store::open(root, &auth.username) else {
        return SignIn::Failed;
    };
    if storage::write(&store.dir.join("auth.json"), &auth).is_err()
        || write_config(root, true, &auth.username).is_err()
    {
        return SignIn::Failed;
    }
    SignIn::Done(auth.username)
}

/// Forgets the login token and turns achievements off. Earned unlocks stay
/// in the account's folder (any not yet sent go when it signs in again).
pub fn sign_out(root: &Path) -> std::io::Result<()> {
    let Some(username) = configured(root) else {
        return Ok(());
    };
    if let Ok(store) = Store::open(root, &username) {
        match std::fs::remove_file(store.dir.join("auth.json")) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    write_config(root, false, &username)
}

/// The account achievements play as, if they are on.
pub fn account(root: &Path) -> Option<String> {
    let config = Config::read(&root.join(CONFIG)).ok()?;
    let username = config.username.trim();
    (config.enabled && !username.is_empty()).then(|| username.to_string())
}

/// The username in the config, on or off (to offer when signing in again).
pub fn configured(root: &Path) -> Option<String> {
    let config = Config::read(&root.join(CONFIG)).ok()?;
    let username = config.username.trim();
    (!username.is_empty()).then(|| username.to_string())
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn write_config(root: &Path, enabled: bool, username: &str) -> std::io::Result<()> {
    let path = root.join(CONFIG);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = format!(
        "# Written by slot.'s RetroAchievements page. The login token is kept\n\
         # under Saves/RetroAchievements, never the password.\n\
         enabled = {enabled}\nusername = {}\n",
        quoted(username)
    );
    slot_store::atomic_write(&path, text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    struct Server {
        answer: Result<Value, Failure>,
        heard: Vec<Vec<(String, String)>>,
    }

    impl Transport for Server {
        fn call(&mut self, fields: &[(&str, String)]) -> Result<Value, Failure> {
            self.heard.push(
                fields
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.clone()))
                    .collect(),
            );
            match &self.answer {
                Ok(v) => Ok(v.clone()),
                Err(Failure::Network) => Err(Failure::Network),
                Err(_) => Err(Failure::Invalid),
            }
        }
    }

    #[test]
    fn signing_in_keeps_the_token_and_never_the_password() {
        let root = tempfile::tempdir().unwrap();
        let mut server = Server {
            answer: Ok(json!({"Success": true, "User": "Player", "Token": "tok123"})),
            heard: Vec::new(),
        };
        let done = sign_in_with(root.path(), " player ", "hunter2", &mut server);
        assert_eq!(done, SignIn::Done("Player".into()));
        assert!(server.heard[0].contains(&("p".into(), "hunter2".into())));
        let config = std::fs::read_to_string(root.path().join(CONFIG)).unwrap();
        assert!(!config.contains("hunter2"));
        assert_eq!(account(root.path()).as_deref(), Some("Player"));
        let dir = Store::open(root.path(), "Player").unwrap().dir;
        let auth: storage::Auth = storage::read(&dir.join("auth.json")).unwrap();
        assert_eq!(auth.token, "tok123");
        sign_out(root.path()).unwrap();
        assert_eq!(account(root.path()), None);
        assert_eq!(configured(root.path()).as_deref(), Some("Player"));
        assert!(!dir.join("auth.json").exists());
    }

    #[test]
    fn a_refused_or_unreachable_sign_in_writes_nothing() {
        let root = tempfile::tempdir().unwrap();
        let mut refused = Server {
            answer: Ok(json!({"Success": false, "Error": "Invalid User/Password combination."})),
            heard: Vec::new(),
        };
        assert_eq!(
            sign_in_with(root.path(), "a", "b", &mut refused),
            SignIn::Refused
        );
        let mut offline = Server {
            answer: Err(Failure::Network),
            heard: Vec::new(),
        };
        assert_eq!(
            sign_in_with(root.path(), "a", "b", &mut offline),
            SignIn::Offline
        );
        assert!(!root.path().join(CONFIG).exists());
        assert_eq!(
            sign_in_with(root.path(), "a", "", &mut offline),
            SignIn::Refused
        );
    }

    #[test]
    fn usernames_are_quoted_for_toml() {
        let root = tempfile::tempdir().unwrap();
        write_config(root.path(), true, "we\"ird\\name").unwrap();
        assert_eq!(account(root.path()).as_deref(), Some("we\"ird\\name"));
    }
}
