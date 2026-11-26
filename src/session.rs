//! Who is signed in where, kept between runs. The session token goes into the
//! system keyring (Secret Service), never into a file.

use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    pub server: String,
    pub email: String,
    pub user_id: String,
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
    pub fn load() -> Option<Session> {
        let value: Value = serde_json::from_str(&std::fs::read_to_string(config_file()).ok()?).ok()?;
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_string);
        Some(Session {
            server: text("server")?,
            email: text("email")?,
            user_id: text("userId")?,
        })
    }

    pub fn save(&self) {
        let file = config_file();
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let value = json!({ "server": self.server, "email": self.email, "userId": self.user_id });
        let _ = std::fs::write(file, value.to_string());
    }

    pub fn forget() {
        let _ = std::fs::remove_file(config_file());
    }

    /// The file of this user's replica. One file per user per server.
    pub fn replica_file(&self) -> PathBuf {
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
        let dir = home_dir("XDG_DATA_HOME", ".local/share");
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("{host}-{}.db", self.user_id))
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

    /// Stores the session token in the keyring. False when there is no keyring.
    pub fn store_token(&self, token: &str) -> bool {
        // The token goes in through standard input, so it is in no command line.
        let child = self
            .secret_tool("store")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { return false };
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(token.as_bytes());
        }
        child.wait().is_ok_and(|status| status.success())
    }

    pub fn token(&self) -> Option<String> {
        let output = self.secret_tool("lookup").stderr(Stdio::null()).output().ok()?;
        let token = String::from_utf8(output.stdout).ok()?.trim().to_string();
        (output.status.success() && !token.is_empty()).then_some(token)
    }

    pub fn clear_token(&self) {
        let _ = self
            .secret_tool("clear")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}
