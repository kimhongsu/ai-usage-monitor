//! The shared HTTP agent and small response helpers. Providers only build
//! requests and parse responses; timeouts, proxy use and status handling are
//! the same for all of them.

use std::io::Read;
use std::time::{Duration, SystemTime};

use ureq::http::HeaderMap;

pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub type Response = ureq::http::Response<ureq::Body>;

/// `use_env_proxy=false` keeps tests against a local server off any proxy.
pub fn agent(use_env_proxy: bool) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .timeout_global(Some(REQUEST_TIMEOUT))
        // Providers inspect the status and Retry-After themselves.
        .http_status_as_error(false);
    if !use_env_proxy {
        config = config.proxy(None);
    }
    config.build().into()
}

/// Reads at most `max_bytes` of the body as text.
pub fn read_body(response: &mut Response, max_bytes: u64) -> std::io::Result<String> {
    let mut body = String::new();
    response
        .body_mut()
        .as_reader()
        .take(max_bytes)
        .read_to_string(&mut body)?;
    Ok(body)
}

pub fn retry_after(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(ureq::http::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}
