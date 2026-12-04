//! Claude Code adaptor end to end through the common poll, against a local
//! mock server.

use super::*;
use crate::http;
use crate::output;
use crate::poll::{Env, poll};
use crate::state;
use crate::testutil::{MockServer, TempDir, response};
use api::tests::{USAGE_BODY, api_for};
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;

struct Fixture {
    root: TempDir,
    server: MockServer,
}

impl Fixture {
    fn new(responses: Vec<String>) -> Self {
        let root = TempDir::new("claude");
        std::fs::create_dir_all(root.path().join("claude")).unwrap();
        Self {
            root,
            server: MockServer::start(responses),
        }
    }

    fn credentials_path(&self) -> PathBuf {
        self.root.path().join("claude/.credentials.json")
    }

    fn state_dir(&self) -> PathBuf {
        self.root.path().join("state")
    }

    fn write_credentials(&self, token: &str, expires_at: i64) {
        std::fs::write(
            self.credentials_path(),
            format!(
                r#"{{"claudeAiOauth":{{"accessToken":"{token}","expiresAt":{expires_at}}},
                    "mcpOAuth":{{"x":{{"accessToken":"fixture-mcp"}}}}}}"#
            ),
        )
        .unwrap();
    }

    fn env_with_refresh(&self, refresh: impl Fn(&Path) -> bool + 'static) -> Env {
        Env {
            state_dir: Some(self.state_dir()),
            agent: http::agent(false),
            providers: vec![Box::new(ClaudeProvider {
                credentials_path: Some(self.credentials_path()),
                api: api_for(&self.server),
                refresh_token: Box::new(refresh),
            })],
        }
    }

    fn json_with(&self, env: &Env) -> Value {
        let line = output::to_json_line(&poll(env, &["claude".to_string()], false));
        let json: Value = serde_json::from_str(&line).unwrap();
        json["providers"][0].clone()
    }

    fn json(&self) -> Value {
        self.json_with(&self.env_with_refresh(|_| panic!("no refresh expected")))
    }
}

fn ok_usage() -> String {
    response("200 OK", &[], USAGE_BODY)
}

#[test]
fn registry_lists_claude_code() {
    let providers = crate::provider::registry();
    let claude = providers
        .iter()
        .find(|provider| provider.id() == "claude")
        .expect("claude is registered");
    assert_eq!(claude.name(), "Claude Code");
}

#[test]
fn success_reports_fresh_usage_and_saves_a_snapshot() {
    let fixture = Fixture::new(vec![ok_usage()]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let json = fixture.json();
    assert_eq!(json["id"], "claude");
    assert_eq!(json["name"], "Claude Code");
    assert_eq!(json["ok"], true);
    assert_eq!(json["stale"], false);
    assert_eq!(json["error"], Value::Null);
    assert_eq!(json["session"]["percentage"], 42.0);
    assert_eq!(json["weekly"]["percentage"], 63.0);
    assert_eq!(
        json["models"],
        serde_json::json!([{"id": "fable", "label": "Fable", "available": true, "percentage": 18.0,
                            "resets_at": 1_800_273_600, "kind": "weekly_scoped", "active": true}])
    );
    assert_eq!(
        json["source"],
        fixture.credentials_path().display().to_string()
    );
    let seen = fixture.server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].header("authorization"),
        Some("Bearer fixture-token")
    );
    assert!(
        state::load(&fixture.state_dir(), "claude")
            .snapshot
            .is_some()
    );
}

#[test]
fn rate_limits_cool_down_without_the_messages_fallback() {
    let fixture = Fixture::new(vec![
        ok_usage(),
        response("429 Too Many Requests", &[("Retry-After", "600")], "{}"),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    assert_eq!(fixture.json()["ok"], true);
    let limited = fixture.json();
    assert_eq!(limited["error"]["kind"], "rate_limited");
    assert_eq!(limited["stale"], true);
    assert!(limited["cooldown_until"].is_i64());
    assert_eq!(fixture.json()["cooldown_until"], limited["cooldown_until"]);
    assert_eq!(
        fixture.server.paths(),
        ["GET /api/oauth/usage", "GET /api/oauth/usage"]
    );
}

#[test]
fn server_errors_without_retry_after_do_not_cool_down_or_fall_back() {
    let fixture = Fixture::new(vec![
        response("503 Service Unavailable", &[], "{}"),
        ok_usage(),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let failed = fixture.json();
    assert_eq!(failed["error"]["kind"], "http");
    assert_eq!(failed["error"]["status"], 503);
    assert_eq!(failed["cooldown_until"], Value::Null);
    assert_eq!(fixture.json()["ok"], true);
    assert_eq!(
        fixture.server.paths(),
        ["GET /api/oauth/usage", "GET /api/oauth/usage"]
    );
}

#[test]
fn auth_failure_keeps_the_snapshot_stale() {
    let fixture = Fixture::new(vec![ok_usage(), response("401 Unauthorized", &[], "{}")]);
    fixture.write_credentials("fixture-token", i64::MAX);
    fixture.json();
    let json = fixture.json();
    assert_eq!(json["error"]["kind"], "auth");
    assert_eq!(json["stale"], true);
    assert_eq!(json["weekly"]["percentage"], 63.0);
}

#[test]
fn missing_credentials_send_nothing() {
    let fixture = Fixture::new(vec![]);
    let json = fixture.json();
    assert_eq!(json["error"]["kind"], "no_credentials");
    assert_eq!(json["session"]["available"], false);
    assert_eq!(
        json["source"],
        fixture.credentials_path().display().to_string()
    );
    fixture.write_credentials("", i64::MAX);
    assert_eq!(fixture.json()["error"]["kind"], "no_credentials");
    assert!(fixture.server.seen().is_empty());
}

#[test]
fn expired_tokens_are_renewed_by_the_cli_then_reread() {
    let fixture = Fixture::new(vec![ok_usage()]);
    fixture.write_credentials("fixture-expired", 0);
    let calls = Rc::new(Cell::new(0));
    let counter = Rc::clone(&calls);
    let credentials = fixture.credentials_path();
    let expected_dir = credentials.parent().unwrap().to_path_buf();
    let env = fixture.env_with_refresh(move |dir| {
        assert_eq!(dir, expected_dir);
        counter.set(counter.get() + 1);
        std::fs::write(
            &credentials,
            r#"{"claudeAiOauth":{"accessToken":"fixture-renewed","expiresAt":9999999999999}}"#,
        )
        .unwrap();
        true
    });
    assert_eq!(fixture.json_with(&env)["ok"], true);
    assert_eq!(calls.get(), 1);
    assert_eq!(
        fixture.server.seen()[0].header("authorization"),
        Some("Bearer fixture-renewed")
    );
}

#[test]
fn failed_renewal_reports_token_expired_without_a_request() {
    let fixture = Fixture::new(vec![]);
    fixture.write_credentials("fixture-expired", 0);
    let env = fixture.env_with_refresh(|_| false);
    assert_eq!(fixture.json_with(&env)["error"]["kind"], "token_expired");
    assert!(fixture.server.seen().is_empty());
}
