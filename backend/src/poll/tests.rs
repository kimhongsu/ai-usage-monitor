use super::*;
use crate::fetch::tests::{MockServer, USAGE_BODY, response};
use crate::testutil::TempDir;
use std::cell::Cell;
use std::rc::Rc;

struct Fixture {
    root: TempDir,
    server: MockServer,
}

impl Fixture {
    fn new(responses: Vec<String>) -> Self {
        let root = TempDir::new("poll");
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
            credentials_path: Some(self.credentials_path()),
            client: self.server.client(),
            refresh_token: Box::new(refresh),
        }
    }

    fn env(&self) -> Env {
        self.env_with_refresh(|_| panic!("no refresh expected"))
    }

    fn json(&self, force: bool) -> serde_json::Value {
        let line = output::to_json_line(&poll(&self.env(), force));
        serde_json::from_str(&line).unwrap()
    }

    fn edit_state(&self, edit: impl FnOnce(&mut State)) {
        let mut state = state::load(&self.state_dir());
        edit(&mut state);
        state::save(&self.state_dir(), &state).unwrap();
    }
}

fn ok_usage() -> String {
    response("200 OK", &[], USAGE_BODY)
}

#[test]
fn success_reports_fresh_usage_and_saves_a_snapshot() {
    let fixture = Fixture::new(vec![ok_usage()]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let json = fixture.json(false);
    assert_eq!(json["ok"], true);
    assert_eq!(json["stale"], false);
    assert_eq!(json["error"], serde_json::Value::Null);
    assert_eq!(json["session"]["percentage"], 42.0);
    assert_eq!(json["models"][0]["id"], "fable");
    assert_eq!(
        json["source"],
        fixture.credentials_path().display().to_string()
    );
    assert!(json["fetched_at"].as_i64().unwrap() <= json["now"].as_i64().unwrap());
    let seen = fixture.server.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        seen[0].header("authorization"),
        Some("Bearer fixture-token")
    );
    assert!(state::load(&fixture.state_dir()).snapshot.is_some());
}

#[test]
fn rate_limit_starts_a_cooldown_that_blocks_automatic_and_early_manual_polls() {
    let fixture = Fixture::new(vec![
        ok_usage(),
        response("429 Too Many Requests", &[("Retry-After", "600")], "{}"),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    assert_eq!(fixture.json(false)["ok"], true);

    let limited = fixture.json(false);
    assert_eq!(limited["ok"], false);
    assert_eq!(limited["stale"], true);
    assert_eq!(limited["error"]["kind"], "rate_limited");
    assert_eq!(limited["error"]["status"], 429);
    assert_eq!(limited["session"]["percentage"], 42.0, "cached snapshot");
    let until = limited["cooldown_until"].as_i64().unwrap();
    let now = limited["now"].as_i64().unwrap();
    assert!((599..=601).contains(&(until - now)), "{until} - {now}");

    for force in [false, true, false] {
        let blocked = fixture.json(force);
        assert_eq!(blocked["error"]["kind"], "rate_limited");
        assert_eq!(blocked["stale"], true);
        assert_eq!(blocked["cooldown_until"], until);
    }
    assert_eq!(
        fixture.server.seen().len(),
        2,
        "nothing sent during the cooldown"
    );
}

#[test]
fn manual_refresh_probes_once_a_minute_into_the_cooldown() {
    let fixture = Fixture::new(vec![
        response("429 Too Many Requests", &[("Retry-After", "900")], "{}"),
        response("429 Too Many Requests", &[("Retry-After", "900")], "{}"),
        ok_usage(),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let first = fixture.json(false);
    assert_eq!(first["error"]["kind"], "rate_limited");
    assert_eq!(first["stale"], false, "no snapshot yet");
    assert_eq!(first["session"]["available"], false);
    let until = first["cooldown_until"].as_i64().unwrap();

    // Pretend the cooldown started 61 seconds ago.
    fixture.edit_state(|state| {
        let cooldown = state.cooldown.as_mut().unwrap();
        cooldown.received_at_ms -= 61_000;
    });
    let until = until - 61;
    assert_eq!(
        fixture.json(false)["cooldown_until"],
        until,
        "automatic polls never probe"
    );
    assert_eq!(fixture.server.seen().len(), 1);

    let probe = fixture.json(true);
    assert_eq!(fixture.server.seen().len(), 2, "one manual probe");
    assert_eq!(probe["error"]["kind"], "rate_limited");
    assert_eq!(
        probe["cooldown_until"], until,
        "a failed probe keeps the deadline"
    );
    assert_eq!(fixture.json(true)["cooldown_until"], until);
    assert_eq!(
        fixture.server.seen().len(),
        2,
        "no second probe within a minute"
    );

    fixture.edit_state(|state| {
        let cooldown = state.cooldown.as_mut().unwrap();
        cooldown.last_probe_ms = Some(cooldown.last_probe_ms.unwrap() - 61_000);
    });
    let recovered = fixture.json(true);
    assert_eq!(recovered["ok"], true);
    assert_eq!(recovered["cooldown_until"], serde_json::Value::Null);
    assert!(state::load(&fixture.state_dir()).cooldown.is_none());
}

#[test]
fn expired_cooldowns_resume_automatic_polls() {
    let fixture = Fixture::new(vec![
        response("429 Too Many Requests", &[], "{}"),
        ok_usage(),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let limited = fixture.json(false);
    let now = limited["now"].as_i64().unwrap();
    let until = limited["cooldown_until"].as_i64().unwrap();
    assert!(
        (59..=61).contains(&(until - now)),
        "429 without Retry-After waits 60s"
    );
    fixture.edit_state(|state| state.cooldown.as_mut().unwrap().received_at_ms -= 60_000);
    assert_eq!(fixture.json(false)["ok"], true);
    assert_eq!(fixture.server.seen().len(), 2);
}

#[test]
fn server_errors_without_retry_after_do_not_cool_down_or_fall_back() {
    let fixture = Fixture::new(vec![
        response("503 Service Unavailable", &[], "{}"),
        ok_usage(),
    ]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let failed = fixture.json(false);
    assert_eq!(failed["error"]["kind"], "http");
    assert_eq!(failed["error"]["status"], 503);
    assert_eq!(failed["cooldown_until"], serde_json::Value::Null);
    assert_eq!(fixture.json(false)["ok"], true);
    assert_eq!(
        fixture.server.paths(),
        ["GET /api/oauth/usage", "GET /api/oauth/usage"]
    );
}

#[test]
fn auth_failure_keeps_the_snapshot_stale() {
    let fixture = Fixture::new(vec![ok_usage(), response("401 Unauthorized", &[], "{}")]);
    fixture.write_credentials("fixture-token", i64::MAX);
    fixture.json(false);
    let json = fixture.json(false);
    assert_eq!(json["error"]["kind"], "auth");
    assert_eq!(json["stale"], true);
    assert_eq!(json["weekly"]["percentage"], 63.0);
}

#[test]
fn missing_credentials_send_nothing() {
    let fixture = Fixture::new(vec![]);
    let json = fixture.json(false);
    assert_eq!(json["error"]["kind"], "no_credentials");
    assert_eq!(json["session"]["available"], false);
    fixture.write_credentials("", i64::MAX);
    assert_eq!(fixture.json(false)["error"]["kind"], "no_credentials");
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
    let json: serde_json::Value =
        serde_json::from_str(&output::to_json_line(&poll(&env, false))).unwrap();
    assert_eq!(json["ok"], true);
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
    let json: serde_json::Value =
        serde_json::from_str(&output::to_json_line(&poll(&env, false))).unwrap();
    assert_eq!(json["error"]["kind"], "token_expired");
    assert!(fixture.server.seen().is_empty());
}

#[test]
fn a_poll_waiting_on_the_lock_reuses_the_result_that_just_landed() {
    let fixture = Fixture::new(vec![]);
    fixture.write_credentials("fixture-token", i64::MAX);
    let held = state::lock(&fixture.state_dir()).unwrap();
    let state_dir = fixture.state_dir();
    let credentials_path = fixture.credentials_path();
    let client_urls = (fixture.server.usage_url(), fixture.server.messages_url());
    let waiter = std::thread::spawn(move || {
        let env = Env {
            state_dir: Some(state_dir),
            credentials_path: Some(credentials_path),
            client: Client::with_urls(&client_urls.0, &client_urls.1, false),
            refresh_token: Box::new(|_| false),
        };
        output::to_json_line(&poll(&env, false))
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    // The "other process" finishes a successful poll while holding the lock.
    let data = crate::usage::parse_usage_body(USAGE_BODY).unwrap();
    state::save(
        &fixture.state_dir(),
        &State {
            snapshot: Some(data),
            fetched_at: Some(now_ms() / 1000),
            last_attempt_ms: Some(now_ms()),
            ..Default::default()
        },
    )
    .unwrap();
    drop(held);
    let json: serde_json::Value = serde_json::from_str(&waiter.join().unwrap()).unwrap();
    assert_eq!(json["ok"], true);
    assert_eq!(json["session"]["percentage"], 42.0);
    assert!(fixture.server.seen().is_empty(), "no second request");
}

#[test]
fn unusable_state_directory_still_polls() {
    let fixture = Fixture::new(vec![ok_usage()]);
    fixture.write_credentials("fixture-token", i64::MAX);
    // A file where the directory should be makes locking fail.
    std::fs::write(fixture.state_dir(), "not a directory").unwrap();
    assert_eq!(fixture.json(false)["ok"], true);
}
