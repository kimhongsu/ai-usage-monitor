//! Parsing of `GET /backend-api/wham/usage`.
//!
//! Ported from the original `poller/codex.rs` (`codex_usage_from_response_at`,
//! `codex_credits`, `window_is_weekly`):
//!
//! - Windows are placed by length, not by slot: a window of a day or longer
//!   is the weekly one. Codex has sent the weekly allowance in
//!   `primary_window` with no `secondary_window`.
//! - Without a weekly window, an individual spend limit
//!   (`spend_control.individual_limit`) fills the weekly bar, labelled `30d`.
//! - The credit balance only falls as credits are spent, so a rise is a
//!   top-up. The baseline is kept between polls and the credits gauge only
//!   shows while an allowance is spent and credits are going down.

use serde::{Deserialize, Serialize};

use crate::provider::{CreditsSection, UsageData, UsageSection};

/// A window this long or longer is weekly (Codex sends 604800 for the
/// weekly window and 18000 for the five-hour one).
const WEEKLY_WINDOW_THRESHOLD_SECONDS: i64 = 86_400;

/// Codex bills credits at 25 to the dollar. Only the shown amount depends on
/// it; the gauge is a ratio of two credit figures.
const CREDITS_PER_DOLLAR: f64 = 25.0;

#[derive(Deserialize)]
pub struct UsageResponse {
    rate_limit: Option<RateLimitDetails>,
    spend_control: Option<SpendControl>,
    credits: Option<Credits>,
}

#[derive(Deserialize)]
struct RateLimitDetails {
    primary_window: Option<Window>,
    secondary_window: Option<Window>,
    /// True once any window is spent.
    #[serde(default)]
    limit_reached: bool,
}

#[derive(Deserialize)]
struct Window {
    used_percent: f64,
    reset_at: Option<i64>,
    limit_window_seconds: Option<i64>,
}

#[derive(Deserialize)]
struct SpendControl {
    individual_limit: Option<IndividualLimit>,
}

#[derive(Deserialize)]
struct IndividualLimit {
    used_percent: Option<f64>,
    reset_at: Option<i64>,
}

#[derive(Deserialize)]
struct Credits {
    #[serde(default)]
    has_credits: bool,
    #[serde(default)]
    unlimited: bool,
    #[serde(default)]
    overage_limit_reached: bool,
    /// A decimal string, in credits.
    balance: Option<String>,
}

/// Kept in `UsageData::provider_state` between polls.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CreditsState {
    pub account_id: Option<String>,
    pub balance: f64,
    pub baseline: f64,
}

impl CreditsState {
    pub fn from_value(value: Option<&serde_json::Value>) -> Option<Self> {
        serde_json::from_value(value?.get("credits")?.clone()).ok()
    }

    fn to_value(&self) -> serde_json::Value {
        serde_json::json!({ "credits": self })
    }
}

pub fn parse_body(body: &str) -> Option<UsageResponse> {
    serde_json::from_str(body).ok()
}

/// `None` when the response has neither rate-limit windows nor a spend limit.
pub fn into_usage_data(
    response: UsageResponse,
    previous: Option<CreditsState>,
    account_id: Option<&str>,
    source: Option<String>,
) -> Option<UsageData> {
    let monthly = response
        .spend_control
        .and_then(|spend| spend.individual_limit)
        .as_ref()
        .and_then(section_from_individual_limit);
    let details = response.rate_limit;
    if details.is_none() && monthly.is_none() {
        return None;
    }
    let mut data = UsageData {
        source,
        ..UsageData::default()
    };
    let limit_reached = details
        .as_ref()
        .is_some_and(|details| details.limit_reached);

    if let Some(details) = details {
        for (window, default_is_weekly) in [
            (details.primary_window, false),
            (details.secondary_window, true),
        ] {
            let Some(window) = window else { continue };
            let section = section_from_window(&window);
            if window_is_weekly(&window).unwrap_or(default_is_weekly) {
                data.weekly = section;
                data.weekly_label = window.limit_window_seconds.and_then(long_window_label);
            } else {
                data.session = section;
            }
        }
    }

    if let Some(monthly) = monthly
        && !data.weekly.available
    {
        data.weekly = monthly;
        data.weekly_label = Some("30d".into());
    }

    if let Some(credits) = response.credits {
        let (state, section) = credits_gauge(previous, &credits, limit_reached, account_id);
        data.credits = section;
        data.provider_state = Some(state.to_value());
    }
    Some(data)
}

/// The label of a long window that is not seven days, in whole days (the
/// free plan sends a 30-day window: 2592000 s -> `30d`).
fn long_window_label(seconds: i64) -> Option<String> {
    const DAY: i64 = 86_400;
    let days = (seconds + DAY / 2) / DAY;
    (days >= 1 && days != 7).then(|| format!("{days}d"))
}

/// No classification when the API omits the length: the caller keeps the
/// slot order (primary is session, secondary is weekly).
fn window_is_weekly(window: &Window) -> Option<bool> {
    window
        .limit_window_seconds
        .map(|seconds| seconds >= WEEKLY_WINDOW_THRESHOLD_SECONDS)
}

fn section_from_window(window: &Window) -> UsageSection {
    UsageSection {
        available: true,
        percentage: window.used_percent,
        resets_at: window.reset_at.filter(|&at| at > 0),
    }
}

fn section_from_individual_limit(limit: &IndividualLimit) -> Option<UsageSection> {
    let percentage = limit.used_percent?;
    percentage.is_finite().then(|| UsageSection {
        available: true,
        percentage: percentage.clamp(0.0, 100.0),
        resets_at: limit.reset_at.filter(|&at| at > 0),
    })
}

/// Tracks the balance across polls and turns it into a gauge. Tracking goes
/// on while the gauge is hidden, so a top-up then still moves the baseline.
fn credits_gauge(
    previous: Option<CreditsState>,
    credits: &Credits,
    limit_reached: bool,
    account_id: Option<&str>,
) -> (CreditsState, Option<CreditsSection>) {
    let balance = credits
        .balance
        .as_deref()
        .and_then(|balance| balance.trim().parse::<f64>().ok())
        .filter(|balance| balance.is_finite() && *balance >= 0.0)
        .unwrap_or_default();
    let previous = previous.filter(|state| state.account_id.as_deref() == account_id);
    let baseline = match previous {
        // A rise can only be a top-up. The first balance seen seeds the
        // baseline and reads as untouched.
        Some(previous) if balance <= previous.balance => previous.baseline.max(balance),
        _ => balance,
    };
    let state = CreditsState {
        account_id: account_id.map(str::to_owned),
        balance,
        baseline,
    };

    // Show the gauge only while an allowance is spent and credits are
    // actually going down against the current top-up.
    let applicable = credits.has_credits
        && !credits.unlimited
        && limit_reached
        && balance < baseline
        && baseline > 0.0;
    if !applicable {
        return (state, None);
    }
    let percentage = if credits.overage_limit_reached {
        100.0
    } else {
        ((baseline - balance) / baseline * 100.0).clamp(0.0, 100.0)
    };
    (
        state,
        Some(CreditsSection {
            percentage,
            remaining: balance / CREDITS_PER_DOLLAR,
            total: baseline / CREDITS_PER_DOLLAR,
        }),
    )
}

#[cfg(test)]
mod tests;
