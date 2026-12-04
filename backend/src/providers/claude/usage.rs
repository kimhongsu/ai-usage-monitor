//! Usage data and parsing of `/api/oauth/usage` bodies and Messages API
//! rate-limit headers. Ported from the original `poller/claude.rs`,
//! `poller/claude/limits.rs` and `poller.rs`; timestamps are Unix seconds.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use ureq::http::HeaderMap;

use super::error::ClaudeError;
use crate::diag;
use crate::provider::{CreditsSection, ModelUsage, UsageData, UsageSection};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageLimit {
    pub key: String,
    pub kind: String,
    pub label: String,
    pub model: Option<String>,
    pub model_id: Option<String>,
    pub scope: Option<Value>,
    pub is_active: bool,
    pub usage: UsageSection,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ClaudeUsage {
    pub session: UsageSection,
    pub weekly: UsageSection,
    #[serde(default)]
    pub credits: Option<CreditsSection>,
    #[serde(default)]
    pub limits: Vec<UsageLimit>,
}

impl ClaudeUsage {
    fn any_available(&self) -> bool {
        self.session.available
            || self.weekly.available
            || self.limits.iter().any(|limit| limit.usage.available)
    }

    pub fn missing_reset_times(&self) -> bool {
        (self.session.available && self.session.resets_at.is_none())
            || (self.weekly.available && self.weekly.resets_at.is_none())
    }

    /// The usage endpoint is authoritative about which windows exist; header
    /// probes only supply timers for windows it actually reported.
    pub fn fill_missing_reset_times(&mut self, fallback: &ClaudeUsage) {
        for (section, fallback) in [
            (&mut self.session, &fallback.session),
            (&mut self.weekly, &fallback.weekly),
        ] {
            if section.available && section.resets_at.is_none() {
                section.resets_at = fallback.resets_at;
            }
        }
    }

    /// The provider-neutral reading. Model-scoped limits become `models`.
    pub fn into_usage_data(self, source: Option<String>) -> UsageData {
        UsageData {
            models: models(&self.limits),
            session: self.session,
            weekly: self.weekly,
            credits: self.credits,
            source,
            ..UsageData::default()
        }
    }
}

/// Model-scoped quotas (e.g. Fable). Ids are slugs of the model name. When
/// one model has several quotas, the weekly one keeps the bare id and the
/// others use their unique limit key.
fn models(limits: &[UsageLimit]) -> Vec<ModelUsage> {
    let scoped: Vec<_> = limits
        .iter()
        .filter_map(|limit| limit.model.as_ref().map(|model| (limit, model)))
        .collect();
    let weekly = |kind: &str| kind == "weekly_scoped" || kind.starts_with("seven_day");
    let mut order: Vec<usize> = (0..scoped.len()).collect();
    order.sort_by_key(|&index| (!weekly(&scoped[index].0.kind), index));
    let mut ids = vec![String::new(); scoped.len()];
    for index in order {
        let (limit, model) = scoped[index];
        let slug = limit_slug(model);
        ids[index] = if ids.contains(&slug) {
            limit.key.clone()
        } else {
            slug
        };
    }
    scoped
        .into_iter()
        .zip(ids)
        .map(|((limit, _), id)| ModelUsage {
            id,
            label: limit.label.clone(),
            usage: limit.usage.clone(),
            kind: limit.kind.clone(),
            active: limit.is_active,
        })
        .collect()
}

#[derive(Deserialize)]
struct UsageResponse {
    five_hour: Option<UsageBucket>,
    seven_day: Option<UsageBucket>,
    spend: Option<SpendResponse>,
    limits: Option<Vec<Value>>,
    #[serde(flatten)]
    extra: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
struct UsageBucket {
    utilization: f64,
    resets_at: Option<String>,
}

/// Amounts are minor units with their own exponent.
#[derive(Deserialize)]
struct SpendResponse {
    #[serde(default)]
    enabled: bool,
    used: Option<SpendAmount>,
    limit: Option<SpendAmount>,
}

#[derive(Deserialize)]
struct SpendAmount {
    amount_minor: f64,
    #[serde(default)]
    exponent: u32,
}

impl SpendAmount {
    fn major(&self) -> f64 {
        self.amount_minor / 10f64.powi(self.exponent as i32)
    }
}

/// Parses a usage endpoint body. A body without any usable window is an
/// unexpected response, distinct from auth and network failures.
pub fn parse_usage_body(body: &str) -> Result<ClaudeUsage, ClaudeError> {
    let response: UsageResponse = serde_json::from_str(body).map_err(|error| {
        diag::log(format!("unexpected Claude usage response: {error}"));
        ClaudeError::UnexpectedResponse
    })?;
    let data = usage_from_response(response);
    if !data.any_available() {
        diag::log("unexpected Claude usage response: no usable usage limits");
        return Err(ClaudeError::UnexpectedResponse);
    }
    Ok(data)
}

fn usage_from_response(response: UsageResponse) -> ClaudeUsage {
    let mut data = ClaudeUsage {
        limits: parse_limits(
            response.limits.as_deref().unwrap_or_default(),
            &response.extra,
        ),
        ..Default::default()
    };

    if let Some(bucket) = &response.five_hour {
        data.session = UsageSection {
            available: true,
            percentage: bucket.utilization,
            resets_at: parse_iso8601(bucket.resets_at.as_deref()),
        };
    }
    if let Some(bucket) = &response.seven_day {
        data.weekly = UsageSection {
            available: true,
            percentage: bucket.utilization,
            resets_at: parse_iso8601(bucket.resets_at.as_deref()),
        };
    }

    // New-format responses may omit the legacy fields. Scoped quotas never
    // replace the all-model session or weekly values.
    for limit in &data.limits {
        if limit.scope.is_none() {
            match limit.kind.as_str() {
                "session" if !data.session.available => data.session = limit.usage.clone(),
                "weekly_all" if !data.weekly.available => data.weekly = limit.usage.clone(),
                _ => {}
            }
        }
    }

    data.credits = response
        .spend
        .as_ref()
        .and_then(|spend| claude_credits(spend, &data));
    data
}

fn claude_credits(spend: &SpendResponse, data: &ClaudeUsage) -> Option<CreditsSection> {
    let used = spend.used.as_ref()?.major();
    let total = spend.limit.as_ref()?.major();
    if !spend.enabled || !total.is_finite() || total <= 0.0 {
        return None;
    }
    // Hold the ordinary windows until one is spent and credits cover the overflow.
    let limit_reached = data.session.percentage >= 100.0 || data.weekly.percentage >= 100.0;
    if !limit_reached || used <= 0.0 {
        return None;
    }
    Some(CreditsSection {
        percentage: ((used / total) * 100.0).clamp(0.0, 100.0),
        remaining: (total - used).max(0.0),
        total,
    })
}

// ---------------------------------------------------------------- limits ---

#[derive(Deserialize)]
struct Limit {
    kind: String,
    #[serde(alias = "utilization")]
    percent: f64,
    resets_at: Option<String>,
    scope: Option<Value>,
    #[serde(default)]
    is_active: bool,
}

fn parse_limits(entries: &[Value], legacy: &BTreeMap<String, Value>) -> Vec<UsageLimit> {
    let mut limits = Vec::new();
    for entry in entries {
        match serde_json::from_value::<Limit>(entry.clone()) {
            Ok(limit)
                if !limit.kind.trim().is_empty()
                    && limit.percent.is_finite()
                    && limit.percent >= 0.0 =>
            {
                let model = limit.scope.as_ref().and_then(|scope| scope.get("model"));
                let text = |field: &str| {
                    model
                        .and_then(|model| model.get(field))
                        .and_then(Value::as_str)
                        .filter(|value| !value.trim().is_empty())
                        .map(str::to_string)
                };
                let model_id = text("id");
                let model_name = text("display_name");
                let label = model_name
                    .clone()
                    .or_else(|| model_id.clone())
                    .unwrap_or_else(|| limit.kind.replace('_', " "));
                let mut key = limit_slug(&limit.kind);
                if let Some(model) = model_name.as_ref().or(model_id.as_ref()) {
                    key.push('_');
                    key.push_str(&limit_slug(model));
                } else if let Some(scope) = &limit.scope {
                    key.push('_');
                    key.push_str(&stable_suffix(&scope.to_string()));
                }
                limits.push(UsageLimit {
                    key,
                    kind: limit.kind,
                    label,
                    model: model_name.or_else(|| model_id.clone()),
                    model_id,
                    scope: limit.scope,
                    is_active: limit.is_active,
                    usage: UsageSection {
                        available: true,
                        percentage: limit.percent,
                        resets_at: parse_iso8601(limit.resets_at.as_deref()),
                    },
                });
            }
            _ => diag::log("ignored malformed entry in Claude usage limits array"),
        }
    }

    // Keep older optional buckets (including future ones). Only objects with a
    // numeric utilization are quota buckets.
    for (key, value) in legacy {
        let Some(percentage) = value
            .get("utilization")
            .and_then(Value::as_f64)
            .filter(|value| value.is_finite() && *value >= 0.0)
        else {
            continue;
        };
        let model = match key.as_str() {
            "seven_day_opus" => Some("Opus".to_string()),
            "seven_day_sonnet" => Some("Sonnet".to_string()),
            _ => None,
        };
        // The array is authoritative when both representations are present.
        if model.as_ref().is_some_and(|model| {
            limits.iter().any(|limit| {
                limit.kind == "weekly_scoped"
                    && limit
                        .model
                        .as_ref()
                        .is_some_and(|name| name.eq_ignore_ascii_case(model))
            })
        }) {
            continue;
        }
        limits.push(UsageLimit {
            key: limit_slug(key),
            kind: key.clone(),
            label: model.clone().unwrap_or_else(|| key.replace('_', " ")),
            model,
            model_id: None,
            scope: None,
            is_active: value
                .get("is_active")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            usage: UsageSection {
                available: true,
                percentage,
                resets_at: parse_iso8601(value.get("resets_at").and_then(Value::as_str)),
            },
        });
    }

    // Names must not depend on array order or silently overwrite another quota.
    let mut identities: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for limit in &limits {
        identities
            .entry(limit.key.clone())
            .or_default()
            .insert(identity(limit));
    }
    for limit in &mut limits {
        if identities[&limit.key].len() > 1 {
            limit.key = format!("{}_{}", limit.key, stable_suffix(&identity(limit)));
        }
    }
    limits.sort_by(|a, b| {
        a.key
            .cmp(&b.key)
            .then(b.is_active.cmp(&a.is_active))
            .then(b.usage.percentage.total_cmp(&a.usage.percentage))
    });
    limits.dedup_by(|a, b| a.key == b.key);
    limits
}

fn identity(limit: &UsageLimit) -> String {
    format!(
        "{}|{}|{}|{}",
        limit.kind,
        limit.model.as_deref().unwrap_or(""),
        limit.model_id.as_deref().unwrap_or(""),
        limit
            .scope
            .as_ref()
            .map(Value::to_string)
            .unwrap_or_default()
    )
}

fn stable_suffix(value: &str) -> String {
    // FNV-1a: stable across runs; an identifier, not a security hash.
    let hash = value.bytes().fold(0xcbf29ce484222325u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3)
    });
    format!("{hash:016x}")
}

pub fn limit_slug(value: &str) -> String {
    let mut result = String::new();
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            result.push(ch.to_ascii_lowercase());
        } else if !result.is_empty() && !result.ends_with('_') {
            result.push('_');
        }
    }
    let result = result.trim_end_matches('_');
    if result.is_empty() {
        "unnamed".to_string()
    } else {
        result.to_string()
    }
}

// ------------------------------------------------------- Messages headers ---

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers.get(name).and_then(|value| value.to_str().ok())
}

fn header_f64(headers: &HeaderMap, name: &str) -> f64 {
    header_str(headers, name)
        .and_then(|value| value.trim().parse::<f64>().ok())
        .unwrap_or(0.0)
}

fn header_i64(headers: &HeaderMap, name: &str) -> Option<i64> {
    header_str(headers, name).and_then(|value| value.trim().parse::<i64>().ok())
}

fn non_negative(secs: Option<i64>) -> Option<i64> {
    secs.filter(|secs| *secs >= 0)
}

pub fn has_rate_limit_headers(headers: &HeaderMap) -> bool {
    [
        "anthropic-ratelimit-unified-5h-utilization",
        "anthropic-ratelimit-unified-7d-utilization",
        "anthropic-ratelimit-unified-status",
    ]
    .iter()
    .any(|name| headers.contains_key(*name))
}

pub fn parse_rate_limit_headers(headers: &HeaderMap) -> ClaudeUsage {
    let mut data = ClaudeUsage::default();
    data.session.percentage =
        header_f64(headers, "anthropic-ratelimit-unified-5h-utilization") * 100.0;
    data.session.resets_at =
        non_negative(header_i64(headers, "anthropic-ratelimit-unified-5h-reset"));
    data.weekly.percentage =
        header_f64(headers, "anthropic-ratelimit-unified-7d-utilization") * 100.0;
    data.weekly.resets_at =
        non_negative(header_i64(headers, "anthropic-ratelimit-unified-7d-reset"));
    data.session.available = data.session.resets_at.is_some()
        || headers.contains_key("anthropic-ratelimit-unified-5h-utilization");
    data.weekly.available = data.weekly.resets_at.is_some()
        || headers.contains_key("anthropic-ratelimit-unified-7d-utilization");

    let overall_reset = header_i64(headers, "anthropic-ratelimit-unified-reset");
    let claim = header_str(headers, "anthropic-ratelimit-unified-representative-claim");
    data.session.available |= claim == Some("five_hour");
    data.weekly.available |= claim == Some("seven_day");

    if data.session.percentage == 0.0 && data.weekly.percentage == 0.0 {
        if header_str(headers, "anthropic-ratelimit-unified-status") == Some("rejected") {
            match claim {
                Some("five_hour") => data.session.percentage = 100.0,
                Some("seven_day") => data.weekly.percentage = 100.0,
                _ => {}
            }
        }
        // Keep the legacy reset binding; a shared reset alone does not
        // establish that the five-hour window exists.
        if data.session.resets_at.is_none() {
            data.session.resets_at = non_negative(overall_reset);
        }
    }
    data
}

// ------------------------------------------------------------- ISO 8601 ---

/// Minimal RFC 3339 parser (no chrono/time dependency), as in the original.
pub fn parse_iso8601(s: Option<&str>) -> Option<i64> {
    parse_datetime_to_unix(s?).and_then(|secs| i64::try_from(secs).ok())
}

fn parse_datetime_to_unix(s: &str) -> Option<u64> {
    let (datetime, offset_seconds) = split_timezone(s)?;
    let datetime = match datetime.split_once('.') {
        Some((base, fraction))
            if !fraction.is_empty() && fraction.bytes().all(|b| b.is_ascii_digit()) =>
        {
            base
        }
        Some(_) => return None,
        None => datetime,
    };
    let bytes = datetime.as_bytes();
    if bytes.len() != 19
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    let year = parse_digits(&bytes[0..4])?;
    let month = parse_digits(&bytes[5..7])?;
    let day = parse_digits(&bytes[8..10])?;
    let hour = parse_digits(&bytes[11..13])?;
    let minute = parse_digits(&bytes[14..16])?;
    let second = parse_digits(&bytes[17..19])?;
    if !(1970..=9999).contains(&year)
        || !(1..=12).contains(&month)
        || day == 0
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let mut days: u64 = (1970..year)
        .map(|y| if is_leap(y) { 366 } else { 365 })
        .sum();
    for m in 1..month {
        days += days_in_month(year, m);
    }
    days += day - 1;
    let local_seconds = days
        .checked_mul(86_400)?
        .checked_add(hour * 3_600 + minute * 60 + second)?;
    u64::try_from(
        i64::try_from(local_seconds)
            .ok()?
            .checked_sub(offset_seconds)?,
    )
    .ok()
}

fn split_timezone(s: &str) -> Option<(&str, i64)> {
    if let Some(datetime) = s.strip_suffix('Z') {
        return Some((datetime, 0));
    }
    if s.len() >= 25 && s.is_char_boundary(s.len() - 6) {
        let offset_start = s.len() - 6;
        let offset = &s.as_bytes()[offset_start..];
        if matches!(offset[0], b'+' | b'-') && offset[3] == b':' {
            let hours = parse_digits(&offset[1..3])?;
            let minutes = parse_digits(&offset[4..6])?;
            if hours > 23 || minutes > 59 {
                return None;
            }
            let seconds = i64::try_from(hours * 3_600 + minutes * 60).ok()?;
            return Some((
                &s[..offset_start],
                if offset[0] == b'+' { seconds } else { -seconds },
            ));
        }
    }
    Some((s, 0))
}

fn parse_digits(bytes: &[u8]) -> Option<u64> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    bytes.iter().try_fold(0_u64, |value, byte| {
        value.checked_mul(10)?.checked_add(u64::from(byte - b'0'))
    })
}

fn days_in_month(year: u64, month: u64) -> u64 {
    match month {
        2 if is_leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => 0,
    }
}

fn is_leap(y: u64) -> bool {
    (y.is_multiple_of(4) && !y.is_multiple_of(100)) || y.is_multiple_of(400)
}

#[cfg(test)]
mod tests;
