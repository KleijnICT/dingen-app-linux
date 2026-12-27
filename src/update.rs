//! A newer Dingen installed while this one runs. Installing never writes
//! into the running program: `install` (scripts/install.sh, a release's
//! install.sh) and pacman put a new file in its place, so the name points at
//! another file than the one this process runs. That is what is checked:
//! the file at the program's path against the running image
//! (`/proc/self/exe`, which stays readable after its file is replaced).
//! The version number does not tell builds apart (a develop build carries
//! the last release's), the file does.
//!
//! Restarting: the new program waits until this one has gone
//! (`DINGEN_AFTER`), because the application id on D-Bus belongs to the
//! running one until it exits; started sooner, the new one would hand its
//! start to the old one and end.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// Which file: its device and inode.
pub type FileId = (u64, u64);

fn id_of(path: &Path) -> Option<FileId> {
    std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// Where this program was started from; the kernel adds " (deleted)" once
/// that file is replaced or removed.
pub fn program_path() -> Option<PathBuf> {
    let link = std::fs::read_link("/proc/self/exe").ok()?;
    let text = link.to_string_lossy();
    Some(PathBuf::from(text.strip_suffix(" (deleted)").unwrap_or(&text)))
}

/// The program on disk and the file this process runs.
#[derive(Debug, Clone)]
pub struct Watch {
    pub path: PathBuf,
    running: FileId,
}

impl Watch {
    /// For this process; `None` where there is no `/proc` to ask.
    pub fn this_process() -> Option<Watch> {
        Some(Watch {
            path: program_path()?,
            running: id_of(Path::new("/proc/self/exe"))?,
        })
    }

    /// The file at `path` as it is now, as if it were the one running.
    #[cfg(test)]
    fn of(path: &Path) -> Watch {
        Watch {
            path: path.to_path_buf(),
            running: id_of(path).expect("the file"),
        }
    }

    /// Another program stands at the path: the one that would start now.
    /// Removed (no file there) is not a new version.
    pub fn replaced(&self) -> Option<FileId> {
        id_of(&self.path).filter(|id| *id != self.running)
    }
}

/// Whether `dingen --version` answered as a Dingen does: the new file is
/// whole and starts (while it is still being written it does not).
pub fn answers_as_dingen(output: &str) -> bool {
    output
        .lines()
        .next()
        .and_then(|line| line.strip_prefix("Dingen "))
        .is_some_and(|version| !version.trim().is_empty())
}

/// Asks the new program its version; a few seconds at most.
pub fn starts(path: &Path) -> bool {
    let Ok(mut child) = std::process::Command::new(path)
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    else {
        return false;
    };
    let until = Instant::now() + Duration::from_secs(5);
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                if let Some(mut stdout) = child.stdout.take() {
                    use std::io::Read;
                    let _ = stdout.read_to_string(&mut out);
                }
                return status.success() && answers_as_dingen(&out);
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// The variable that tells a restarted Dingen whom to wait for.
pub const AFTER: &str = "DINGEN_AFTER";

/// Starts the program at `path` to follow this process: it waits until this
/// one has ended. `background`: without its window (`--background`).
pub fn spawn_successor(path: &Path, background: bool) -> std::io::Result<()> {
    let mut command = std::process::Command::new(path);
    if background {
        command.arg("--background");
    }
    command
        .env(AFTER, std::process::id().to_string())
        .stdin(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
}

/// Whether a process still runs: there, and not ended (a zombie waits only
/// for its parent to read its status).
fn alive(pid: u32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => false,
        Ok(stat) => stat_alive(&stat),
    }
}

/// From `/proc/<pid>/stat`: the state follows the name in parentheses.
fn stat_alive(stat: &str) -> bool {
    let state = stat
        .rfind(')')
        .and_then(|end| stat[end + 1..].trim_start().chars().next());
    !matches!(state, Some('Z') | Some('X') | None)
}

/// At the start of a restarted Dingen: waits until the one it follows has
/// ended (at most 15 seconds), so the application id is free.
pub fn wait_for_predecessor() {
    let Some(pid) = std::env::var(AFTER).ok().and_then(|p| p.parse::<u32>().ok()) else {
        return;
    };
    std::env::remove_var(AFTER);
    let until = Instant::now() + Duration::from_secs(15);
    while alive(pid) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dingen-update-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// As `install` and pacman do: a new file in the old one's place.
    #[test]
    fn a_new_file_in_its_place_is_a_new_version() {
        let dir = dir("replace");
        let program = dir.join("dingen");
        std::fs::write(&program, "old").unwrap();
        let watch = Watch::of(&program);
        assert_eq!(watch.replaced(), None);
        let new = dir.join("dingen.new");
        std::fs::write(&new, "new").unwrap();
        std::fs::rename(&new, &program).unwrap();
        assert!(watch.replaced().is_some());
        // Removed: no new version to start.
        std::fs::remove_file(&program).unwrap();
        assert_eq!(watch.replaced(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn touched_in_place_is_the_same_program() {
        let dir = dir("touch");
        let program = dir.join("dingen");
        std::fs::write(&program, "old").unwrap();
        let watch = Watch::of(&program);
        std::fs::write(&program, "rewritten").unwrap();
        assert_eq!(watch.replaced(), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn this_process_is_not_replaced() {
        let watch = Watch::this_process().expect("/proc on Linux");
        assert!(watch.path.is_absolute());
        assert_eq!(watch.replaced(), None);
    }

    #[test]
    fn the_version_answer() {
        assert!(answers_as_dingen("Dingen 1.0.0-rc.3\n"));
        assert!(!answers_as_dingen(""));
        assert!(!answers_as_dingen("Dingen \n"));
        assert!(!answers_as_dingen("sh: dingen: not found\n"));
    }

    #[test]
    fn ended_processes() {
        assert!(stat_alive("1583 (dingen) S 1 1583 1583 0 -1"));
        assert!(stat_alive("7 (a (b) c) R 1"));
        assert!(!stat_alive("1583 (dingen) Z 1 1583"));
        assert!(!stat_alive(""));
        assert!(alive(std::process::id()));
    }
}
