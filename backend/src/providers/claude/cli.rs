//! Lets the Claude CLI renew an expired OAuth token (`claude -p .`).
//!
//! Ported from the original `poller/claude/cli.rs`. The backend never calls
//! the token endpoint itself: running a one-token prompt makes the CLI refresh
//! and rewrite `.credentials.json`, which the caller then re-reads.

use std::ffi::OsString;
use std::io::Read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::diag;

const VERSION_TIMEOUT: Duration = Duration::from_secs(10);
const REFRESH_TIMEOUT: Duration = Duration::from_secs(30);
const REFRESH_ARGS: &[&str] = &["-p", "."];

/// Runs the refresh for the config directory that owns `.credentials.json`.
/// Returns whether the CLI reported success; the caller re-reads either way.
pub fn refresh_token(config_dir: &Path) -> bool {
    let Some(claude) = find_claude(std::env::var_os("PATH"), std::env::var_os("HOME")) else {
        diag::log("Claude CLI not found on PATH or in the usual install locations");
        return false;
    };
    diag::log(format!(
        "refreshing the Claude token via {}",
        claude.display()
    ));
    refresh(
        command(&claude, config_dir, &["--version"]),
        command(&claude, config_dir, REFRESH_ARGS),
        VERSION_TIMEOUT,
        REFRESH_TIMEOUT,
    )
}

/// `PATH` first, then the places the official installers use when the
/// widget's session did not inherit an interactive shell's `PATH`.
fn find_claude(path: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = path
        .as_deref()
        .map(|path| std::env::split_paths(path).collect())
        .unwrap_or_default();
    if let Some(home) = home.filter(|home| !home.is_empty()).map(PathBuf::from) {
        for relative in [
            ".local/bin",
            ".claude/local",
            ".npm-global/bin",
            ".nix-profile/bin",
            ".bun/bin",
            ".volta/bin",
            ".yarn/bin",
        ] {
            candidates.push(home.join(relative));
        }
    }
    candidates.extend(["/usr/local/bin", "/usr/bin"].map(PathBuf::from));
    candidates
        .into_iter()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map(|dir| dir.join("claude"))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

fn command(claude: &Path, config_dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(claude);
    command
        .args(args)
        .env("CLAUDE_CONFIG_DIR", config_dir)
        // Do not look like a nested Claude Code session.
        .env_remove("CLAUDECODE")
        .env_remove("CLAUDE_CODE_ENTRYPOINT")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
}

fn refresh(
    mut version_command: Command,
    mut refresh_command: Command,
    version_timeout: Duration,
    refresh_timeout: Duration,
) -> bool {
    let Some(version) = read_version(&mut version_command, version_timeout) else {
        diag::log(
            "skipping Claude token refresh: unable to determine the CLI version; sign in with `claude` manually",
        );
        return false;
    };
    if version >= semver::Version::new(2, 0, 63) {
        refresh_command.arg("--no-session-persistence");
        diag::log(format!(
            "refreshing with Claude CLI {version} without session persistence"
        ));
    } else {
        diag::log(format!(
            "refreshing with older Claude CLI {version}; the session will be saved (update to 2.0.63+ to avoid this)"
        ));
    }
    let mut child = match refresh_command.spawn() {
        Ok(child) => child,
        Err(error) => {
            diag::log(format!("unable to spawn the Claude token refresh: {error}"));
            return false;
        }
    };
    let success =
        wait_for_command(&mut child, refresh_timeout).is_some_and(|status| status.success());
    if !success {
        diag::log("Claude token refresh failed or timed out; re-reading credentials");
    }
    success
}

fn parse_version(output: &str) -> Option<semver::Version> {
    // Only accept a complete version line, with the optional suffix the
    // official CLI prints. Wrapper banners are ignored.
    output.lines().rev().find_map(|line| {
        let line = line.trim();
        semver::Version::parse(line.strip_suffix(" (Claude Code)").unwrap_or(line)).ok()
    })
}

fn read_version(command: &mut Command, timeout: Duration) -> Option<semver::Version> {
    let start = Instant::now();
    let mut child = command.stdout(Stdio::piped()).spawn().ok()?;
    let stdout = child.stdout.take()?;
    let (sender, receiver) = std::sync::mpsc::channel();
    // Drain while the command runs, bounding both memory and the wait.
    std::thread::spawn(move || {
        let mut output = String::new();
        let result = stdout.take(64 * 1024).read_to_string(&mut output);
        let _ = sender.send(result.ok().map(|_| output));
    });
    if !wait_for_command(&mut child, timeout)?.success() {
        return None;
    }
    let output = receiver
        .recv_timeout(timeout.saturating_sub(start.elapsed()))
        .ok()??;
    parse_version(&output)
}

fn wait_for_command(child: &mut Child, timeout: Duration) -> Option<ExitStatus> {
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status),
            Ok(None) if start.elapsed() < timeout => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::TempDir;

    fn write_script(path: &Path, body: &str) {
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn version_parser_accepts_cli_output_and_ignores_banners() {
        for output in [
            "2.0.63 (Claude Code)\n",
            "2.0.63\n",
            "Welcome\n2.0.63 (Claude Code)\n",
        ] {
            assert_eq!(parse_version(output), Some(semver::Version::new(2, 0, 63)));
        }
        for output in ["", "Claude not found", "2.0", "node 24.14.0", "v2.0.63"] {
            assert_eq!(parse_version(output), None, "{output}");
        }
    }

    #[test]
    fn refresh_checks_the_version_before_running_a_prompt() {
        let root = TempDir::new("cli-refresh");
        let claude = root.path().join("claude");
        let marker = root.path().join("refreshed");
        for (output, exit_code, expected_args) in [
            ("1.0.0", 0, Some("-p .")),
            ("2.0.62", 0, Some("-p .")),
            ("2.0.63-beta.1", 0, Some("-p .")),
            ("2.0.63", 0, Some("-p . --no-session-persistence")),
            (
                "2.1.282 (Claude Code)",
                0,
                Some("-p . --no-session-persistence"),
            ),
            ("unknown", 0, None),
            ("2.1.282", 1, None),
        ] {
            write_script(
                &claude,
                &format!(
                    "if [ \"$1\" = --version ]; then echo '{output}'; exit {exit_code}; fi\n\
                     [ \"$1\" = -p ] && [ \"$2\" = . ] || exit 2\n\
                     echo \"$@\" > \"$CLAUDE_CONFIG_DIR/refreshed\""
                ),
            );
            let run = |args: &[&str]| command(&claude, root.path(), args);
            assert_eq!(
                refresh(
                    run(&["--version"]),
                    run(REFRESH_ARGS),
                    Duration::from_secs(5),
                    Duration::from_secs(5)
                ),
                expected_args.is_some(),
                "{output}, exit {exit_code}"
            );
            assert_eq!(marker.exists(), expected_args.is_some(), "{output}");
            if let Some(expected) = expected_args {
                assert_eq!(std::fs::read_to_string(&marker).unwrap().trim(), expected);
                std::fs::remove_file(&marker).unwrap();
            }
        }
    }

    #[test]
    fn hung_or_missing_commands_time_out() {
        let root = TempDir::new("cli-hung");
        let missing = root.path().join("missing");
        assert_eq!(
            read_version(
                &mut command(&missing, root.path(), &["--version"]),
                Duration::from_millis(200)
            ),
            None
        );
        let hung = root.path().join("claude");
        write_script(&hung, "exec sleep 30");
        let start = Instant::now();
        assert_eq!(
            read_version(
                &mut command(&hung, root.path(), &["--version"]),
                Duration::from_millis(200)
            ),
            None
        );
        assert!(start.elapsed() < Duration::from_secs(5));

        write_script(
            &hung,
            "if [ \"$1\" = --version ]; then echo 2.1.0; exit 0; fi\nexec sleep 30",
        );
        let start = Instant::now();
        assert!(!refresh(
            command(&hung, root.path(), &["--version"]),
            command(&hung, root.path(), REFRESH_ARGS),
            Duration::from_secs(5),
            Duration::from_millis(300),
        ));
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn finds_claude_on_path_then_in_install_locations() {
        let root = TempDir::new("cli-find");
        let home = root.path().join("home");
        let on_path = root.path().join("bin");
        let local = home.join(".claude/local");
        std::fs::create_dir_all(&on_path).unwrap();
        std::fs::create_dir_all(&local).unwrap();
        write_script(&local.join("claude"), "exit 0");

        assert_eq!(
            find_claude(Some(on_path.clone().into()), Some(home.clone().into())),
            Some(local.join("claude"))
        );
        write_script(&on_path.join("claude"), "exit 0");
        assert_eq!(
            find_claude(Some(on_path.clone().into()), Some(home.clone().into())),
            Some(on_path.join("claude"))
        );
        // A non-executable file is not a candidate.
        std::fs::set_permissions(
            on_path.join("claude"),
            std::fs::Permissions::from_mode(0o644),
        )
        .unwrap();
        assert_eq!(
            find_claude(Some(on_path.into()), Some(home.into())),
            Some(local.join("claude"))
        );
    }
}
