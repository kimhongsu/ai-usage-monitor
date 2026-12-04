//! Claude Code fetch failures and their mapping onto the common
//! [`ProviderError`].

use crate::provider::{ErrorKind, ProviderError};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaudeError {
    NoCredentials,
    TokenExpired,
    /// The request could not be sent or the connection failed.
    NetworkError,
    /// The server answered, but not with usable usage data.
    UnexpectedResponse,
    /// The Messages API answered without any rate-limit headers.
    RequestFailed,
    /// Keep the HTTP status so the widget can explain the failure.
    HttpStatus(u16),
}

impl From<ClaudeError> for ProviderError {
    fn from(error: ClaudeError) -> Self {
        match error {
            ClaudeError::NoCredentials => ProviderError::new(
                ErrorKind::NoCredentials,
                "No usable Claude Code login found; run `claude` and sign in first",
            ),
            ClaudeError::TokenExpired => ProviderError::new(
                ErrorKind::TokenExpired,
                "Login expired and could not be renewed; run `claude` and sign in again",
            ),
            ClaudeError::NetworkError => ProviderError::network(),
            ClaudeError::UnexpectedResponse | ClaudeError::RequestFailed => {
                ProviderError::unexpected()
            }
            ClaudeError::HttpStatus(status) => {
                ProviderError::http(status, "Sign in again with `claude`")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(error: ClaudeError) -> &'static str {
        ProviderError::from(error).kind.as_str()
    }

    #[test]
    fn kinds_follow_the_schema() {
        assert_eq!(kind(ClaudeError::NoCredentials), "no_credentials");
        assert_eq!(kind(ClaudeError::TokenExpired), "token_expired");
        assert_eq!(kind(ClaudeError::HttpStatus(401)), "auth");
        assert_eq!(kind(ClaudeError::HttpStatus(403)), "auth");
        assert_eq!(kind(ClaudeError::HttpStatus(429)), "rate_limited");
        assert_eq!(kind(ClaudeError::HttpStatus(500)), "http");
        assert_eq!(kind(ClaudeError::HttpStatus(404)), "http");
        assert_eq!(kind(ClaudeError::NetworkError), "network");
        assert_eq!(kind(ClaudeError::UnexpectedResponse), "unexpected");
        assert_eq!(kind(ClaudeError::RequestFailed), "unexpected");
    }

    #[test]
    fn statuses_are_kept_only_for_http_failures() {
        assert_eq!(
            ProviderError::from(ClaudeError::HttpStatus(429)).status,
            Some(429)
        );
        assert_eq!(ProviderError::from(ClaudeError::NetworkError).status, None);
        let auth = ProviderError::from(ClaudeError::HttpStatus(401)).message;
        assert!(auth.starts_with("HTTP 401"), "{auth}");
        assert!(auth.contains("`claude`"), "{auth}");
    }
}
