//! Per-provider state in `${XDG_STATE_HOME:-~/.local/state}/ai-usage-monitor/providers/`:
//! the last good snapshot, the Retry-After cooldown and the last outcome of
//! each provider, in `<id>.json`.
//!
//! `<id>.json` is written atomically (temp file + fsync + rename). A separate
//! `<id>.lock` file is held with an exclusive `flock` while that provider is
//! polled, so two backend processes never talk to the same service at once,
//! while different providers never wait for each other.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::diag;
use crate::provider::{ProviderError, UsageData};
use crate::retry_after::Cooldown;

const STATE_VERSION: u32 = 1;
const PROVIDERS_DIR: &str = "providers";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    #[serde(default)]
    pub version: u32,
    /// The last successful reading.
    #[serde(default)]
    pub snapshot: Option<UsageData>,
    /// When `snapshot` was fetched, Unix seconds.
    #[serde(default)]
    pub fetched_at: Option<i64>,
    #[serde(default)]
    pub cooldown: Option<Cooldown>,
    /// When the last poll that went past the cooldown gate finished, Unix ms.
    #[serde(default)]
    pub last_attempt_ms: Option<i64>,
    /// The outcome of that poll, `None` on success.
    #[serde(default)]
    pub last_error: Option<ProviderError>,
}

pub fn state_dir() -> Option<PathBuf> {
    state_dir_from(std::env::var_os("XDG_STATE_HOME"), std::env::var_os("HOME"))
}

fn state_dir_from(
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    // The XDG spec says relative paths are invalid and must be ignored.
    let base = match xdg.map(PathBuf::from).filter(|path| path.is_absolute()) {
        Some(base) => base,
        None => PathBuf::from(home.filter(|home| !home.is_empty())?).join(".local/state"),
    };
    Some(base.join("ai-usage-monitor"))
}

fn state_file(id: &str) -> String {
    format!("{id}.json")
}

fn lock_file(id: &str) -> String {
    format!("{id}.lock")
}

/// Where the per-provider files live under the state directory.
pub fn providers_dir(dir: &Path) -> PathBuf {
    dir.join(PROVIDERS_DIR)
}

/// Loads a provider's state; a missing or unreadable file is an empty state.
pub fn load(dir: &Path, id: &str) -> State {
    let path = providers_dir(dir).join(state_file(id));
    let content = match std::fs::read_to_string(&path) {
        Ok(content) => content,
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                diag::log(format!("unable to read {}: {error}", path.display()));
            }
            return State::default();
        }
    };
    match serde_json::from_str::<State>(&content) {
        Ok(state) if state.version <= STATE_VERSION => state,
        Ok(_) => {
            diag::log("state file is from a newer version; starting fresh");
            State::default()
        }
        Err(error) => {
            diag::log(format!("ignoring corrupt state file: {error}"));
            State::default()
        }
    }
}

pub fn save(dir: &Path, id: &str, state: &State) -> std::io::Result<()> {
    let dir = providers_dir(dir);
    std::fs::create_dir_all(&dir)?;
    let mut state = state.clone();
    state.version = STATE_VERSION;
    let json = serde_json::to_vec_pretty(&state).map_err(std::io::Error::other)?;
    let target = dir.join(state_file(id));
    let temp = dir.join(format!(".{}.{}.tmp", state_file(id), std::process::id()));
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(&json)?;
        file.sync_all()?;
        std::fs::rename(&temp, &target)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// An exclusive advisory lock on `<id>.lock`, released on drop.
pub struct StateLock {
    _file: File,
    /// Whether another process held the lock and we had to wait for it.
    pub waited: bool,
}

pub fn lock(dir: &Path, id: &str) -> std::io::Result<StateLock> {
    let dir = providers_dir(dir);
    std::fs::create_dir_all(&dir)?;
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join(lock_file(id)))?;
    let waited = match file.try_lock() {
        Ok(()) => false,
        Err(TryLockError::WouldBlock) => {
            diag::log(format!("{id}: another poll is running; waiting for it"));
            file.lock()?;
            true
        }
        Err(TryLockError::Error(error)) => return Err(error),
    };
    Ok(StateLock {
        _file: file,
        waited,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::UsageSection;
    use crate::testutil::TempDir;

    #[test]
    fn state_dir_follows_xdg_state_home() {
        assert_eq!(
            state_dir_from(Some("/x/state".into()), Some("/home/u".into())),
            Some(PathBuf::from("/x/state/ai-usage-monitor"))
        );
        for xdg in [None, Some("".into()), Some("relative/state".into())] {
            assert_eq!(
                state_dir_from(xdg, Some("/home/u".into())),
                Some(PathBuf::from("/home/u/.local/state/ai-usage-monitor"))
            );
        }
        assert_eq!(state_dir_from(None, None), None);
    }

    #[test]
    fn round_trips_atomically_and_tolerates_bad_files() {
        let root = TempDir::new("state");
        let dir = root.path().join("nested/ai-usage-monitor");
        assert_eq!(load(&dir, "sample"), State::default());

        let state = State {
            snapshot: Some(UsageData {
                session: UsageSection {
                    available: true,
                    percentage: 40.0,
                    resets_at: Some(1_764_807_000),
                },
                ..Default::default()
            }),
            fetched_at: Some(1_764_800_000),
            cooldown: Some(Cooldown {
                received_at_ms: 1,
                delay_ms: 2,
                status: 429,
                last_probe_ms: None,
            }),
            last_attempt_ms: Some(3),
            last_error: Some(ProviderError::http(429, "sign in")),
            ..Default::default()
        };
        save(&dir, "sample", &state).unwrap();
        let loaded = load(&dir, "sample");
        assert_eq!(loaded.version, STATE_VERSION);
        assert_eq!(loaded.snapshot, state.snapshot);
        assert_eq!(loaded.cooldown, state.cooldown);
        assert_eq!(loaded.last_error, state.last_error);
        // No temp files are left behind.
        let files = providers_dir(&dir);
        let names: Vec<_> = std::fs::read_dir(&files)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("sample.json")]);
        // Each provider has its own file.
        assert_eq!(load(&dir, "other"), State::default());

        std::fs::write(files.join("sample.json"), "{ not json").unwrap();
        assert_eq!(load(&dir, "sample"), State::default());
        std::fs::write(files.join("sample.json"), r#"{"version": 99}"#).unwrap();
        assert_eq!(load(&dir, "sample"), State::default());
    }

    #[test]
    fn lock_is_exclusive_between_holders() {
        let root = TempDir::new("lock");
        let first = lock(root.path(), "sample").unwrap();
        // Another provider's lock is independent.
        assert!(!lock(root.path(), "other").unwrap().waited);
        assert!(!first.waited);
        let dir = root.path().to_path_buf();
        let (sender, receiver) = std::sync::mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let second = lock(&dir, "sample").unwrap();
            sender.send(()).unwrap();
            second.waited
        });
        // The second holder must not get the lock while the first holds it.
        assert!(
            receiver
                .recv_timeout(std::time::Duration::from_millis(300))
                .is_err()
        );
        drop(first);
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert!(waiter.join().unwrap(), "the second holder had to wait");
    }
}
