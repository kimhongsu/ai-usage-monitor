//! HTTP access to the usage endpoint and the Messages API fallback.
//!
//! Ported from the original `poller/claude.rs` (`fetch_usage_with_fallback`,
//! `try_usage_endpoint`, `fetch_usage_via_messages`). Failure classification:
//!
//! - 401/403: the login was rejected.
//! - 429, 5xx, network: transient. Never fall back to the Messages API, which
//!   would spend real quota and add load during a rate limit.
//! - Any other 4xx: the endpoint is unusable for this account, which is what
//!   the Messages API fallback is for.

use std::io::Read;
use std::time::{Duration, SystemTime};

use crate::diag;
use crate::error::PollError;
use crate::retry_after::{self, Cooldown};
use crate::usage::{self, UsageData};

pub const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
pub const MESSAGES_URL: &str = "https://api.anthropic.com/v1/messages";
// Keep header probes on the low-cost Haiku tier.
const MODEL_FALLBACK_CHAIN: &[&str] = &["claude-haiku-4-5"];
const MAX_BODY_BYTES: u64 = 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

type HttpResponse = ureq::http::Response<ureq::Body>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsageEndpointFailure {
    Auth,
    Transient,
    Unsupported,
}

pub fn classify_status(status: u16) -> Option<UsageEndpointFailure> {
    match status {
        401 | 403 => Some(UsageEndpointFailure::Auth),
        429 | 500..=599 => Some(UsageEndpointFailure::Transient),
        400..=499 => Some(UsageEndpointFailure::Unsupported),
        _ => None,
    }
}

pub struct Client {
    agent: ureq::Agent,
    usage_url: String,
    messages_url: String,
}

impl Client {
    pub fn new() -> Self {
        Self::with_urls(USAGE_URL, MESSAGES_URL, true)
    }

    /// `use_env_proxy=false` keeps tests against a local server off any proxy.
    pub fn with_urls(usage_url: &str, messages_url: &str, use_env_proxy: bool) -> Self {
        let mut config = ureq::Agent::config_builder()
            .timeout_global(Some(REQUEST_TIMEOUT))
            // Inspect status and Retry-After ourselves.
            .http_status_as_error(false);
        if !use_env_proxy {
            config = config.proxy(None);
        }
        Self {
            agent: config.build().into(),
            usage_url: usage_url.to_string(),
            messages_url: messages_url.to_string(),
        }
    }

    /// Usage endpoint first, Messages API only when the endpoint is
    /// unsupported, and Messages headers only to fill in missing reset times.
    /// Updates `cooldown` from the usage endpoint's response.
    pub fn fetch_usage(
        &self,
        token: &str,
        cooldown: &mut Option<Cooldown>,
        manual_probe: bool,
    ) -> Result<UsageData, PollError> {
        if let Some(data) = self.try_usage_endpoint(token, cooldown, manual_probe)? {
            if data.missing_reset_times() {
                diag::log("usage response lacks reset times; reading them from Messages headers");
                if let Ok(fallback) = self.fetch_usage_via_messages(token) {
                    let mut merged = data;
                    merged.fill_missing_reset_times(&fallback);
                    return Ok(merged);
                }
            }
            return Ok(data);
        }
        let result = self.fetch_usage_via_messages(token);
        if result.is_err() {
            diag::log("usage endpoint and Messages API fallback both failed");
        }
        result
    }

    fn try_usage_endpoint(
        &self,
        token: &str,
        cooldown: &mut Option<Cooldown>,
        manual_probe: bool,
    ) -> Result<Option<UsageData>, PollError> {
        let response = self
            .agent
            .get(&self.usage_url)
            .header("Authorization", &format!("Bearer {token}"))
            .header("anthropic-beta", "oauth-2025-04-20")
            .call();
        let mut response = match response {
            Ok(response) => response,
            Err(error) => {
                diag::log(format!("usage endpoint request failed: {error}"));
                return Err(PollError::NetworkError);
            }
        };
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get(ureq::http::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok());
        diag::log(format!(
            "GET usage endpoint -> {status} (Retry-After: {})",
            retry_after.unwrap_or("none")
        ));
        retry_after::record_response(
            cooldown,
            status,
            retry_after,
            manual_probe,
            now_ms(),
            SystemTime::now(),
        );

        match classify_status(status) {
            Some(UsageEndpointFailure::Auth) => {
                diag::log("usage endpoint rejected the login; re-login required");
                Err(PollError::HttpStatus(status))
            }
            Some(UsageEndpointFailure::Transient) => {
                diag::log("usage endpoint temporarily unavailable");
                Err(PollError::HttpStatus(status))
            }
            Some(UsageEndpointFailure::Unsupported) => {
                diag::log("usage endpoint unavailable for this account; trying the Messages API");
                Ok(None)
            }
            None => {
                let body = read_body(&mut response)?;
                usage::parse_usage_body(&body).map(Some)
            }
        }
    }

    /// Reads usage from Messages API rate-limit headers. A 429 still carries
    /// them, so these probes neither record nor obey the cooldown.
    pub fn fetch_usage_via_messages(&self, token: &str) -> Result<UsageData, PollError> {
        let mut last_error = PollError::RequestFailed;
        for model in MODEL_FALLBACK_CHAIN {
            let body = serde_json::json!({
                "model": model,
                "max_tokens": 1,
                "messages": [{"role": "user", "content": "."}]
            });
            let response = match self
                .agent
                .post(&self.messages_url)
                .header("Authorization", &format!("Bearer {token}"))
                .header("anthropic-version", "2023-06-01")
                .header("anthropic-beta", "oauth-2025-04-20")
                .send_json(&body)
            {
                Ok(response) => response,
                Err(error) => {
                    diag::log(format!("Messages API request failed: {error}"));
                    last_error = PollError::NetworkError;
                    continue;
                }
            };
            let status = response.status().as_u16();
            diag::log(format!("POST Messages API (header probe) -> {status}"));
            if status == 401 || status == 403 {
                return Err(PollError::HttpStatus(status));
            }
            if usage::has_rate_limit_headers(response.headers()) {
                return Ok(usage::parse_rate_limit_headers(response.headers()));
            }
            last_error = if status >= 400 {
                PollError::HttpStatus(status)
            } else {
                PollError::RequestFailed
            };
        }
        Err(last_error)
    }
}

fn read_body(response: &mut HttpResponse) -> Result<String, PollError> {
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(MAX_BODY_BYTES)
        .read_to_string(&mut body)
        .map_err(|error| {
            diag::log(format!("unable to read the usage response: {error}"));
            PollError::UnexpectedResponse
        })?;
    Ok(body)
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[cfg(test)]
pub mod tests;
