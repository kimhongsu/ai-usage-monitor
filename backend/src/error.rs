//! Poll failures and their mapping onto the schema-1 `error.kind` values.

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PollError {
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
    /// Requests are paused by a stored Retry-After cooldown.
    CoolingDown(u16),
}

impl PollError {
    /// `error.kind` in the stdout JSON.
    pub fn kind(self) -> &'static str {
        match self {
            Self::NoCredentials => "no_credentials",
            Self::TokenExpired => "token_expired",
            Self::HttpStatus(401 | 403) => "auth",
            Self::HttpStatus(429) | Self::CoolingDown(_) => "rate_limited",
            Self::HttpStatus(_) => "http",
            Self::NetworkError => "network",
            Self::UnexpectedResponse | Self::RequestFailed => "unexpected",
        }
    }

    pub fn status(self) -> Option<u16> {
        match self {
            Self::HttpStatus(status) | Self::CoolingDown(status) => Some(status),
            _ => None,
        }
    }

    pub fn message(self) -> String {
        match self {
            Self::NoCredentials => {
                "No usable Claude Code login found; run `claude` and sign in first".into()
            }
            Self::TokenExpired => {
                "Login expired and could not be renewed; run `claude` and sign in again".into()
            }
            Self::NetworkError => "Service unreachable; retrying at the next refresh".into(),
            Self::UnexpectedResponse | Self::RequestFailed => {
                "Unexpected usage response; retrying at the next refresh".into()
            }
            Self::CoolingDown(_) => {
                "Rate limited; waiting for the server's Retry-After before asking again".into()
            }
            Self::HttpStatus(code) => {
                let reason = ureq::http::StatusCode::from_u16(code)
                    .ok()
                    .and_then(|status| status.canonical_reason())
                    .unwrap_or("Request failed");
                let action = match self.kind() {
                    "auth" => "Sign in again with `claude`",
                    _ => "Retrying at the next refresh",
                };
                format!("HTTP {code}: {reason}. {action}")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_follow_the_schema() {
        assert_eq!(PollError::NoCredentials.kind(), "no_credentials");
        assert_eq!(PollError::TokenExpired.kind(), "token_expired");
        assert_eq!(PollError::HttpStatus(401).kind(), "auth");
        assert_eq!(PollError::HttpStatus(403).kind(), "auth");
        assert_eq!(PollError::HttpStatus(429).kind(), "rate_limited");
        assert_eq!(PollError::CoolingDown(503).kind(), "rate_limited");
        assert_eq!(PollError::HttpStatus(500).kind(), "http");
        assert_eq!(PollError::HttpStatus(404).kind(), "http");
        assert_eq!(PollError::NetworkError.kind(), "network");
        assert_eq!(PollError::UnexpectedResponse.kind(), "unexpected");
        assert_eq!(PollError::RequestFailed.kind(), "unexpected");
    }

    #[test]
    fn statuses_are_kept_only_for_http_failures() {
        assert_eq!(PollError::HttpStatus(429).status(), Some(429));
        assert_eq!(PollError::CoolingDown(503).status(), Some(503));
        assert_eq!(PollError::NetworkError.status(), None);
        assert!(PollError::HttpStatus(401).message().starts_with("HTTP 401"));
    }
}
