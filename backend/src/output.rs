//! The schema-1 JSON line printed on stdout (docs/DESIGN.md).

use serde::Serialize;

use crate::error::PollError;
use crate::usage::{UsageData, UsageSection, limit_slug};

pub const SCHEMA: u32 = 1;

#[derive(Debug, Serialize)]
pub struct Output {
    pub schema: u32,
    pub ok: bool,
    pub stale: bool,
    pub fetched_at: Option<i64>,
    pub now: i64,
    pub cooldown_until: Option<i64>,
    pub error: Option<ErrorOut>,
    pub session: SectionOut,
    pub weekly: SectionOut,
    pub credits: CreditsOut,
    pub models: Vec<ModelOut>,
    pub source: Option<String>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ErrorOut {
    pub kind: &'static str,
    pub message: String,
    pub status: Option<u16>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct SectionOut {
    pub available: bool,
    pub percentage: f64,
    pub resets_at: Option<i64>,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct CreditsOut {
    pub available: bool,
    pub percentage: f64,
    pub remaining: f64,
    pub total: f64,
    /// What the widget prints as `$0.00`: the credit left to spend.
    pub balance: f64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ModelOut {
    pub id: String,
    pub label: String,
    pub available: bool,
    pub percentage: f64,
    pub resets_at: Option<i64>,
    /// Extra fields beyond the schema example; consumers may ignore them.
    pub kind: String,
    pub active: bool,
}

/// What the poll produced, before rendering.
pub struct Outcome<'a> {
    pub snapshot: Option<&'a UsageData>,
    pub fetched_at: Option<i64>,
    pub error: Option<PollError>,
    pub cooldown_until: Option<i64>,
    pub source: Option<String>,
    pub now: i64,
}

pub fn render(outcome: Outcome<'_>) -> Output {
    let snapshot = outcome.snapshot;
    let has_data = snapshot.is_some();
    let credits = snapshot.and_then(|data| data.credits.as_ref());
    Output {
        schema: SCHEMA,
        ok: outcome.error.is_none(),
        stale: outcome.error.is_some() && has_data,
        fetched_at: has_data.then_some(outcome.fetched_at).flatten(),
        now: outcome.now,
        cooldown_until: outcome.cooldown_until,
        error: outcome.error.map(|error| ErrorOut {
            kind: error.kind(),
            message: error.message(),
            status: error.status(),
        }),
        session: snapshot
            .map(|data| section(&data.session))
            .unwrap_or_default(),
        weekly: snapshot
            .map(|data| section(&data.weekly))
            .unwrap_or_default(),
        credits: credits
            .map(|credits| CreditsOut {
                available: true,
                percentage: percent(credits.percentage),
                remaining: finite(credits.remaining),
                total: finite(credits.total),
                balance: finite(credits.remaining),
            })
            .unwrap_or_default(),
        models: snapshot.map(models).unwrap_or_default(),
        source: outcome.source,
    }
}

fn finite(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

/// The schema promises 0..=100. Over-limit readings show as full.
fn percent(value: f64) -> f64 {
    finite(value).clamp(0.0, 100.0)
}

fn section(section: &UsageSection) -> SectionOut {
    SectionOut {
        available: section.available,
        percentage: percent(section.percentage),
        resets_at: section.resets_at,
    }
}

/// Model-scoped quotas (e.g. Fable). Ids are slugs of the model name. When
/// one model has several quotas, the weekly one keeps the bare id and the
/// others use their unique limit key.
fn models(data: &UsageData) -> Vec<ModelOut> {
    let scoped: Vec<_> = data
        .limits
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
        .map(|((limit, _), id)| ModelOut {
            id,
            label: limit.label.clone(),
            available: limit.usage.available,
            percentage: percent(limit.usage.percentage),
            resets_at: limit.usage.resets_at,
            kind: limit.kind.clone(),
            active: limit.is_active,
        })
        .collect()
}

pub fn to_json_line(output: &Output) -> String {
    serde_json::to_string(output).unwrap_or_else(|_| {
        // Serializing plain data cannot fail; keep the "always one JSON line" promise anyway.
        format!(
            r#"{{"schema":{SCHEMA},"ok":false,"stale":false,"fetched_at":null,"now":{},"cooldown_until":null,"error":{{"kind":"unexpected","message":"internal serialization error","status":null}},"session":{{"available":false,"percentage":0.0,"resets_at":null}},"weekly":{{"available":false,"percentage":0.0,"resets_at":null}},"credits":{{"available":false,"percentage":0.0,"remaining":0.0,"total":0.0,"balance":0.0}},"models":[],"source":null}}"#,
            output.now
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::usage::parse_usage_body;
    use serde_json::{Value, json};

    const FIXTURE: &str = include_str!("usage/fixtures/claude.json");

    fn render_json(outcome: Outcome<'_>) -> Value {
        let line = to_json_line(&render(outcome));
        assert!(!line.contains('\n'), "exactly one line");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn success_matches_the_schema_example_shape() {
        let data = parse_usage_body(FIXTURE).unwrap();
        let json = render_json(Outcome {
            snapshot: Some(&data),
            fetched_at: Some(1_764_800_000),
            error: None,
            cooldown_until: None,
            source: Some("/home/user/.claude/.credentials.json".into()),
            now: 1_764_800_005,
        });
        assert_eq!(
            json,
            json!({
                "schema": 1,
                "ok": true,
                "stale": false,
                "fetched_at": 1_764_800_000,
                "now": 1_764_800_005,
                "cooldown_until": null,
                "error": null,
                "session": {"available": true, "percentage": 42.0, "resets_at": 1_800_008_100},
                "weekly": {"available": true, "percentage": 63.0, "resets_at": 1_800_273_600},
                "credits": {"available": false, "percentage": 0.0, "remaining": 0.0, "total": 0.0, "balance": 0.0},
                "models": [{"id": "fable", "label": "Fable", "available": true, "percentage": 18.0,
                            "resets_at": 1_800_273_600, "kind": "weekly_scoped", "active": true}],
                "source": "/home/user/.claude/.credentials.json"
            })
        );
    }

    #[test]
    fn errors_keep_the_last_snapshot_as_stale() {
        let data = parse_usage_body(FIXTURE).unwrap();
        let json = render_json(Outcome {
            snapshot: Some(&data),
            fetched_at: Some(1_764_800_000),
            error: Some(PollError::CoolingDown(429)),
            cooldown_until: Some(1_764_800_900),
            source: None,
            now: 1_764_800_005,
        });
        assert_eq!(json["ok"], false);
        assert_eq!(json["stale"], true);
        assert_eq!(json["cooldown_until"], 1_764_800_900);
        assert_eq!(json["error"]["kind"], "rate_limited");
        assert_eq!(json["error"]["status"], 429);
        assert_eq!(json["session"]["percentage"], 42.0);
        assert_eq!(json["fetched_at"], 1_764_800_000);
    }

    #[test]
    fn errors_without_data_report_unavailable_windows() {
        let json = render_json(Outcome {
            snapshot: None,
            fetched_at: None,
            error: Some(PollError::NoCredentials),
            cooldown_until: None,
            source: Some("/x/.credentials.json".into()),
            now: 5,
        });
        assert_eq!(json["ok"], false);
        assert_eq!(json["stale"], false);
        assert_eq!(json["fetched_at"], Value::Null);
        assert_eq!(json["error"]["kind"], "no_credentials");
        assert_eq!(json["error"]["status"], Value::Null);
        assert_eq!(json["session"]["available"], false);
        assert_eq!(json["weekly"]["available"], false);
        assert_eq!(json["models"], json!([]));
    }

    #[test]
    fn credits_balance_and_percent_bounds() {
        let data = UsageData {
            session: UsageSection {
                available: true,
                percentage: 112.5,
                resets_at: None,
            },
            credits: Some(crate::usage::CreditsSection {
                percentage: 27.18,
                remaining: 36.41,
                total: 50.0,
            }),
            ..Default::default()
        };
        let json = render_json(Outcome {
            snapshot: Some(&data),
            fetched_at: Some(1),
            error: None,
            cooldown_until: None,
            source: None,
            now: 2,
        });
        assert_eq!(json["session"]["percentage"], 100.0);
        assert_eq!(
            json["credits"],
            json!({"available": true, "percentage": 27.18, "remaining": 36.41, "total": 50.0, "balance": 36.41})
        );
    }

    #[test]
    fn duplicate_model_ids_fall_back_to_limit_keys() {
        let data = parse_usage_body(
            r#"{"limits":[
                {"kind":"weekly_scoped","percent":43,"scope":{"model":{"display_name":"Fable"}}},
                {"kind":"monthly_scoped","percent":7,"scope":{"model":{"display_name":"Fable"}}},
                {"kind":"session","percent":1}
            ], "seven_day_opus": {"utilization": 15}}"#,
        )
        .unwrap();
        let ids: Vec<String> = models(&data).into_iter().map(|model| model.id).collect();
        assert_eq!(ids, ["monthly_scoped_fable", "opus", "fable"]);
    }
}
