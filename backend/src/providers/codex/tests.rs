//! Codex adaptor end to end through the common poll, against a local mock
//! server.

use super::*;
use crate::output;
use crate::poll::{Env, poll};
use crate::state;
use crate::testutil::{MockServer, TempDir, response};
use serde_json::Value;

const USAGE_BODY: &str = include_str!("usage/fixtures/codex.json");
const NOW: i64 = 1_790_000_000;
// {"exp":1800000000} and {"exp":1700000000}, unsigned.
const VALID_JWT: &str = "e30.eyJleHAiOjE4MDAwMDAwMDB9.";
const EXPIRED_JWT: &str = "e30.eyJleHAiOjE3MDAwMDAwMDB9.";

struct Fixture {
    root: TempDir,
    server: MockServer,
}

impl Fixture {
    fn new(responses: Vec<String>) -> Self {
        Self {
            root: TempDir::new("codex"),
            server: MockServer::start(responses),
        }
    }

    fn auth_path(&self) -> PathBuf {
        self.root.path().join("auth.json")
    }

    fn state_dir(&self) -> PathBuf {
        self.root.path().join("state")
    }

    fn write_auth(&self, token: &str, account_id: &str) {
        std::fs::write(
            self.auth_path(),
            format!(
                r#"{{"auth_mode":"chatgpt","OPENAI_API_KEY":null,
                    "tokens":{{"id_token":"fixture-id","access_token":"{token}",
                               "refresh_token":"fixture-refresh","account_id":"{account_id}"}}}}"#
            ),
        )
        .unwrap();
    }

    fn env(&self) -> Env {
        Env {
            state_dir: Some(self.state_dir()),
            agent: http::agent(false),
            providers: vec![Box::new(CodexProvider {
                auth_path: Some(self.auth_path()),
                usage_url: self.server.url("/backend-api/wham/usage"),
                now: || NOW,
            })],
        }
    }

    fn json(&self) -> Value {
        let line = output::to_json_line(&poll(&self.env(), &["codex".to_string()], false));
        let json: Value = serde_json::from_str(&line).unwrap();
        json["providers"][0].clone()
    }
}

fn ok_usage() -> String {
    response("200 OK", &[], USAGE_BODY)
}

#[test]
fn registry_lists_codex() {
    let providers = crate::provider::registry();
    let ids: Vec<_> = providers.iter().map(|provider| provider.id()).collect();
    assert_eq!(ids, ["claude", "codex"]);
    assert_eq!(providers[1].name(), "Codex");
}

#[test]
fn success_reports_usage_and_sends_the_login_headers() {
    let fixture = Fixture::new(vec![ok_usage()]);
    fixture.write_auth(VALID_JWT, "fixture-account");
    let json = fixture.json();
    assert_eq!(json["id"], "codex");
    assert_eq!(json["name"], "Codex");
    assert_eq!(json["ok"], true);
    assert_eq!(json["session"]["percentage"], 42.0);
    assert_eq!(json["session"]["resets_at"], 1_764_807_000);
    assert_eq!(json["weekly"]["percentage"], 13.0);
    assert!(json["weekly"].get("label").is_none());
    assert_eq!(json["credits"]["available"], false);
    assert_eq!(json["models"], serde_json::json!([]));
    assert_eq!(json["source"], fixture.auth_path().display().to_string());
    // The adaptor's private state is saved, but never printed.
    assert!(json.get("provider_state").is_none());
    let saved = state::load(&fixture.state_dir(), "codex").snapshot.unwrap();
    assert!(saved.provider_state.is_some());

    let seen = fixture.server.seen();
    assert_eq!(fixture.server.paths(), ["GET /backend-api/wham/usage"]);
    assert_eq!(
        seen[0].header("authorization"),
        Some(format!("Bearer {VALID_JWT}").as_str())
    );
    assert_eq!(
        seen[0].header("chatgpt-account-id"),
        Some("fixture-account")
    );
    assert_eq!(seen[0].header("user-agent"), Some("codex-cli"));
}

#[test]
fn a_monthly_limit_is_printed_with_its_label() {
    let fixture = Fixture::new(vec![response(
        "200 OK",
        &[],
        r#"{"rate_limit":{"primary_window":{"used_percent":5,"limit_window_seconds":18000,"reset_at":5}},
            "spend_control":{"individual_limit":{"used_percent":20,"reset_at":9}}}"#,
    )]);
    fixture.write_auth(VALID_JWT, "fixture-account");
    let json = fixture.json();
    assert_eq!(json["weekly"]["percentage"], 20.0);
    assert_eq!(json["weekly"]["label"], "30d");
}

#[test]
fn rate_limits_cool_down() {
    let fixture = Fixture::new(vec![
        ok_usage(),
        response("429 Too Many Requests", &[("Retry-After", "600")], "{}"),
    ]);
    fixture.write_auth(VALID_JWT, "fixture-account");
    assert_eq!(fixture.json()["ok"], true);
    let limited = fixture.json();
    assert_eq!(limited["error"]["kind"], "rate_limited");
    assert_eq!(limited["stale"], true);
    assert!(limited["cooldown_until"].is_i64());
    // The cooldown holds: no third request.
    assert_eq!(fixture.json()["error"]["kind"], "rate_limited");
    assert_eq!(fixture.server.seen().len(), 2);
}

#[test]
fn auth_failure_is_not_retried_with_the_same_login() {
    let fixture = Fixture::new(vec![response("401 Unauthorized", &[], "{}")]);
    fixture.write_auth(VALID_JWT, "fixture-account");
    let json = fixture.json();
    assert_eq!(json["error"]["kind"], "auth");
    assert!(json["error"]["message"].as_str().unwrap().contains("codex"));
    assert_eq!(fixture.server.seen().len(), 1);
}

#[test]
fn expired_tokens_send_nothing() {
    let fixture = Fixture::new(vec![]);
    fixture.write_auth(EXPIRED_JWT, "fixture-account");
    let json = fixture.json();
    assert_eq!(json["error"]["kind"], "token_expired");
    assert!(fixture.server.seen().is_empty());
}

#[test]
fn missing_or_api_key_logins_send_nothing() {
    let fixture = Fixture::new(vec![]);
    assert_eq!(fixture.json()["error"]["kind"], "no_credentials");
    std::fs::write(
        fixture.auth_path(),
        r#"{"auth_mode":"apikey","OPENAI_API_KEY":"sk-fixture","tokens":null}"#,
    )
    .unwrap();
    assert_eq!(fixture.json()["error"]["kind"], "no_credentials");
    assert!(fixture.server.seen().is_empty());
}

#[test]
fn unexpected_bodies_are_reported() {
    let fixture = Fixture::new(vec![response("200 OK", &[], "<html></html>")]);
    fixture.write_auth(VALID_JWT, "fixture-account");
    assert_eq!(fixture.json()["error"]["kind"], "unexpected");
}
