//! Other programs (secret-tool, hyprctl, Omarchy's scripts), run with a time
//! limit. Each of them can hang: a keyring that waits for a prompt or does
//! not answer, a compositor that is stuck, a script that never ends. Nothing
//! in Dingen waits for one longer than its limit: then the program and what
//! it started are ended (TERM, and KILL after a moment), a line goes to
//! stderr, and the caller goes on without its answer.

use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long `hyprctl` may take: it answers on a local socket at once.
pub const HYPRCTL: Duration = Duration::from_secs(2);
/// How long the Omarchy and desktop helpers (`omarchy-theme-color`,
/// `update-desktop-database`) may take.
pub const HELPER: Duration = Duration::from_secs(3);

/// What a program that ended in time gave.
#[derive(Debug)]
pub struct Ran {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
}

impl Ran {
    pub fn success(&self) -> bool {
        self.status.success()
    }
}

#[derive(Debug)]
pub enum Failed {
    /// It could not be started (not installed).
    Start,
    /// It did not end within its limit, or kept its output open past it; it
    /// was ended.
    TooSlow,
}

/// How often a running program is looked at.
const POLL: Duration = Duration::from_millis(10);
/// How long an ended program's TERM has before KILL.
const GRACE: Duration = Duration::from_millis(200);

/// Runs `command` with `input` on its stdin (none: no stdin), its stdout
/// read and its stderr dropped, at most `limit`.
pub fn run(command: &mut Command, input: Option<&[u8]>, limit: Duration) -> Result<Ran, Failed> {
    let started = Instant::now();
    let name = command.get_program().to_string_lossy().into_owned();
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        // A group of its own, so what a script starts ends with it.
        .process_group(0)
        .spawn()
        .map_err(|_| Failed::Start)?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        // Small (a token): the pipe takes it without the program reading.
        let _ = stdin.write_all(input);
    }
    let (sent, output) = mpsc::channel();
    if let Some(mut stdout) = child.stdout.take() {
        std::thread::spawn(move || {
            let mut bytes = vec![];
            let _ = stdout.read_to_end(&mut bytes);
            let _ = sent.send(bytes);
        });
    }
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < limit => std::thread::sleep(POLL),
            _ => return Err(too_slow(&name, limit, &mut child)),
        }
    };
    // Something it started may still hold its output: wait no longer than
    // what is left of the limit for the output to close.
    let left = limit.saturating_sub(started.elapsed()).max(POLL);
    match output.recv_timeout(left) {
        Ok(stdout) => Ok(Ran { status, stdout }),
        Err(_) => Err(too_slow(&name, limit, &mut child)),
    }
}

/// Ends the program and its group, and says so.
fn too_slow(name: &str, limit: Duration, child: &mut Child) -> Failed {
    eprintln!("dingen: {name} gave no answer within {limit:?}; going on without it");
    // The group has the child's pid as its id, and Linux gives no new
    // process a pid that is still a group's id, so this reaches only it.
    let group = -(child.id() as i32);
    unsafe { libc::kill(group, libc::SIGTERM) };
    let ended = Instant::now();
    while ended.elapsed() < GRACE {
        if matches!(child.try_wait(), Ok(Some(_))) {
            break;
        }
        std::thread::sleep(POLL);
    }
    unsafe { libc::kill(group, libc::SIGKILL) };
    let _ = child.wait();
    Failed::TooSlow
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    #[test]
    fn a_quick_program_gives_its_output() {
        let ran = run(&mut sh("echo hello"), None, Duration::from_secs(5)).unwrap();
        assert!(ran.success());
        assert_eq!(ran.stdout, b"hello\n");
        let ran = run(&mut sh("cat; exit 3"), Some(b"token"), Duration::from_secs(5)).unwrap();
        assert_eq!(ran.stdout, b"token");
        assert_eq!(ran.status.code(), Some(3));
    }

    #[test]
    fn a_missing_program_cannot_start() {
        let mut command = Command::new("/nonexistent/dingen-test-program");
        assert!(matches!(run(&mut command, None, HYPRCTL), Err(Failed::Start)));
    }

    /// Is the process with this pid gone (or a zombie no one waits for)?
    fn gone(pid: i32) -> bool {
        std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| {
            stat.rsplit(')')
                .next()
                .is_some_and(|s| s.trim_start().starts_with('Z'))
        })
    }

    #[test]
    fn a_hanging_program_is_ended_at_its_limit() {
        let pid_file = std::env::temp_dir().join(format!("dingen-child-{}", std::process::id()));
        // A script that starts a child of its own and both hang, ignoring
        // TERM: only KILL ends them.
        let script = format!("trap '' TERM; sleep 600 & echo $! > {}; wait", pid_file.display());
        let start = Instant::now();
        let result = run(&mut sh(&script), None, Duration::from_millis(300));
        let took = start.elapsed();
        assert!(matches!(result, Err(Failed::TooSlow)));
        assert!(
            took < Duration::from_millis(300) + GRACE + Duration::from_millis(300),
            "{took:?}"
        );
        let grandchild: i32 = std::fs::read_to_string(&pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let _ = std::fs::remove_file(&pid_file);
        std::thread::sleep(Duration::from_millis(100));
        assert!(gone(grandchild), "what the script started is ended too");
    }

    #[test]
    fn a_program_whose_child_keeps_the_output_open_is_too_slow() {
        // The program ends at once, but what it started holds stdout.
        let start = Instant::now();
        let result = run(
            &mut sh("sleep 600 & echo started"),
            None,
            Duration::from_millis(300),
        );
        assert!(matches!(result, Err(Failed::TooSlow)));
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}
