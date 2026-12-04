//! One `poll` run: for each requested provider, lock, cooldown gate, fetch,
//! persist, render. Providers are polled one after another, each with its own
//! state file, lock and cooldown.

use std::path::PathBuf;

use crate::diag;
use crate::http::{self, now_ms};
use crate::output::{self, Outcome, Output, ProviderOut};
use crate::provider::{self, FetchContext, Provider, ProviderError};
use crate::retry_after::{self, Gate};
use crate::state::{self, State};

pub struct Env {
    pub state_dir: Option<PathBuf>,
    pub agent: ureq::Agent,
    pub providers: Vec<Box<dyn Provider>>,
}

impl Env {
    pub fn from_system() -> Self {
        Self {
            state_dir: state::state_dir(),
            agent: http::agent(true),
            providers: provider::registry(),
        }
    }

    fn find(&self, id: &str) -> Option<&dyn Provider> {
        self.providers
            .iter()
            .find(|provider| provider.id() == id)
            .map(|provider| provider.as_ref())
    }
}

/// Polls `requested` in order, or every registered provider when it is
/// empty. Repeated ids are polled once; unknown ids get an
/// `unknown_provider` entry.
pub fn poll(env: &Env, requested: &[String], force: bool) -> Output {
    let ids: Vec<&str> = if requested.is_empty() {
        env.providers.iter().map(|provider| provider.id()).collect()
    } else {
        let mut ids = Vec::new();
        for id in requested {
            if !ids.contains(&id.as_str()) {
                ids.push(id.as_str());
            }
        }
        ids
    };
    let providers = ids
        .into_iter()
        .map(|id| match env.find(id) {
            Some(provider) => poll_provider(env, provider, force),
            None => {
                diag::log(format!("{id}: unknown provider"));
                output::render_provider(Outcome {
                    id,
                    name: id,
                    snapshot: None,
                    fetched_at: None,
                    error: Some(ProviderError::unknown_provider(id)),
                    cooldown_until: None,
                    source: None,
                })
            }
        })
        .collect();
    Output {
        schema: output::SCHEMA,
        now: now_secs(),
        providers,
    }
}

fn poll_provider(env: &Env, provider: &dyn Provider, force: bool) -> ProviderOut {
    let id = provider.id();
    let started_ms = now_ms();

    // Hold the lock for the whole poll so concurrent runs never both hit the
    // server. Without a usable state directory, still poll, just statelessly.
    let lock = env
        .state_dir
        .as_deref()
        .and_then(|dir| match state::lock(dir, id) {
            Ok(lock) => Some(lock),
            Err(error) => {
                diag::log(format!("{id}: unable to lock the state directory: {error}"));
                None
            }
        });
    let mut state = match (&lock, &env.state_dir) {
        (Some(_), Some(dir)) => state::load(dir, id),
        _ => State::default(),
    };

    // Another run finished while we waited for the lock: reuse its outcome
    // instead of sending a second request right behind it. A run that ended
    // in the same millisecond we started may have finished before us (a
    // forked child can hold the lock briefly), so it does not count.
    if lock.as_ref().is_some_and(|lock| lock.waited)
        && state
            .last_attempt_ms
            .is_some_and(|attempt| attempt > started_ms)
    {
        diag::log(format!(
            "{id}: reusing the result of the poll that just finished"
        ));
        return render(provider, &state, state.last_error.clone());
    }

    let manual_probe = match retry_after::gate(&mut state.cooldown, now_ms(), force) {
        Gate::Blocked(cooldown) => {
            diag::log(format!(
                "{id}: usage request not sent: cooldown {}s left (status {})",
                cooldown.remaining_ms(now_ms()).div_euclid(1000),
                cooldown.status
            ));
            return render(
                provider,
                &state,
                Some(ProviderError::cooling_down(cooldown.status)),
            );
        }
        Gate::Send { manual_probe } => manual_probe,
    };
    if manual_probe {
        diag::log(format!(
            "{id}: manual refresh: probing once during the cooldown"
        ));
        // Record the probe before the network call so it counts even if
        // this process dies mid-request.
        persist(env, id, &lock, &state);
    }

    let ctx = FetchContext::new(&env.agent, state.cooldown, manual_probe)
        .with_previous(state.snapshot.as_ref());
    let result = provider.fetch(&ctx);
    state.cooldown = ctx.cooldown();
    state.last_attempt_ms = Some(now_ms());
    match result {
        Ok(data) => {
            state.snapshot = Some(data);
            state.fetched_at = Some(now_secs());
            state.last_error = None;
        }
        Err(error) => {
            diag::log(format!("{id}: poll failed: {error:?}"));
            state.last_error = Some(error);
        }
    }
    persist(env, id, &lock, &state);
    render(provider, &state, state.last_error.clone())
}

fn persist(env: &Env, id: &str, lock: &Option<state::StateLock>, state: &State) {
    if let (Some(_), Some(dir)) = (lock, &env.state_dir)
        && let Err(error) = state::save(dir, id, state)
    {
        diag::log(format!("{id}: unable to save state: {error}"));
    }
}

fn render(provider: &dyn Provider, state: &State, error: Option<ProviderError>) -> ProviderOut {
    let now_ms = now_ms();
    let snapshot = state.snapshot.as_ref();
    output::render_provider(Outcome {
        id: provider.id(),
        name: provider.name(),
        snapshot,
        fetched_at: state.fetched_at,
        error,
        cooldown_until: state
            .cooldown
            .filter(|cooldown| cooldown.remaining_ms(now_ms) > 0)
            .map(|cooldown| cooldown.until_secs()),
        source: provider
            .source()
            .or_else(|| snapshot.and_then(|data| data.source.clone())),
    })
}

fn now_secs() -> i64 {
    now_ms().div_euclid(1000)
}

#[cfg(test)]
mod tests;
