//! Provider-neutral poll tests with fake providers that talk to a local
//! mock server. Adaptor-specific flows live next to each adaptor.

use super::*;
use crate::provider::{UsageData, UsageSection};
use crate::testutil::{MockServer, TempDir, response};
use serde_json::Value;

/// Sends one GET to the mock server and reads a serialized [`UsageData`].
struct HttpFake {
    id: &'static str,
    url: String,
}

impl Provider for HttpFake {
    fn id(&self) -> &'static str {
        self.id
    }

    fn name(&self) -> &'static str {
        "Fake Tool"
    }

    fn source(&self) -> Option<String> {
        Some(format!("/fake/{}", self.id))
    }

    fn fetch(&self, ctx: &FetchContext) -> Result<UsageData, ProviderError> {
        let mut response = ctx
            .agent()
            .get(&self.url)
            .call()
            .map_err(|_| ProviderError::network())?;
        let status = response.status().as_u16();
        ctx.record_response(status, response.headers());
        if !(200..300).contains(&status) {
            return Err(ProviderError::http(status, "Sign in again"));
        }
        let body =
            http::read_body(&mut response, 1 << 20).map_err(|_| ProviderError::unexpected())?;
        serde_json::from_str(&body).map_err(|_| ProviderError::unexpected())
    }
}

fn usage(session: f64) -> String {
    serde_json::to_string(&UsageData {
        session: UsageSection {
            available: true,
            percentage: session,
            resets_at: Some(1_800_000_000),
        },
        ..Default::default()
    })
    .unwrap()
}

fn ok(session: f64) -> String {
    response("200 OK", &[], &usage(session))
}

fn too_many(retry_after: &str) -> String {
    response(
        "429 Too Many Requests",
        &[("Retry-After", retry_after)],
        "{}",
    )
}

struct Fixture {
    root: TempDir,
    /// One mock server per fake provider id.
    servers: Vec<(&'static str, MockServer)>,
}

impl Fixture {
    fn new(servers: Vec<(&'static str, Vec<String>)>) -> Self {
        Self {
            root: TempDir::new("poll"),
            servers: servers
                .into_iter()
                .map(|(id, responses)| (id, MockServer::start(responses)))
                .collect(),
        }
    }

    fn single(responses: Vec<String>) -> Self {
        Self::new(vec![("fake", responses)])
    }

    fn state_dir(&self) -> PathBuf {
        self.root.path().join("state")
    }

    fn server(&self, id: &str) -> &MockServer {
        &self
            .servers
            .iter()
            .find(|(server_id, _)| *server_id == id)
            .unwrap()
            .1
    }

    fn env(&self) -> Env {
        Env {
            state_dir: Some(self.state_dir()),
            agent: http::agent(false),
            providers: self
                .servers
                .iter()
                .map(|(id, server)| {
                    Box::new(HttpFake {
                        id,
                        url: server.url("/usage"),
                    }) as Box<dyn Provider>
                })
                .collect(),
        }
    }

    fn poll_ids(&self, ids: &[&str], force: bool) -> Value {
        let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
        let line = output::to_json_line(&poll(&self.env(), &ids, force));
        assert!(!line.contains('\n'));
        serde_json::from_str(&line).unwrap()
    }

    /// The single provider's entry.
    fn json(&self, force: bool) -> Value {
        let json = self.poll_ids(&[], force);
        assert_eq!(json["schema"], 2);
        assert_eq!(json["providers"].as_array().unwrap().len(), 1);
        json["providers"][0].clone()
    }

    fn edit_state(&self, id: &str, edit: impl FnOnce(&mut State)) {
        let mut state = state::load(&self.state_dir(), id);
        edit(&mut state);
        state::save(&self.state_dir(), id, &state).unwrap();
    }
}

#[test]
fn success_reports_fresh_usage_and_saves_a_per_provider_snapshot() {
    let fixture = Fixture::single(vec![ok(42.0)]);
    let json = fixture.json(false);
    assert_eq!(json["id"], "fake");
    assert_eq!(json["name"], "Fake Tool");
    assert_eq!(json["ok"], true);
    assert_eq!(json["stale"], false);
    assert_eq!(json["error"], Value::Null);
    assert_eq!(json["session"]["percentage"], 42.0);
    assert_eq!(json["source"], "/fake/fake");
    assert!(json["fetched_at"].is_i64());
    assert!(fixture.state_dir().join("providers/fake.json").is_file());
    assert!(state::load(&fixture.state_dir(), "fake").snapshot.is_some());
}

#[test]
fn rate_limit_starts_a_cooldown_that_blocks_automatic_and_early_manual_polls() {
    let fixture = Fixture::single(vec![ok(42.0), too_many("600")]);
    assert_eq!(fixture.json(false)["ok"], true);

    let limited = fixture.json(false);
    assert_eq!(limited["ok"], false);
    assert_eq!(limited["stale"], true);
    assert_eq!(limited["error"]["kind"], "rate_limited");
    assert_eq!(limited["error"]["status"], 429);
    assert_eq!(limited["session"]["percentage"], 42.0, "cached snapshot");
    let until = limited["cooldown_until"].as_i64().unwrap();
    let now = fixture.poll_ids(&[], false)["now"].as_i64().unwrap();
    assert!((598..=601).contains(&(until - now)), "{until} - {now}");

    for force in [false, true, false] {
        let blocked = fixture.json(force);
        assert_eq!(blocked["error"]["kind"], "rate_limited");
        assert_eq!(blocked["stale"], true);
        assert_eq!(blocked["cooldown_until"], until);
    }
    assert_eq!(
        fixture.server("fake").seen().len(),
        2,
        "nothing sent during the cooldown"
    );
}

#[test]
fn manual_refresh_probes_once_a_minute_into_the_cooldown() {
    let fixture = Fixture::single(vec![too_many("900"), too_many("900"), ok(42.0)]);
    let server = fixture.server("fake");
    let first = fixture.json(false);
    assert_eq!(first["error"]["kind"], "rate_limited");
    assert_eq!(first["stale"], false, "no snapshot yet");
    assert_eq!(first["session"]["available"], false);
    let until = first["cooldown_until"].as_i64().unwrap();

    // Pretend the cooldown started 61 seconds ago.
    fixture.edit_state("fake", |state| {
        state.cooldown.as_mut().unwrap().received_at_ms -= 61_000;
    });
    let until = until - 61;
    assert_eq!(
        fixture.json(false)["cooldown_until"],
        until,
        "automatic polls never probe"
    );
    assert_eq!(server.seen().len(), 1);

    let probe = fixture.json(true);
    assert_eq!(server.seen().len(), 2, "one manual probe");
    assert_eq!(probe["error"]["kind"], "rate_limited");
    assert_eq!(
        probe["cooldown_until"], until,
        "a failed probe keeps the deadline"
    );
    assert_eq!(fixture.json(true)["cooldown_until"], until);
    assert_eq!(server.seen().len(), 2, "no second probe within a minute");

    fixture.edit_state("fake", |state| {
        let cooldown = state.cooldown.as_mut().unwrap();
        cooldown.last_probe_ms = Some(cooldown.last_probe_ms.unwrap() - 61_000);
    });
    let recovered = fixture.json(true);
    assert_eq!(recovered["ok"], true);
    assert_eq!(recovered["cooldown_until"], Value::Null);
    assert!(state::load(&fixture.state_dir(), "fake").cooldown.is_none());
}

#[test]
fn expired_cooldowns_resume_automatic_polls() {
    let fixture = Fixture::single(vec![response("429 Too Many Requests", &[], "{}"), ok(1.0)]);
    let limited = fixture.json(false);
    let until = limited["cooldown_until"].as_i64().unwrap();
    let now = state::load(&fixture.state_dir(), "fake")
        .last_attempt_ms
        .unwrap()
        / 1000;
    assert!(
        (59..=61).contains(&(until - now)),
        "429 without Retry-After waits 60s"
    );
    fixture.edit_state("fake", |state| {
        state.cooldown.as_mut().unwrap().received_at_ms -= 60_000
    });
    assert_eq!(fixture.json(false)["ok"], true);
    assert_eq!(fixture.server("fake").seen().len(), 2);
}

#[test]
fn server_errors_without_retry_after_do_not_cool_down() {
    let fixture = Fixture::single(vec![
        response("503 Service Unavailable", &[], "{}"),
        ok(1.0),
    ]);
    let failed = fixture.json(false);
    assert_eq!(failed["error"]["kind"], "http");
    assert_eq!(failed["error"]["status"], 503);
    assert_eq!(failed["cooldown_until"], Value::Null);
    assert_eq!(fixture.json(false)["ok"], true);
    assert_eq!(fixture.server("fake").seen().len(), 2);
}

#[test]
fn a_poll_waiting_on_the_lock_reuses_the_result_that_just_landed() {
    let fixture = Fixture::single(vec![]);
    let held = state::lock(&fixture.state_dir(), "fake").unwrap();
    let state_dir = fixture.state_dir();
    let url = fixture.server("fake").url("/usage");
    let waiter = std::thread::spawn(move || {
        let env = Env {
            state_dir: Some(state_dir),
            agent: http::agent(false),
            providers: vec![Box::new(HttpFake { id: "fake", url })],
        };
        output::to_json_line(&poll(&env, &[], false))
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    // The "other process" finishes a successful poll while holding the lock.
    state::save(
        &fixture.state_dir(),
        "fake",
        &State {
            snapshot: Some(serde_json::from_str(&usage(42.0)).unwrap()),
            fetched_at: Some(now_ms() / 1000),
            last_attempt_ms: Some(now_ms()),
            ..Default::default()
        },
    )
    .unwrap();
    drop(held);
    let json: Value = serde_json::from_str(&waiter.join().unwrap()).unwrap();
    assert_eq!(json["providers"][0]["ok"], true);
    assert_eq!(json["providers"][0]["session"]["percentage"], 42.0);
    assert!(
        fixture.server("fake").seen().is_empty(),
        "no second request"
    );
}

#[test]
fn unusable_state_directory_still_polls() {
    let fixture = Fixture::single(vec![ok(1.0)]);
    // A file where the directory should be makes locking fail.
    std::fs::write(fixture.state_dir(), "not a directory").unwrap();
    assert_eq!(fixture.json(false)["ok"], true);
}

#[test]
fn providers_are_reported_in_request_order_or_registry_order() {
    let fixture = Fixture::new(vec![
        ("alpha", vec![ok(10.0), ok(11.0)]),
        ("beta", vec![ok(20.0), ok(21.0)]),
    ]);
    let ids = |json: &Value| -> Vec<String> {
        json["providers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|provider| provider["id"].as_str().unwrap().to_string())
            .collect()
    };
    let all = fixture.poll_ids(&[], false);
    assert_eq!(ids(&all), ["alpha", "beta"], "registry order by default");
    assert_eq!(all["providers"][1]["session"]["percentage"], 20.0);

    // Repeated ids are polled once.
    let requested = fixture.poll_ids(&["beta", "alpha", "beta"], false);
    assert_eq!(ids(&requested), ["beta", "alpha"]);
    assert_eq!(requested["providers"][0]["session"]["percentage"], 21.0);
    assert_eq!(requested["providers"][1]["session"]["percentage"], 11.0);
    assert_eq!(fixture.server("alpha").seen().len(), 2);
    assert_eq!(fixture.server("beta").seen().len(), 2);
}

#[test]
fn unknown_providers_get_an_error_entry_in_place() {
    let fixture = Fixture::single(vec![ok(42.0)]);
    let json = fixture.poll_ids(&["nope", "fake"], false);
    let unknown = &json["providers"][0];
    assert_eq!(unknown["id"], "nope");
    assert_eq!(unknown["name"], "nope");
    assert_eq!(unknown["ok"], false);
    assert_eq!(unknown["stale"], false);
    assert_eq!(unknown["error"]["kind"], "unknown_provider");
    assert_eq!(unknown["error"]["status"], Value::Null);
    assert_eq!(unknown["session"]["available"], false);
    assert_eq!(unknown["source"], Value::Null);
    assert_eq!(json["providers"][1]["id"], "fake");
    assert_eq!(json["providers"][1]["ok"], true);
    assert_eq!(fixture.server("fake").seen().len(), 1);
    assert!(
        !fixture.state_dir().join("providers/nope.json").exists(),
        "unknown ids never touch the state directory"
    );
}

#[test]
fn cooldowns_are_kept_per_provider() {
    let fixture = Fixture::new(vec![
        ("limited", vec![too_many("600")]),
        ("healthy", vec![ok(1.0), ok(2.0)]),
    ]);
    let first = fixture.poll_ids(&[], false);
    assert_eq!(first["providers"][0]["error"]["kind"], "rate_limited");
    assert!(first["providers"][0]["cooldown_until"].is_i64());
    assert_eq!(first["providers"][1]["ok"], true);
    assert_eq!(first["providers"][1]["cooldown_until"], Value::Null);

    // The limited provider stays blocked; the other one keeps polling.
    let second = fixture.poll_ids(&[], false);
    assert_eq!(second["providers"][0]["error"]["kind"], "rate_limited");
    assert_eq!(second["providers"][1]["ok"], true);
    assert_eq!(second["providers"][1]["session"]["percentage"], 2.0);
    assert_eq!(fixture.server("limited").seen().len(), 1);
    assert_eq!(fixture.server("healthy").seen().len(), 2);

    assert!(
        state::load(&fixture.state_dir(), "limited")
            .cooldown
            .is_some()
    );
    assert!(
        state::load(&fixture.state_dir(), "healthy")
            .cooldown
            .is_none()
    );
}

#[test]
fn a_held_lock_only_blocks_its_own_provider() {
    let fixture = Fixture::new(vec![("busy", vec![]), ("free", vec![ok(5.0)])]);
    let _held = state::lock(&fixture.state_dir(), "busy").unwrap();
    let json = fixture.poll_ids(&["free"], false);
    assert_eq!(json["providers"][0]["ok"], true);
}
