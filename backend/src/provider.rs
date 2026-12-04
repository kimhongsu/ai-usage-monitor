//! The provider abstraction: what every adaptor in `src/providers/<id>/`
//! implements, and the provider-neutral data it returns.
//!
//! Common code (poll, state, cooldown, output) only sees these types and the
//! provider id and name as data. Adaptors own endpoints, headers, credentials
//! and parsing.

use std::cell::Cell;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};
use ureq::http::HeaderMap;

use crate::http;
use crate::retry_after::{self, Cooldown};

pub use crate::providers::registry;

pub trait Provider {
    /// Stable id used on the command line, in state file names and in JSON.
    fn id(&self) -> &'static str;
    /// Display name.
    fn name(&self) -> &'static str;
    /// Where the login is read from, reported as `source` even when the
    /// fetch fails. `None` when there is nothing useful to show.
    fn source(&self) -> Option<String> {
        None
    }
    fn fetch(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError>;
}

// ------------------------------------------------------------ usage data ---

/// One usage window. `percentage` is the share used, 0 to 100.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageSection {
    pub available: bool,
    pub percentage: f64,
    /// Unix seconds.
    pub resets_at: Option<i64>,
}

/// Paid extra usage.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CreditsSection {
    /// Share of the cap already spent, 0 to 100.
    pub percentage: f64,
    /// What is left, in whole currency units.
    pub remaining: f64,
    /// The cap, in whole currency units.
    pub total: f64,
}

/// A model-scoped quota.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ModelUsage {
    /// Unique within one provider's `models`.
    pub id: String,
    pub label: String,
    pub usage: UsageSection,
    /// Provider-specific limit kind, passed through to the JSON.
    pub kind: String,
    pub active: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageData {
    pub session: UsageSection,
    pub weekly: UsageSection,
    #[serde(default)]
    pub credits: Option<CreditsSection>,
    #[serde(default)]
    pub models: Vec<ModelUsage>,
    #[serde(default)]
    pub source: Option<String>,
    /// Label for the `weekly` bar when it holds another window (e.g. `30d`).
    /// `None` means the usual seven-day window.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weekly_label: Option<String>,
    /// Adaptor-private data kept with the snapshot between polls (never
    /// printed). Read it back through [`FetchContext::previous`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_state: Option<serde_json::Value>,
}

// ---------------------------------------------------------------- errors ---

/// `error.kind` in the stdout JSON.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    NoCredentials,
    TokenExpired,
    Auth,
    RateLimited,
    Network,
    Http,
    Unexpected,
    UnknownProvider,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NoCredentials => "no_credentials",
            Self::TokenExpired => "token_expired",
            Self::Auth => "auth",
            Self::RateLimited => "rate_limited",
            Self::Network => "network",
            Self::Http => "http",
            Self::Unexpected => "unexpected",
            Self::UnknownProvider => "unknown_provider",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderError {
    pub kind: ErrorKind,
    /// Shown to the user as is.
    pub message: String,
    /// The HTTP status behind the failure, if any.
    pub status: Option<u16>,
}

impl ProviderError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
            status: None,
        }
    }

    /// An HTTP failure. 401/403 are `auth` and get `sign_in_hint` as the
    /// suggested action, 429 is `rate_limited`, anything else `http`.
    pub fn http(status: u16, sign_in_hint: &str) -> Self {
        let kind = match status {
            401 | 403 => ErrorKind::Auth,
            429 => ErrorKind::RateLimited,
            _ => ErrorKind::Http,
        };
        let reason = ureq::http::StatusCode::from_u16(status)
            .ok()
            .and_then(|status| status.canonical_reason())
            .unwrap_or("Request failed");
        let action = match kind {
            ErrorKind::Auth => sign_in_hint,
            _ => "Retrying at the next refresh",
        };
        Self {
            kind,
            message: format!("HTTP {status}: {reason}. {action}"),
            status: Some(status),
        }
    }

    pub fn network() -> Self {
        Self::new(
            ErrorKind::Network,
            "Service unreachable; retrying at the next refresh",
        )
    }

    pub fn unexpected() -> Self {
        Self::new(
            ErrorKind::Unexpected,
            "Unexpected usage response; retrying at the next refresh",
        )
    }

    /// Requests are paused by a stored Retry-After cooldown.
    pub fn cooling_down(status: u16) -> Self {
        Self {
            kind: ErrorKind::RateLimited,
            message: "Rate limited; waiting for the server's Retry-After before asking again"
                .into(),
            status: Some(status),
        }
    }

    pub fn unknown_provider(id: &str) -> Self {
        Self::new(
            ErrorKind::UnknownProvider,
            format!("Unknown provider `{id}`"),
        )
    }
}

// --------------------------------------------------------- fetch context ---

/// What a provider gets for one fetch: the shared HTTP agent, the
/// provider's Retry-After cooldown and its last good snapshot.
pub struct FetchContext<'a> {
    agent: &'a ureq::Agent,
    manual_probe: bool,
    cooldown: Cell<Option<Cooldown>>,
    previous: Option<&'a UsageData>,
}

impl<'a> FetchContext<'a> {
    pub fn new(agent: &'a ureq::Agent, cooldown: Option<Cooldown>, manual_probe: bool) -> Self {
        Self {
            agent,
            manual_probe,
            cooldown: Cell::new(cooldown),
            previous: None,
        }
    }

    /// The last good snapshot of this provider, if any.
    pub fn with_previous(mut self, previous: Option<&'a UsageData>) -> Self {
        self.previous = previous;
        self
    }

    pub fn agent(&self) -> &ureq::Agent {
        self.agent
    }

    pub fn previous(&self) -> Option<&'a UsageData> {
        self.previous
    }

    /// Feeds the status and `Retry-After` of a response from the provider's
    /// primary usage request into the cooldown. Call it only for requests
    /// whose rate limit should pause polling; a 2xx clears the cooldown.
    pub fn record_response(&self, status: u16, headers: &HeaderMap) {
        let mut cooldown = self.cooldown.get();
        retry_after::record_response(
            &mut cooldown,
            status,
            http::retry_after(headers),
            self.manual_probe,
            http::now_ms(),
            SystemTime::now(),
        );
        self.cooldown.set(cooldown);
    }

    pub fn cooldown(&self) -> Option<Cooldown> {
        self.cooldown.get()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn http_errors_map_onto_kinds() {
        assert_eq!(ProviderError::http(401, "x").kind, ErrorKind::Auth);
        assert_eq!(ProviderError::http(403, "x").kind, ErrorKind::Auth);
        assert_eq!(ProviderError::http(429, "x").kind, ErrorKind::RateLimited);
        assert_eq!(ProviderError::http(500, "x").kind, ErrorKind::Http);
        assert_eq!(ProviderError::http(404, "x").kind, ErrorKind::Http);
        assert_eq!(ProviderError::http(429, "x").status, Some(429));
        assert_eq!(
            ProviderError::http(401, "Sign in again").message,
            "HTTP 401: Unauthorized. Sign in again"
        );
        assert_eq!(
            ProviderError::cooling_down(503).kind,
            ErrorKind::RateLimited
        );
        assert_eq!(ProviderError::cooling_down(503).status, Some(503));
        assert_eq!(ProviderError::network().status, None);
    }

    #[test]
    fn kinds_serialize_as_their_schema_names() {
        for kind in [
            ErrorKind::NoCredentials,
            ErrorKind::TokenExpired,
            ErrorKind::Auth,
            ErrorKind::RateLimited,
            ErrorKind::Network,
            ErrorKind::Http,
            ErrorKind::Unexpected,
            ErrorKind::UnknownProvider,
        ] {
            assert_eq!(
                serde_json::to_value(kind).unwrap(),
                serde_json::Value::from(kind.as_str())
            );
        }
    }
}
