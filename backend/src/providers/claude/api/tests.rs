use super::*;
use crate::retry_after::Cooldown;
use crate::testutil::{MockServer, response};
use std::net::TcpListener;
use std::time::{Duration, Instant};

pub const USAGE_BODY: &str = include_str!("../usage/fixtures/claude.json");

pub fn api_for(server: &MockServer) -> Api {
    Api::with_urls(&server.url("/api/oauth/usage"), &server.url("/v1/messages"))
}

fn fetch_with(api: &Api, cooldown: &mut Option<Cooldown>) -> Result<ClaudeUsage, ClaudeError> {
    let agent = http::agent(false);
    let ctx = FetchContext::new(&agent, *cooldown, false);
    let result = api.fetch_usage(&ctx, "fixture-token");
    *cooldown = ctx.cooldown();
    result
}

fn fetch(server: &MockServer, cooldown: &mut Option<Cooldown>) -> Result<ClaudeUsage, ClaudeError> {
    fetch_with(&api_for(server), cooldown)
}

#[test]
fn usage_endpoint_success_sends_oauth_headers_and_parses_the_body() {
    let server = MockServer::start(vec![response("200 OK", &[], USAGE_BODY)]);
    let mut cooldown = None;
    let data = fetch(&server, &mut cooldown).unwrap();
    assert_eq!(data.session.percentage, 42.0);
    let seen = server.seen();
    assert_eq!(server.paths(), ["GET /api/oauth/usage"]);
    assert_eq!(
        seen[0].header("authorization"),
        Some("Bearer fixture-token")
    );
    assert_eq!(seen[0].header("anthropic-beta"), Some("oauth-2025-04-20"));
    assert_eq!(cooldown, None);
}

#[test]
fn rate_limits_and_server_errors_never_trigger_the_messages_fallback() {
    for (status, code) in [
        ("429 Too Many Requests", 429),
        ("500 Internal Server Error", 500),
        ("503 Service Unavailable", 503),
    ] {
        let server = MockServer::start(vec![response(status, &[("Retry-After", "120")], "{}")]);
        let mut cooldown = None;
        assert_eq!(
            fetch(&server, &mut cooldown),
            Err(ClaudeError::HttpStatus(code))
        );
        assert_eq!(server.paths(), ["GET /api/oauth/usage"], "{status}");
        let cooldown = cooldown.expect("Retry-After starts a cooldown");
        assert_eq!(cooldown.delay_ms, 120_000);
        assert_eq!(cooldown.status, code);
    }
}

#[test]
fn auth_failures_stop_without_fallback() {
    for (status, code) in [("401 Unauthorized", 401), ("403 Forbidden", 403)] {
        let server = MockServer::start(vec![response(status, &[], "{}")]);
        let mut cooldown = None;
        assert_eq!(
            fetch(&server, &mut cooldown),
            Err(ClaudeError::HttpStatus(code))
        );
        assert_eq!(server.paths(), ["GET /api/oauth/usage"]);
        assert_eq!(cooldown, None);
    }
}

#[test]
fn unsupported_endpoint_falls_back_to_messages_headers() {
    let server = MockServer::start(vec![
        response("404 Not Found", &[], "{}"),
        response(
            "200 OK",
            &[
                ("anthropic-ratelimit-unified-5h-utilization", "0.25"),
                ("anthropic-ratelimit-unified-5h-reset", "1800000000"),
                ("anthropic-ratelimit-unified-7d-utilization", "0.5"),
                ("anthropic-ratelimit-unified-7d-reset", "1800100000"),
            ],
            "{}",
        ),
    ]);
    let mut cooldown = None;
    let data = fetch(&server, &mut cooldown).unwrap();
    assert_eq!(data.session.percentage, 25.0);
    assert_eq!(data.weekly.resets_at, Some(1_800_100_000));
    assert_eq!(
        server.paths(),
        ["GET /api/oauth/usage", "POST /v1/messages"]
    );
    let probe = &server.seen()[1];
    assert_eq!(probe.header("anthropic-version"), Some("2023-06-01"));
    assert_eq!(probe.header("authorization"), Some("Bearer fixture-token"));
}

#[test]
fn messages_probe_reads_headers_from_a_429_without_recording_a_cooldown() {
    let server = MockServer::start(vec![
        response("404 Not Found", &[], "{}"),
        response(
            "429 Too Many Requests",
            &[
                ("Retry-After", "7200"),
                ("anthropic-ratelimit-unified-5h-utilization", "1"),
                ("anthropic-ratelimit-unified-7d-utilization", "0.6"),
            ],
            "{}",
        ),
    ]);
    let mut cooldown = None;
    let data = fetch(&server, &mut cooldown).unwrap();
    assert_eq!(data.session.percentage, 100.0);
    assert_eq!(data.weekly.percentage, 60.0);
    assert_eq!(cooldown, None);
}

#[test]
fn missing_reset_times_are_filled_from_messages_headers_only() {
    let server = MockServer::start(vec![
        response(
            "200 OK",
            &[],
            r#"{"five_hour":{"utilization":29,"resets_at":null},"seven_day":{"utilization":26,"resets_at":"2030-01-03T00:00:00Z"}}"#,
        ),
        response(
            "200 OK",
            &[
                ("anthropic-ratelimit-unified-5h-utilization", "0.9"),
                ("anthropic-ratelimit-unified-5h-reset", "1800000000"),
                ("anthropic-ratelimit-unified-7d-reset", "1800100000"),
            ],
            "{}",
        ),
    ]);
    let mut cooldown = None;
    let data = fetch(&server, &mut cooldown).unwrap();
    assert_eq!(data.session.percentage, 29.0, "usage is never replaced");
    assert_eq!(data.session.resets_at, Some(1_800_000_000));
    assert_eq!(
        data.weekly.resets_at,
        usage::parse_iso8601(Some("2030-01-03T00:00:00Z"))
    );
}

#[test]
fn malformed_bodies_and_dead_servers_are_classified() {
    let server = MockServer::start(vec![response("200 OK", &[], "not json")]);
    assert_eq!(
        fetch(&server, &mut None),
        Err(ClaudeError::UnexpectedResponse)
    );

    // Bind then drop a listener to get a port with nothing behind it.
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let api = Api::with_urls(
        &format!("http://{address}/api/oauth/usage"),
        &format!("http://{address}/v1/messages"),
    );
    let start = Instant::now();
    assert_eq!(fetch_with(&api, &mut None), Err(ClaudeError::NetworkError));
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn status_classification_matches_the_original() {
    assert_eq!(classify_status(200), None);
    assert_eq!(classify_status(401), Some(UsageEndpointFailure::Auth));
    assert_eq!(classify_status(403), Some(UsageEndpointFailure::Auth));
    assert_eq!(classify_status(429), Some(UsageEndpointFailure::Transient));
    assert_eq!(classify_status(500), Some(UsageEndpointFailure::Transient));
    assert_eq!(classify_status(503), Some(UsageEndpointFailure::Transient));
    assert_eq!(
        classify_status(404),
        Some(UsageEndpointFailure::Unsupported)
    );
    assert_eq!(
        classify_status(400),
        Some(UsageEndpointFailure::Unsupported)
    );
}
