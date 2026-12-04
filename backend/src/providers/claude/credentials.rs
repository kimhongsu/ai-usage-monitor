//! Claude Code OAuth credentials from `${CLAUDE_CONFIG_DIR:-~/.claude}/.credentials.json`.
//!
//! Ported from the original `poller/claude.rs`, Linux CLI path only. The file
//! is never written: an expired token is renewed by letting the Claude CLI run
//! (`cli::refresh`) and then re-reading the file.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use super::error::ClaudeError;
use crate::diag;

pub struct Credentials {
    pub access_token: String,
    /// Milliseconds since the Unix epoch, as written by the Claude CLI.
    pub expires_at: Option<i64>,
}

// Keep the token out of `{:?}` output so it cannot leak into diagnostics.
impl std::fmt::Debug for Credentials {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credentials")
            .field("access_token", &"<redacted>")
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// The Claude config directory: `$CLAUDE_CONFIG_DIR` when set and non-empty,
/// otherwise `~/.claude`.
pub fn config_dir() -> Option<PathBuf> {
    config_dir_from(
        std::env::var_os("CLAUDE_CONFIG_DIR"),
        std::env::var_os("HOME"),
    )
}

fn config_dir_from(
    explicit: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = explicit.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    let home = home.filter(|value| !value.is_empty())?;
    Some(PathBuf::from(home).join(".claude"))
}

pub fn credentials_path() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join(".credentials.json"))
}

pub fn read(path: &Path) -> Option<Credentials> {
    match std::fs::read_to_string(path) {
        Ok(content) => {
            let credentials = parse(&content);
            if credentials.is_none() {
                diag::log(format!(
                    "no usable claudeAiOauth token in {}",
                    path.display()
                ));
            }
            credentials
        }
        Err(error) => {
            diag::log(format!(
                "unable to read credentials at {}: {error}",
                path.display()
            ));
            None
        }
    }
}

/// Only `claudeAiOauth` is the Claude.ai login. Other entries such as
/// `mcpOAuth` hold tokens for MCP servers and must never be used here.
pub fn parse(content: &str) -> Option<Credentials> {
    let json: serde_json::Value = serde_json::from_str(content).ok()?;
    let oauth = json.get("claudeAiOauth")?;
    Some(Credentials {
        access_token: oauth
            .get("accessToken")?
            .as_str()
            .filter(|token| !token.trim().is_empty())?
            .to_string(),
        expires_at: oauth.get("expiresAt").and_then(serde_json::Value::as_i64),
    })
}

pub fn is_token_expired(expires_at: Option<i64>) -> bool {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64;
    is_token_expired_at(expires_at, now)
}

fn is_token_expired_at(expires_at: Option<i64>, now_ms: i64) -> bool {
    expires_at.is_some_and(|expires_at| now_ms >= expires_at)
}

/// Returns usable credentials, renewing an expired token through `refresh`
/// and one re-read. Mirrors the original `refresh_credentials_with`, minus the
/// Windows desktop-app fallback.
pub fn refresh_with(
    credentials: Credentials,
    refresh: impl FnOnce(),
    reread: impl FnOnce() -> Option<Credentials>,
) -> Result<Credentials, ClaudeError> {
    if !is_token_expired(credentials.expires_at) {
        return Ok(credentials);
    }
    diag::log("Claude token expired; asking the Claude CLI to refresh it");
    refresh();
    reread()
        .filter(|credentials| !is_token_expired(credentials.expires_at))
        .ok_or(ClaudeError::TokenExpired)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn reads_only_the_claude_ai_login() {
        let credentials = parse(
            r#"{
                "claudeAiOauth": {"accessToken": "fixture-claude", "refreshToken": "r", "expiresAt": 1800000000000,
                                  "scopes": ["user:inference"], "subscriptionType": "max"},
                "mcpOAuth": {"plugin:x|1": {"accessToken": "fixture-mcp", "expiresAt": 1}}
            }"#,
        )
        .unwrap();
        assert_eq!(credentials.access_token, "fixture-claude");
        assert_eq!(credentials.expires_at, Some(1_800_000_000_000));
    }

    #[test]
    fn never_falls_back_to_mcp_or_top_level_tokens() {
        for content in [
            r#"{"mcpOAuth": {"plugin:x|1": {"accessToken": "fixture-mcp"}}}"#,
            r#"{"accessToken": "fixture-top-level"}"#,
            r#"{"claudeAiOauth": {"accessToken": ""}, "mcpOAuth": {"a": {"accessToken": "fixture-mcp"}}}"#,
            r#"{"claudeAiOauth": {"accessToken": "   "}}"#,
            r#"{"claudeAiOauth": {"accessToken": 42}}"#,
            r#"{"claudeAiOauth": null}"#,
            "not json",
            "",
        ] {
            assert!(parse(content).is_none(), "{content}");
        }
    }

    #[test]
    fn missing_or_malformed_expiry_is_treated_as_not_expired() {
        let credentials =
            parse(r#"{"claudeAiOauth": {"accessToken": "fixture", "expiresAt": "soon"}}"#).unwrap();
        assert_eq!(credentials.expires_at, None);
        assert!(!is_token_expired(None));
        assert!(is_token_expired_at(Some(1000), 1000));
        assert!(!is_token_expired_at(Some(1001), 1000));
    }

    #[test]
    fn config_dir_honours_claude_config_dir() {
        assert_eq!(
            config_dir_from(Some(OsString::from("/tmp/work")), Some("/home/u".into())),
            Some(PathBuf::from("/tmp/work"))
        );
        assert_eq!(
            config_dir_from(Some(OsString::new()), Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.claude"))
        );
        assert_eq!(
            config_dir_from(None, Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.claude"))
        );
        assert_eq!(config_dir_from(None, None), None);
    }

    fn creds(token: &str, expires_at: Option<i64>) -> Credentials {
        Credentials {
            access_token: token.into(),
            expires_at,
        }
    }

    #[test]
    fn fresh_tokens_skip_refresh_and_reread() {
        let credentials = refresh_with(
            creds("fresh", Some(i64::MAX)),
            || panic!("a fresh token needs no refresh"),
            || panic!("a fresh token needs no reread"),
        )
        .unwrap();
        assert_eq!(credentials.access_token, "fresh");
    }

    #[test]
    fn expired_tokens_refresh_then_use_the_reread_file() {
        let mut refreshed = false;
        let credentials = refresh_with(
            creds("expired", Some(0)),
            || refreshed = true,
            || Some(creds("renewed", Some(i64::MAX))),
        )
        .unwrap();
        assert!(refreshed);
        assert_eq!(credentials.access_token, "renewed");
    }

    #[test]
    fn failed_refresh_reports_token_expired() {
        for reread in [None, Some(0)] {
            let outcome = refresh_with(
                creds("expired", Some(0)),
                || {},
                || reread.map(|expires_at| creds("still-expired", Some(expires_at))),
            );
            assert_eq!(outcome.unwrap_err(), ClaudeError::TokenExpired);
        }
    }

    #[test]
    fn debug_output_redacts_the_token() {
        let text = format!("{:?}", creds("fixture-secret", Some(1)));
        assert!(!text.contains("fixture-secret"));
    }
}
