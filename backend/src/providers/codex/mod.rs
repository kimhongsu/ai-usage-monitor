//! Codex adaptor: the Codex CLI's ChatGPT login from
//! `${CODEX_HOME:-~/.codex}/auth.json` and the usage endpoint the CLI's
//! `/status` reads (`GET https://chatgpt.com/backend-api/wham/usage`).
//!
//! Ported from the original `poller/codex.rs`, with one difference: an
//! expired login is not renewed by running `codex exec`, which would spend
//! Codex quota and start an agent. The backend only re-reads `auth.json`,
//! which the Codex CLI renews whenever it runs.

mod auth;
mod usage;

use std::path::PathBuf;

use crate::diag;
use crate::http;
use crate::provider::{ErrorKind, FetchContext, Provider, ProviderError, UsageData};
use auth::Tokens;

pub const USAGE_URL: &str = "https://chatgpt.com/backend-api/wham/usage";
const MAX_BODY_BYTES: u64 = 1024 * 1024;
const SIGN_IN_HINT: &str = "Run `codex` to renew the login, or `codex login` to sign in again";

pub struct CodexProvider {
    auth_path: Option<PathBuf>,
    usage_url: String,
    /// Unix seconds; a test hook.
    now: fn() -> i64,
}

impl CodexProvider {
    pub fn from_system() -> Self {
        Self {
            auth_path: auth::auth_path(),
            usage_url: USAGE_URL.into(),
            now: || http::now_ms().div_euclid(1000),
        }
    }

    fn read_tokens(&self) -> Result<Tokens, ProviderError> {
        let no_login = || {
            ProviderError::new(
                ErrorKind::NoCredentials,
                "No Codex ChatGPT login found; run `codex login` first",
            )
        };
        let path = self.auth_path.as_deref().ok_or_else(no_login)?;
        auth::read(path).ok_or_else(no_login)
    }

    fn fetch_usage(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError> {
        let tokens = self.read_tokens()?;
        if auth::expires_at(&tokens.access_token).is_some_and(|exp| exp <= (self.now)()) {
            diag::log("Codex access token has expired; not sending the usage request");
            return Err(ProviderError::new(
                ErrorKind::TokenExpired,
                format!("Codex login expired. {SIGN_IN_HINT}"),
            ));
        }
        match self.request(ctx, &tokens) {
            // The CLI may have renewed the login since we read it.
            Err(error) if error.kind == ErrorKind::Auth => match self.read_tokens() {
                Ok(renewed) if renewed != tokens => {
                    diag::log("auth.json changed; retrying with the renewed login");
                    self.request(ctx, &renewed)
                }
                _ => Err(error),
            },
            result => result,
        }
    }

    fn request(&self, ctx: &FetchContext, tokens: &Tokens) -> Result<UsageData, ProviderError> {
        let mut request = ctx
            .agent()
            .get(&self.usage_url)
            .header("Authorization", &format!("Bearer {}", tokens.access_token))
            .header("User-Agent", "codex-cli");
        if let Some(account_id) = &tokens.account_id {
            request = request.header("ChatGPT-Account-Id", account_id);
        }
        let mut response = request.call().map_err(|error| {
            diag::log(format!("Codex usage request failed: {error}"));
            ProviderError::network()
        })?;
        let status = response.status().as_u16();
        diag::log(format!(
            "GET Codex usage endpoint -> {status} (Retry-After: {})",
            http::retry_after(response.headers()).unwrap_or("none")
        ));
        ctx.record_response(status, response.headers());
        if !(200..300).contains(&status) {
            return Err(ProviderError::http(status, SIGN_IN_HINT));
        }
        let body = http::read_body(&mut response, MAX_BODY_BYTES).map_err(|error| {
            diag::log(format!("unable to read the Codex usage response: {error}"));
            ProviderError::unexpected()
        })?;
        let Some(parsed) = usage::parse_body(&body) else {
            diag::log("Codex usage response is not the expected JSON");
            return Err(ProviderError::unexpected());
        };
        let previous = usage::CreditsState::from_value(
            ctx.previous().and_then(|data| data.provider_state.as_ref()),
        );
        usage::into_usage_data(
            parsed,
            previous,
            tokens.account_id.as_deref(),
            self.source(),
        )
        .ok_or_else(|| {
            diag::log("Codex usage response has no rate limits");
            ProviderError::unexpected()
        })
    }
}

impl Provider for CodexProvider {
    fn id(&self) -> &'static str {
        "codex"
    }

    fn name(&self) -> &'static str {
        "Codex"
    }

    fn source(&self) -> Option<String> {
        self.auth_path
            .as_ref()
            .map(|path| path.display().to_string())
    }

    fn fetch(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError> {
        self.fetch_usage(ctx)
    }
}

#[cfg(test)]
mod tests;
