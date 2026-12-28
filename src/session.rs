//! Who is signed in where, kept between runs. The session token goes into the
//! system keyring (Secret Service), never into a file.
//!
//! Or a local profile, without a server (spec/standalone.md §2.2): only its
//! local user id is kept, it has no token and never asks the keyring.

use serde_json::{json, Value};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

/// How long a keyring lookup may take before Dingen says the keyring does
/// not answer (a locked keyring's prompt, or a Secret Service that is stuck).
pub const KEYRING: Duration = Duration::from_secs(5);
/// Storing at sign-in may first ask for a new keyring's password: longer.
pub const KEYRING_STORE: Duration = Duration::from_secs(60);

/// The keyring did not answer in time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KeyringSilent;

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub server: String,
    pub email: String,
    pub user_id: String,
    /// A local profile: no server, no email, no token; `user_id` is the
    /// local user id (made on this device).
    pub local: bool,
}

pub fn home_dir(variable: &str, fallback: &str) -> PathBuf {
    std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(fallback))
        .join("dingen")
}

fn config_file() -> PathBuf {
    home_dir("XDG_CONFIG_HOME", ".config").join("session.json")
}

impl Session {
    /// A local profile with this local user id.
    pub fn local(user_id: &str) -> Session {
        Session {
            server: String::new(),
            email: String::new(),
            user_id: user_id.to_string(),
            local: true,
        }
    }

    pub fn load() -> Option<Session> {
        Self::read(&std::fs::read_to_string(config_file()).ok()?)
    }

    /// From the text of the session file: a server's session as it has
    /// always been written, or `{"local": true, "userId": …}`.
    fn read(text: &str) -> Option<Session> {
        let value: Value = serde_json::from_str(text).ok()?;
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        if value.get("local").and_then(Value::as_bool) == Some(true) {
            return Some(Session::local(&text("userId")?));
        }
        Some(Session {
            server: text("server")?,
            email: text("email")?,
            user_id: text("userId")?,
            local: false,
        })
    }

    /// The text of the session file; a server's session as before.
    fn text(&self) -> String {
        if self.local {
            return json!({ "local": true, "userId": self.user_id }).to_string();
        }
        json!({ "server": self.server, "email": self.email, "userId": self.user_id }).to_string()
    }

    pub fn save(&self) {
        let file = config_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(file, self.text());
    }

    pub fn forget() {
        let _ = std::fs::remove_file(config_file());
    }

    /// The file of this user's replica. One file per user per server; a
    /// local profile's is `local-<local user id>.db`.
    pub fn replica_file(&self) -> PathBuf {
        let dir = home_dir("XDG_DATA_HOME", ".local/share");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(self.replica_name())
    }

    fn replica_name(&self) -> String {
        if self.local {
            return format!("local-{}.db", self.user_id);
        }
        let host: String = self
            .server
            .trim_start_matches("https://")
            .trim_start_matches("http://")
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        format!("{host}-{}.db", self.user_id)
    }

    fn secret_tool(&self, action: &str) -> Command {
        let mut command = Command::new("secret-tool");
        command.arg(action);
        if action == "store" {
            command.arg("--label").arg(format!("Dingen ({})", self.email));
        }
        command.args([
            "application",
            "dingen",
            "server",
            &self.server,
            "user",
            &self.user_id,
        ]);
        command
    }

    /// Stores the session token in the keyring. False when there is no
    /// keyring, or it did not answer within [`KEYRING_STORE`].
    pub fn store_token(&self, token: &str) -> bool {
        if self.local {
            return false;
        }
        // The token goes in through standard input, so it is in no command line.
        crate::child::run(
            &mut self.secret_tool("store"),
            Some(token.as_bytes()),
            KEYRING_STORE,
        )
        .is_ok_and(|ran| ran.success())
    }

    /// The session token: `Ok(None)` when the keyring has none (or there is
    /// no keyring), `Err` when the keyring did not answer within
    /// [`KEYRING`] (locked and waiting for a prompt, or stuck).
    pub fn token(&self) -> Result<Option<String>, KeyringSilent> {
        // A local profile has no token and never asks the keyring.
        if self.local {
            return Ok(None);
        }
        lookup(&mut self.secret_tool("lookup"), KEYRING)
    }

    pub fn clear_token(&self) {
        if self.local {
            return;
        }
        let _ = crate::child::run(&mut self.secret_tool("clear"), None, KEYRING);
    }
}

/// A `secret-tool lookup`, at most `limit`.
fn lookup(command: &mut Command, limit: Duration) -> Result<Option<String>, KeyringSilent> {
    match crate::child::run(command, None, limit) {
        Ok(ran) => {
            let found = ran.success();
            let token = String::from_utf8(ran.stdout)
                .unwrap_or_default()
                .trim()
                .to_string();
            Ok((found && !token.is_empty()).then_some(token))
        }
        // No secret-tool: no keyring, so signed out, as before.
        Err(crate::child::Failed::Start) => Ok(None),
        Err(crate::child::Failed::TooSlow) => Err(KeyringSilent),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    /// A lookup by a stand-in `secret-tool` (never the real one: nothing
    /// here reaches a keyring), a script in a folder of its own, removed after.
    fn ask(name: &str, script: &str, limit: Duration) -> Result<Option<String>, KeyringSilent> {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("dingen-keyring-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("secret-tool");
        std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        let answer = lookup(Command::new(&path).arg("lookup"), limit);
        let _ = std::fs::remove_dir_all(&dir);
        answer
    }

    /// Users with a server notice nothing: their session file reads as
    /// before, is written back the same, and names the same replica file.
    #[test]
    fn a_server_session_reads_and_writes_as_before() {
        // As the app has always written it (serde_json sorts the keys).
        let text = r#"{"email":"me@example.org","server":"https://dingen.example.org","userId":"01M83XJ8801W82E44THBXM8WSS"}"#;
        let session = Session::read(text).unwrap();
        assert!(!session.local);
        assert_eq!(session.server, "https://dingen.example.org");
        assert_eq!(session.email, "me@example.org");
        assert_eq!(session.text(), text);
        assert_eq!(
            session.replica_name(),
            "dingen.example.org-01M83XJ8801W82E44THBXM8WSS.db"
        );
    }

    #[test]
    fn a_local_profile_has_its_own_file_and_no_keyring() {
        let session = Session::local("01M83XJA6GPT2FAVXC6RP7S4X3");
        let text = session.text();
        assert_eq!(text, r#"{"local":true,"userId":"01M83XJA6GPT2FAVXC6RP7S4X3"}"#);
        assert_eq!(Session::read(&text), Some(session.clone()));
        assert_eq!(session.replica_name(), "local-01M83XJA6GPT2FAVXC6RP7S4X3.db");
        // No keyring: no secret-tool is started (none would answer here).
        assert_eq!(session.token(), Ok(None));
        assert!(!session.store_token("secret"));
    }

    #[test]
    fn a_keyring_that_answers_gives_the_token_or_none() {
        let limit = Duration::from_secs(5);
        assert_eq!(ask("found", "echo tok3n", limit), Ok(Some("tok3n".into())));
        assert_eq!(ask("none", "exit 1", limit), Ok(None));
        let mut missing = Command::new("/nonexistent/secret-tool");
        assert_eq!(lookup(&mut missing, limit), Ok(None), "no keyring: signed out");
    }

    #[test]
    fn a_keyring_that_does_not_answer_is_a_fixed_error_in_time() {
        // A locked keyring waiting on its prompt, or a stuck Secret Service:
        // secret-tool waits for good, deaf to TERM.
        let start = Instant::now();
        let silent = ask(
            "silent",
            "trap '' TERM; while :; do sleep 1; done",
            Duration::from_millis(400),
        );
        assert_eq!(silent, Err(KeyringSilent));
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    }
}
