//! One `poll` run: lock, cooldown gate, credentials, fetch, persist, render.

use std::path::{Path, PathBuf};

use crate::credentials;
use crate::diag;
use crate::error::PollError;
use crate::fetch::{Client, now_ms};
use crate::output::{self, Outcome, Output};
use crate::retry_after::{self, Gate};
use crate::state::{self, State};

pub struct Env {
    pub state_dir: Option<PathBuf>,
    pub credentials_path: Option<PathBuf>,
    pub client: Client,
    /// Asks the Claude CLI to renew the token for this config directory.
    pub refresh_token: Box<dyn Fn(&Path) -> bool>,
}

impl Env {
    pub fn from_system() -> Self {
        Self {
            state_dir: state::state_dir(),
            credentials_path: credentials::credentials_path(),
            client: Client::new(),
            refresh_token: Box::new(crate::cli::refresh_token),
        }
    }
}

pub fn poll(env: &Env, force: bool) -> Output {
    let started_ms = now_ms();
    let source = env
        .credentials_path
        .as_ref()
        .map(|path| path.display().to_string());

    // Hold the lock for the whole poll so concurrent runs never both hit the
    // server. Without a usable state directory, still poll, just statelessly.
    let lock = env
        .state_dir
        .as_deref()
        .and_then(|dir| match state::lock(dir) {
            Ok(lock) => Some(lock),
            Err(error) => {
                diag::log(format!("unable to lock the state directory: {error}"));
                None
            }
        });
    let mut state = match (&lock, &env.state_dir) {
        (Some(_), Some(dir)) => state::load(dir),
        _ => State::default(),
    };

    // Another run finished while we waited for the lock: reuse its outcome
    // instead of sending a second request right behind it.
    if lock.as_ref().is_some_and(|lock| lock.waited)
        && state
            .last_attempt_ms
            .is_some_and(|attempt| attempt >= started_ms)
    {
        diag::log("reusing the result of the poll that just finished");
        return render(&state, state.last_error, source);
    }

    let manual_probe = match retry_after::gate(&mut state.cooldown, now_ms(), force) {
        Gate::Blocked(cooldown) => {
            diag::log(format!(
                "usage request not sent: cooldown {}s left (status {})",
                cooldown.remaining_ms(now_ms()).div_euclid(1000),
                cooldown.status
            ));
            return render(
                &state,
                Some(PollError::CoolingDown(cooldown.status)),
                source,
            );
        }
        Gate::Send { manual_probe } => manual_probe,
    };
    if manual_probe {
        diag::log("manual refresh: probing once during the cooldown");
        // Record the probe before the network call so it counts even if
        // this process dies mid-request.
        persist(env, &lock, &state);
    }

    let result = fetch(env, &mut state, manual_probe);
    state.last_attempt_ms = Some(now_ms());
    match result {
        Ok(data) => {
            state.snapshot = Some(data);
            state.fetched_at = Some(now_secs());
            state.last_error = None;
        }
        Err(error) => {
            diag::log(format!("poll failed: {error:?}"));
            state.last_error = Some(error);
        }
    }
    persist(env, &lock, &state);
    render(&state, state.last_error, source)
}

fn fetch(
    env: &Env,
    state: &mut State,
    manual_probe: bool,
) -> Result<crate::usage::UsageData, PollError> {
    let path = env
        .credentials_path
        .as_deref()
        .ok_or(PollError::NoCredentials)?;
    let credentials = credentials::read(path).ok_or(PollError::NoCredentials)?;
    let credentials = credentials::refresh_with(
        credentials,
        || {
            if let Some(dir) = path.parent() {
                (env.refresh_token)(dir);
            }
        },
        || credentials::read(path),
    )?;
    env.client
        .fetch_usage(&credentials.access_token, &mut state.cooldown, manual_probe)
}

fn persist(env: &Env, lock: &Option<state::StateLock>, state: &State) {
    if let (Some(_), Some(dir)) = (lock, &env.state_dir)
        && let Err(error) = state::save(dir, state)
    {
        diag::log(format!("unable to save state: {error}"));
    }
}

fn render(state: &State, error: Option<PollError>, source: Option<String>) -> Output {
    let now_ms = now_ms();
    output::render(Outcome {
        snapshot: state.snapshot.as_ref(),
        fetched_at: state.fetched_at,
        error,
        cooldown_until: state
            .cooldown
            .filter(|cooldown| cooldown.remaining_ms(now_ms) > 0)
            .map(|cooldown| cooldown.until_secs()),
        source,
        now: now_ms.div_euclid(1000),
    })
}

fn now_secs() -> i64 {
    now_ms().div_euclid(1000)
}

#[cfg(test)]
mod tests;
