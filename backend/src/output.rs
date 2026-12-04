//! The schema-2 JSON line printed on stdout (docs/DESIGN.md).

use serde::Serialize;

use crate::provider::{Provider, ProviderError, UsageData, UsageSection};

pub const SCHEMA: u32 = 2;

#[derive(Debug, Serialize)]
pub struct Output {
    pub schema: u32,
    pub now: i64,
    /// In request order.
    pub providers: Vec<ProviderOut>,
}

#[derive(Debug, Serialize)]
pub struct ProviderOut {
    pub id: String,
    pub name: String,
    pub ok: bool,
    pub stale: bool,
    pub fetched_at: Option<i64>,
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
    /// Only on `weekly`, and only when it is not the seven-day window
    /// (e.g. `"30d"`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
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

/// What one provider's poll produced, before rendering.
pub struct Outcome<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub snapshot: Option<&'a UsageData>,
    pub fetched_at: Option<i64>,
    pub error: Option<ProviderError>,
    pub cooldown_until: Option<i64>,
    pub source: Option<String>,
}

pub fn render_provider(outcome: Outcome<'_>) -> ProviderOut {
    let snapshot = outcome.snapshot;
    let has_data = snapshot.is_some();
    let credits = snapshot.and_then(|data| data.credits.as_ref());
    ProviderOut {
        id: outcome.id.to_string(),
        name: outcome.name.to_string(),
        ok: outcome.error.is_none(),
        stale: outcome.error.is_some() && has_data,
        fetched_at: has_data.then_some(outcome.fetched_at).flatten(),
        cooldown_until: outcome.cooldown_until,
        error: outcome.error.map(|error| ErrorOut {
            kind: error.kind.as_str(),
            message: error.message,
            status: error.status,
        }),
        session: snapshot
            .map(|data| section(&data.session))
            .unwrap_or_default(),
        weekly: snapshot
            .map(|data| SectionOut {
                label: data.weekly_label.clone(),
                ..section(&data.weekly)
            })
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
        models: snapshot
            .map(|data| {
                data.models
                    .iter()
                    .map(|model| ModelOut {
                        id: model.id.clone(),
                        label: model.label.clone(),
                        available: model.usage.available,
                        percentage: percent(model.usage.percentage),
                        resets_at: model.usage.resets_at,
                        kind: model.kind.clone(),
                        active: model.active,
                    })
                    .collect()
            })
            .unwrap_or_default(),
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
        label: None,
    }
}

pub fn to_json_line(output: &Output) -> String {
    serde_json::to_string(output).unwrap_or_else(|_| {
        // Serializing plain data cannot fail; keep the "always one JSON line" promise anyway.
        format!(
            r#"{{"schema":{SCHEMA},"now":{},"providers":[]}}"#,
            output.now
        )
    })
}

/// `providers` command output: `[{"id":"...","name":"..."}]`.
pub fn providers_json(providers: &[Box<dyn Provider>]) -> String {
    #[derive(Serialize)]
    struct Entry {
        id: &'static str,
        name: &'static str,
    }
    let entries: Vec<Entry> = providers
        .iter()
        .map(|provider| Entry {
            id: provider.id(),
            name: provider.name(),
        })
        .collect();
    serde_json::to_string(&entries).unwrap_or_else(|_| "[]".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{CreditsSection, ErrorKind, ModelUsage};
    use serde_json::{Value, json};

    fn sample() -> UsageData {
        UsageData {
            session: UsageSection {
                available: true,
                percentage: 40.0,
                resets_at: Some(1_764_807_000),
            },
            weekly: UsageSection {
                available: true,
                percentage: 6.0,
                resets_at: Some(1_765_200_000),
            },
            credits: None,
            models: vec![ModelUsage {
                id: "fable".into(),
                label: "Fable".into(),
                usage: UsageSection {
                    available: true,
                    percentage: 12.0,
                    resets_at: Some(1_765_200_000),
                },
                kind: "weekly_scoped".into(),
                active: true,
            }],
            source: Some("/stale/source".into()),
            ..UsageData::default()
        }
    }

    fn outcome<'a>(snapshot: Option<&'a UsageData>, error: Option<ProviderError>) -> Outcome<'a> {
        Outcome {
            id: "sample",
            name: "Sample Tool",
            snapshot,
            fetched_at: Some(1_764_800_000),
            error,
            cooldown_until: None,
            source: Some("/home/user/.sample/login.json".into()),
        }
    }

    fn render_json(providers: Vec<ProviderOut>) -> Value {
        let line = to_json_line(&Output {
            schema: SCHEMA,
            now: 1_764_800_005,
            providers,
        });
        assert!(!line.contains('\n'), "exactly one line");
        serde_json::from_str(&line).unwrap()
    }

    #[test]
    fn success_matches_the_schema_example_shape() {
        let data = sample();
        let json = render_json(vec![render_provider(outcome(Some(&data), None))]);
        assert_eq!(
            json,
            json!({
                "schema": 2,
                "now": 1_764_800_005,
                "providers": [{
                    "id": "sample",
                    "name": "Sample Tool",
                    "ok": true,
                    "stale": false,
                    "fetched_at": 1_764_800_000,
                    "cooldown_until": null,
                    "error": null,
                    "session": {"available": true, "percentage": 40.0, "resets_at": 1_764_807_000},
                    "weekly": {"available": true, "percentage": 6.0, "resets_at": 1_765_200_000},
                    "credits": {"available": false, "percentage": 0.0, "remaining": 0.0, "total": 0.0, "balance": 0.0},
                    "models": [{"id": "fable", "label": "Fable", "available": true, "percentage": 12.0,
                                "resets_at": 1_765_200_000, "kind": "weekly_scoped", "active": true}],
                    "source": "/home/user/.sample/login.json"
                }]
            })
        );
    }

    #[test]
    fn errors_keep_the_last_snapshot_as_stale() {
        let data = sample();
        let mut limited = outcome(Some(&data), Some(ProviderError::cooling_down(429)));
        limited.cooldown_until = Some(1_764_800_900);
        let json = render_json(vec![render_provider(limited)]);
        let provider = &json["providers"][0];
        assert_eq!(provider["ok"], false);
        assert_eq!(provider["stale"], true);
        assert_eq!(provider["cooldown_until"], 1_764_800_900);
        assert_eq!(provider["error"]["kind"], "rate_limited");
        assert_eq!(provider["error"]["status"], 429);
        assert_eq!(provider["session"]["percentage"], 40.0);
        assert_eq!(provider["fetched_at"], 1_764_800_000);
    }

    #[test]
    fn errors_without_data_report_unavailable_windows() {
        let json = render_json(vec![render_provider(outcome(
            None,
            Some(ProviderError::new(ErrorKind::NoCredentials, "sign in")),
        ))]);
        let provider = &json["providers"][0];
        assert_eq!(provider["ok"], false);
        assert_eq!(provider["stale"], false);
        assert_eq!(provider["fetched_at"], Value::Null);
        assert_eq!(provider["error"]["kind"], "no_credentials");
        assert_eq!(provider["error"]["message"], "sign in");
        assert_eq!(provider["error"]["status"], Value::Null);
        assert_eq!(provider["session"]["available"], false);
        assert_eq!(provider["weekly"]["available"], false);
        assert_eq!(provider["models"], json!([]));
    }

    #[test]
    fn credits_balance_and_percent_bounds() {
        let data = UsageData {
            session: UsageSection {
                available: true,
                percentage: 112.5,
                resets_at: None,
            },
            credits: Some(CreditsSection {
                percentage: 27.18,
                remaining: 36.41,
                total: 50.0,
            }),
            ..Default::default()
        };
        let json = render_json(vec![render_provider(outcome(Some(&data), None))]);
        let provider = &json["providers"][0];
        assert_eq!(provider["session"]["percentage"], 100.0);
        assert_eq!(
            provider["credits"],
            json!({"available": true, "percentage": 27.18, "remaining": 36.41, "total": 50.0, "balance": 36.41})
        );
    }

    #[test]
    fn providers_keep_their_order() {
        let json = render_json(vec![
            render_provider(Outcome {
                id: "b",
                name: "B",
                ..outcome(None, None)
            }),
            render_provider(Outcome {
                id: "a",
                name: "A",
                ..outcome(None, None)
            }),
        ]);
        assert_eq!(json["providers"][0]["id"], "b");
        assert_eq!(json["providers"][1]["id"], "a");
        assert_eq!(json["providers"][1]["name"], "A");
    }

    struct Named(&'static str, &'static str);

    impl Provider for Named {
        fn id(&self) -> &'static str {
            self.0
        }

        fn name(&self) -> &'static str {
            self.1
        }

        fn fetch(&self, _: &crate::provider::FetchContext) -> Result<UsageData, ProviderError> {
            unreachable!()
        }
    }

    #[test]
    fn providers_command_lists_ids_and_names() {
        let providers: Vec<Box<dyn Provider>> = vec![
            Box::new(Named("one", "One Tool")),
            Box::new(Named("two", "Two")),
        ];
        assert_eq!(
            providers_json(&providers),
            r#"[{"id":"one","name":"One Tool"},{"id":"two","name":"Two"}]"#
        );
        assert_eq!(providers_json(&[]), "[]");
    }
}
