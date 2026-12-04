//! Codex CLI ChatGPT login from `${CODEX_HOME:-~/.codex}/auth.json`.
//!
//! Ported from the original `poller/codex.rs` (`codex_auth_path`,
//! `read_codex_credentials_at`). The file is only read, never written: the
//! Codex CLI renews its own tokens whenever it runs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::diag;

#[derive(Clone, PartialEq, Eq)]
pub struct Tokens {
    pub access_token: String,
    pub account_id: Option<String>,
}

// Keep the token out of `{:?}` output so it cannot leak into diagnostics.
impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("access_token", &"<redacted>")
            .field("account_id", &self.account_id.as_ref().map(|_| "<set>"))
            .finish()
    }
}

#[derive(Deserialize)]
struct AuthFile {
    tokens: Option<TokenData>,
}

#[derive(Deserialize)]
struct TokenData {
    access_token: Option<String>,
    account_id: Option<String>,
}

/// `$CODEX_HOME/auth.json` when `CODEX_HOME` is set and non-empty, otherwise
/// `~/.codex/auth.json`.
pub fn auth_path() -> Option<PathBuf> {
    auth_path_from(std::env::var_os("CODEX_HOME"), std::env::var_os("HOME"))
}

fn auth_path_from(codex_home: Option<OsString>, home: Option<OsString>) -> Option<PathBuf> {
    if let Some(dir) = codex_home.filter(|value| !value.is_empty()) {
        return Some(PathBuf::from(dir).join("auth.json"));
    }
    let home = home.filter(|value| !value.is_empty())?;
    Some(PathBuf::from(home).join(".codex").join("auth.json"))
}

pub fn read(path: &Path) -> Option<Tokens> {
    match std::fs::read_to_string(path) {
        Ok(content) => {
            let tokens = parse(&content);
            if tokens.is_none() {
                diag::log(format!(
                    "no usable ChatGPT login (tokens.access_token) in {}",
                    path.display()
                ));
            }
            tokens
        }
        Err(error) => {
            diag::log(format!(
                "unable to read Codex credentials at {}: {error}",
                path.display()
            ));
            None
        }
    }
}

/// Only the ChatGPT login (`tokens`) has usage limits. An API-key login
/// (`OPENAI_API_KEY`) is billed per token and has none.
pub fn parse(content: &str) -> Option<Tokens> {
    let file: AuthFile = serde_json::from_str(content).ok()?;
    let tokens = file.tokens?;
    let access_token = tokens
        .access_token
        .filter(|token| !token.trim().is_empty())?;
    Some(Tokens {
        access_token,
        account_id: tokens.account_id.filter(|id| !id.trim().is_empty()),
    })
}

/// The `exp` claim (Unix seconds) of a JWT access token, read without
/// verifying the signature. `None` when the token is not a readable JWT.
pub fn expires_at(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    let bytes = base64url_decode(payload)?;
    let claims: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    claims.get("exp")?.as_i64()
}

fn base64url_decode(input: &str) -> Option<Vec<u8>> {
    fn value(byte: u8) -> Option<u32> {
        match byte {
            b'A'..=b'Z' => Some(u32::from(byte - b'A')),
            b'a'..=b'z' => Some(u32::from(byte - b'a') + 26),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 52),
            b'-' | b'+' => Some(62),
            b'_' | b'/' => Some(63),
            _ => None,
        }
    }
    let input = input.trim_end_matches('=');
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buffer = 0u32;
    let mut bits = 0u32;
    for byte in input.bytes() {
        buffer = (buffer << 6) | value(byte)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auth_path_prefers_codex_home() {
        assert_eq!(
            auth_path_from(Some("/x/codex".into()), Some("/home/u".into())),
            Some(PathBuf::from("/x/codex/auth.json"))
        );
        assert_eq!(
            auth_path_from(Some("".into()), Some("/home/u".into())),
            Some(PathBuf::from("/home/u/.codex/auth.json"))
        );
        assert_eq!(auth_path_from(None, None), None);
    }

    #[test]
    fn parses_only_the_chatgpt_login() {
        let tokens = parse(
            r#"{"auth_mode":"chatgpt","OPENAI_API_KEY":null,
                "tokens":{"id_token":"x","access_token":"fixture-access","refresh_token":"r",
                          "account_id":"fixture-account"},"last_refresh":"2026-12-01T00:00:00Z"}"#,
        )
        .unwrap();
        assert_eq!(tokens.access_token, "fixture-access");
        assert_eq!(tokens.account_id.as_deref(), Some("fixture-account"));

        assert_eq!(
            parse(r#"{"OPENAI_API_KEY":"sk-fixture","tokens":null}"#),
            None
        );
        assert_eq!(parse(r#"{"tokens":{"access_token":"  "}}"#), None);
        assert_eq!(parse("not json"), None);
        let no_account = parse(r#"{"tokens":{"access_token":"a","account_id":""}}"#).unwrap();
        assert_eq!(no_account.account_id, None);
    }

    #[test]
    fn debug_output_hides_the_token() {
        let tokens = Tokens {
            access_token: "fixture-secret".into(),
            account_id: Some("fixture-account".into()),
        };
        let debug = format!("{tokens:?}");
        assert!(!debug.contains("fixture-secret"), "{debug}");
        assert!(!debug.contains("fixture-account"), "{debug}");
    }

    #[test]
    fn reads_the_jwt_expiry() {
        // {"alg":"none"}.{"exp":1800000000,"sub":"fixture"}.
        let token = "eyJhbGciOiJub25lIn0.eyJleHAiOjE4MDAwMDAwMDAsInN1YiI6ImZpeHR1cmUifQ.";
        assert_eq!(expires_at(token), Some(1_800_000_000));
        assert_eq!(expires_at("opaque-token"), None);
        assert_eq!(expires_at("a.!!!.c"), None);
    }
}
