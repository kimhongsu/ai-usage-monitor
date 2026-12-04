use super::*;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// One request as the mock server saw it.
#[derive(Clone, Debug)]
pub struct Seen {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Seen {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A local HTTP/1.1 server that answers with canned responses in order and
/// records every request. Requests beyond the script get a 599 and are still
/// recorded, so tests can assert that nothing unexpected was sent.
pub struct MockServer {
    pub base: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl MockServer {
    pub fn start(responses: Vec<String>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        std::thread::spawn(move || {
            let mut responses = responses.into_iter();
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { return };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let Some(request) = read_request(&mut stream) else {
                    continue;
                };
                record.lock().unwrap().push(request);
                let response = responses.next().unwrap_or_else(|| {
                    "HTTP/1.1 599 Unexpected\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        .into()
                });
                let _ = stream.write_all(response.as_bytes());
            }
        });
        Self { base, seen }
    }

    pub fn usage_url(&self) -> String {
        format!("{}/api/oauth/usage", self.base)
    }

    pub fn messages_url(&self) -> String {
        format!("{}/v1/messages", self.base)
    }

    pub fn client(&self) -> Client {
        Client::with_urls(&self.usage_url(), &self.messages_url(), false)
    }

    pub fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.seen()
            .into_iter()
            .map(|seen| format!("{} {}", seen.method, seen.path))
            .collect()
    }
}

fn read_request(stream: &mut std::net::TcpStream) -> Option<Seen> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = Vec::new();
    let mut content_length = 0;
    loop {
        line.clear();
        if reader.read_line(&mut line).ok()? == 0 || line == "\r\n" {
            break;
        }
        if let Some((name, value)) = line.trim_end().split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
            headers.push((name.to_string(), value.trim().to_string()));
        }
    }
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body).ok()?;
    Some(Seen {
        method,
        path,
        headers,
    })
}

pub fn response(status: &str, headers: &[(&str, &str)], body: &str) -> String {
    let mut text = format!("HTTP/1.1 {status}\r\n");
    for (name, value) in headers {
        text.push_str(&format!("{name}: {value}\r\n"));
    }
    text.push_str(&format!(
        "Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    ));
    text
}

pub const USAGE_BODY: &str = include_str!("../usage/fixtures/claude.json");

fn fetch(server: &MockServer, cooldown: &mut Option<Cooldown>) -> Result<UsageData, PollError> {
    server
        .client()
        .fetch_usage("fixture-token", cooldown, false)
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
            Err(PollError::HttpStatus(code))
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
            Err(PollError::HttpStatus(code))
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
        crate::usage::parse_iso8601(Some("2030-01-03T00:00:00Z"))
    );
}

#[test]
fn malformed_bodies_and_dead_servers_are_classified() {
    let server = MockServer::start(vec![response("200 OK", &[], "not json")]);
    assert_eq!(
        fetch(&server, &mut None),
        Err(PollError::UnexpectedResponse)
    );

    // Bind then drop a listener to get a port with nothing behind it.
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let client = Client::with_urls(
        &format!("http://{address}/api/oauth/usage"),
        &format!("http://{address}/v1/messages"),
        false,
    );
    let start = Instant::now();
    assert_eq!(
        client.fetch_usage("fixture-token", &mut None, false),
        Err(PollError::NetworkError)
    );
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
