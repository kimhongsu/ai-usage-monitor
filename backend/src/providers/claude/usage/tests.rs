use super::*;
use ureq::http::{HeaderName, HeaderValue};

const FIXTURE: &str = include_str!("fixtures/claude.json");

fn usage_from_json(json: &str) -> ClaudeUsage {
    let response: UsageResponse = serde_json::from_str(json).expect("fixture should deserialize");
    usage_from_response(response)
}

fn headers(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut map = HeaderMap::new();
    for (name, value) in pairs {
        map.insert(
            HeaderName::from_static(name),
            HeaderValue::from_str(value).unwrap(),
        );
    }
    map
}

#[test]
fn saved_usage_response_parses_into_windows_and_model_limits() {
    let data = parse_usage_body(FIXTURE).unwrap();
    assert_eq!(
        data.session,
        UsageSection {
            available: true,
            percentage: 42.0,
            resets_at: parse_iso8601(Some("2027-01-15T10:15:00Z")),
        }
    );
    assert_eq!(data.session.resets_at, Some(1_800_008_100));
    assert!(data.weekly.available);
    assert_eq!(data.weekly.percentage, 63.0);
    assert!(data.credits.is_none());
    let fable = data
        .limits
        .iter()
        .find(|limit| limit.key == "weekly_scoped_fable")
        .unwrap();
    assert_eq!(fable.model.as_deref(), Some("Fable"));
    assert_eq!(fable.usage.percentage, 18.0);
    assert!(fable.is_active);
}

#[test]
fn malformed_usage_responses_are_unexpected() {
    for json in [
        "not json",
        "{}",
        r#"{"five_hour":{"utilization":"wrong"}}"#,
        r#"{"limits":[{"kind":"weekly_scoped"}]}"#,
    ] {
        assert_eq!(
            parse_usage_body(json),
            Err(ClaudeError::UnexpectedResponse),
            "{json}"
        );
    }
}

#[test]
fn array_only_usage_fills_standard_windows_without_using_scoped_caps() {
    let data = parse_usage_body(
        r#"{"limits":[
            {"kind":"session","percent":29},
            {"kind":"weekly_all","percent":26},
            {"kind":"weekly_scoped","percent":99,"is_active":true,"scope":{"model":{"display_name":"Fable"}}}
        ]}"#,
    )
    .unwrap();
    assert_eq!(data.session.percentage, 29.0);
    assert_eq!(data.weekly.percentage, 26.0);
    assert_eq!(data.limits.len(), 3);
    let data = usage_from_json(
        r#"{"five_hour":{"utilization":10},"seven_day":{"utilization":20},"limits":[{"kind":"session","percent":90},{"kind":"weekly_all","percent":95}]}"#,
    );
    assert_eq!(data.session.percentage, 10.0);
    assert_eq!(data.weekly.percentage, 20.0);
}

#[test]
fn reported_windows_without_resets_remain_available() {
    for percentage in [0.0, 42.0] {
        let data = usage_from_json(&format!(
            r#"{{"five_hour":{{"utilization":{percentage},"resets_at":null}},"seven_day":null}}"#,
        ));
        assert!(data.session.available);
        assert_eq!(data.session.percentage, percentage);
        assert!(data.session.resets_at.is_none());
        assert!(!data.weekly.available);
        assert!(data.missing_reset_times());
    }
}

#[test]
fn weekly_and_fable_only_usage_preserves_the_absent_session() {
    let data = parse_usage_body(
        r#"{"five_hour":null,"seven_day":{"utilization":26},"limits":[{"kind":"weekly_scoped","percent":43,"scope":{"model":{"display_name":"Fable"}}}]}"#,
    )
    .unwrap();
    let cached: ClaudeUsage = serde_json::from_str(&serde_json::to_string(&data).unwrap()).unwrap();
    assert_eq!(cached, data);
    assert!(!data.session.available);
    assert!(data.weekly.available);
    assert_eq!(data.limits[0].model.as_deref(), Some("Fable"));
}

#[test]
fn reset_fallback_does_not_restore_absent_windows_or_replace_usage() {
    let fallback = usage_from_json(
        r#"{"five_hour":{"utilization":90,"resets_at":"2030-01-01T00:00:00Z"},"seven_day":{"utilization":95,"resets_at":"2030-01-02T00:00:00Z"}}"#,
    );
    for json in [
        r#"{"seven_day":{"utilization":26}}"#,
        r#"{"five_hour":{"utilization":0}}"#,
        r#"{"five_hour":{"utilization":29,"resets_at":"2030-01-03T00:00:00Z"},"seven_day":{"utilization":26}}"#,
    ] {
        let mut data = usage_from_json(json);
        let original = data.clone();
        data.fill_missing_reset_times(&fallback);
        for (section, original, fallback) in [
            (&data.session, &original.session, &fallback.session),
            (&data.weekly, &original.weekly, &fallback.weekly),
        ] {
            assert_eq!(section.available, original.available);
            assert_eq!(section.percentage, original.percentage);
            let expected = if original.available {
                original.resets_at.or(fallback.resets_at)
            } else {
                None
            };
            assert_eq!(section.resets_at, expected);
        }
    }
}

#[test]
fn spend_becomes_a_credit_gauge_against_the_plan_cap() {
    let data = usage_from_json(
        r#"{
            "seven_day": {"utilization": 100.0, "resets_at": null},
            "spend": {
                "used": {"amount_minor": 1359, "currency": "USD", "exponent": 2},
                "limit": {"amount_minor": 5000, "currency": "USD", "exponent": 2},
                "percent": 27, "enabled": true
            }
        }"#,
    );
    let credits = data.credits.expect("enabled spend should expose a gauge");
    assert!((credits.percentage - 27.18).abs() < 0.01);
    assert!((credits.remaining - 36.41).abs() < 0.001);
    assert_eq!(credits.total, 50.0);
}

#[test]
fn credits_wait_for_a_spent_window_and_enabled_capped_spend() {
    let spend = r#""spend": {"used": {"amount_minor": 1359, "exponent": 2},
                             "limit": {"amount_minor": 5000, "exponent": 2}, "enabled": true}"#;
    let json = format!(r#"{{"five_hour": {{"utilization": 40.0}}, {spend}}}"#);
    assert!(usage_from_json(&json).credits.is_none());
    let json = format!(r#"{{"five_hour": {{"utilization": 100.0}}, {spend}}}"#);
    assert!(usage_from_json(&json).credits.is_some());
    for json in [
        r#"{"seven_day": {"utilization": 100.0}, "spend": {"used": {"amount_minor": 10, "exponent": 2}, "limit": {"amount_minor": 5000, "exponent": 2}, "enabled": false}}"#,
        r#"{"seven_day": {"utilization": 100.0}, "spend": {"used": {"amount_minor": 10, "exponent": 2}, "limit": {"amount_minor": 0, "exponent": 2}, "enabled": true}}"#,
        r#"{"seven_day": {"utilization": 100.0}, "spend": {"used": {"amount_minor": 0, "exponent": 2}, "limit": {"amount_minor": 5000, "exponent": 2}, "enabled": true}}"#,
    ] {
        assert!(usage_from_json(json).credits.is_none(), "{json}");
    }
}

#[test]
fn limits_keep_model_metadata_and_ignore_malformed_entries() {
    let values = vec![
        serde_json::json!({"kind":"weekly_scoped","percent":43,"resets_at":"2030-01-01T00:00:00Z","scope":{"model":{"id":null,"display_name":"Fable"}},"is_active":true}),
        serde_json::json!({"kind":"monthly_scoped","percent":0,"scope":{"model":{"id":"future-v2","display_name":"Future Model 2"}}}),
        Value::Null,
        serde_json::json!({"kind":"","percent":3}),
        serde_json::json!({"kind":"bad","percent":-1}),
        serde_json::json!({"kind":"bad","percent":"43"}),
    ];
    let limits = parse_limits(&values, &BTreeMap::new());
    assert_eq!(limits.len(), 2);
    assert!(
        limits
            .iter()
            .any(|l| l.key == "weekly_scoped_fable" && l.is_active)
    );
    let future = limits
        .iter()
        .find(|l| l.key == "monthly_scoped_future_model_2")
        .unwrap();
    assert_eq!(future.model_id.as_deref(), Some("future-v2"));
}

#[test]
fn legacy_model_buckets_coexist_without_duplicating_the_array() {
    let legacy = BTreeMap::from([
        (
            "seven_day_opus".into(),
            serde_json::json!({"utilization":15,"resets_at":null}),
        ),
        (
            "seven_day_sonnet".into(),
            serde_json::json!({"utilization":25}),
        ),
        ("unrelated".into(), serde_json::json!({"enabled":true})),
        ("absent".into(), Value::Null),
    ]);
    let array = vec![
        serde_json::json!({"kind":"weekly_scoped","percent":50,"scope":{"model":{"display_name":"Sonnet"}}}),
    ];
    let limits = parse_limits(&array, &legacy);
    assert_eq!(limits.len(), 2);
    assert!(
        limits
            .iter()
            .any(|l| l.key == "seven_day_opus" && l.model.as_deref() == Some("Opus"))
    );
    assert!(
        limits
            .iter()
            .any(|l| l.key == "weekly_scoped_sonnet" && l.usage.percentage == 50.0)
    );
}

#[test]
fn colliding_names_have_order_independent_keys() {
    let mut array = vec![
        serde_json::json!({"kind":"weekly_scoped","percent":25,"scope":{"model":{"id":"a","display_name":"A/B"}}}),
        serde_json::json!({"kind":"weekly_scoped","percent":35,"scope":{"model":{"id":"b","display_name":"A B"}}}),
    ];
    array.push(array[0].clone());
    let original = parse_limits(&array, &BTreeMap::new());
    array.reverse();
    assert_eq!(parse_limits(&array, &BTreeMap::new()), original);
    assert_eq!(original.len(), 2);
    assert_ne!(original[0].key, original[1].key);
}

#[test]
fn rate_limit_headers_read_usage_and_resets() {
    let data = parse_rate_limit_headers(&headers(&[
        ("anthropic-ratelimit-unified-5h-utilization", "1"),
        ("anthropic-ratelimit-unified-7d-utilization", "0.5"),
        ("anthropic-ratelimit-unified-5h-reset", "1800000000"),
        ("anthropic-ratelimit-unified-7d-reset", "1800100000"),
    ]));
    assert!(data.session.available && data.weekly.available);
    assert_eq!(data.session.percentage, 100.0);
    assert_eq!(data.weekly.percentage, 50.0);
    assert_eq!(data.session.resets_at, Some(1_800_000_000));
    assert_eq!(data.weekly.resets_at, Some(1_800_100_000));
}

#[test]
fn utilization_headers_report_windows_without_reset_headers() {
    for (header, session, weekly) in [
        ("anthropic-ratelimit-unified-5h-utilization", true, false),
        ("anthropic-ratelimit-unified-7d-utilization", false, true),
        ("anthropic-ratelimit-unified-status", false, false),
    ] {
        let map = headers(&[(header, "0")]);
        assert!(has_rate_limit_headers(&map));
        let data = parse_rate_limit_headers(&map);
        assert_eq!(data.session.available, session);
        assert_eq!(data.weekly.available, weekly);
    }
    assert!(!has_rate_limit_headers(&HeaderMap::new()));
}

#[test]
fn shared_reset_headers_do_not_invent_a_session_window() {
    for status in ["allowed", "rejected"] {
        for (claim, session, weekly) in [
            ("five_hour", true, false),
            ("seven_day", false, true),
            ("unknown", false, false),
        ] {
            let data = parse_rate_limit_headers(&headers(&[
                ("anthropic-ratelimit-unified-status", status),
                ("anthropic-ratelimit-unified-reset", "1787198224"),
                ("anthropic-ratelimit-unified-representative-claim", claim),
            ]));
            assert_eq!(data.session.available, session);
            assert_eq!(data.weekly.available, weekly);
            let rejected = status == "rejected";
            assert_eq!(
                data.session.percentage == 100.0,
                rejected && claim == "five_hour"
            );
            assert_eq!(
                data.weekly.percentage == 100.0,
                rejected && claim == "seven_day"
            );
        }
    }
}

#[test]
fn iso8601_handles_offsets_fractions_and_rejects_garbage() {
    assert_eq!(parse_iso8601(Some("1970-01-01T00:00:00Z")), Some(0));
    assert_eq!(
        parse_iso8601(Some("2027-01-15T10:15:00.123456Z")),
        Some(1_800_008_100)
    );
    assert_eq!(
        parse_iso8601(Some("2027-01-15T19:15:00+09:00")),
        Some(1_800_008_100)
    );
    assert_eq!(
        parse_iso8601(Some("2027-01-15T05:15:00-05:00")),
        Some(1_800_008_100)
    );
    assert_eq!(
        parse_iso8601(Some("2024-02-29T00:00:00Z")),
        Some(1_709_164_800)
    );
    for value in [
        "",
        "2023-02-29T00:00:00Z",
        "2027-13-01T00:00:00Z",
        "2027-01-15 10:15:00Z",
        "2027-01-15T10:15:00.Z",
        "2027-01-15T10:15:00+24:00",
        "yesterday",
    ] {
        assert_eq!(parse_iso8601(Some(value)), None, "{value}");
    }
    assert_eq!(parse_iso8601(None), None);
}

#[test]
fn slugs_are_lowercase_and_underscored() {
    assert_eq!(limit_slug("Future Model 2"), "future_model_2");
    assert_eq!(limit_slug("A/B"), "a_b");
    assert_eq!(limit_slug("同じ"), "unnamed");
}

#[test]
fn model_limits_become_models_and_duplicate_ids_fall_back_to_limit_keys() {
    let data = parse_usage_body(FIXTURE).unwrap().into_usage_data(None);
    assert_eq!(data.models.len(), 1);
    assert_eq!(data.models[0].id, "fable");
    assert_eq!(data.models[0].label, "Fable");
    assert_eq!(data.models[0].usage.percentage, 18.0);

    let data = parse_usage_body(
        r#"{"limits":[
            {"kind":"weekly_scoped","percent":43,"scope":{"model":{"display_name":"Fable"}}},
            {"kind":"monthly_scoped","percent":7,"scope":{"model":{"display_name":"Fable"}}},
            {"kind":"session","percent":1}
        ], "seven_day_opus": {"utilization": 15}}"#,
    )
    .unwrap()
    .into_usage_data(Some("/x".into()));
    let ids: Vec<String> = data.models.into_iter().map(|model| model.id).collect();
    assert_eq!(ids, ["monthly_scoped_fable", "opus", "fable"]);
    assert_eq!(data.source.as_deref(), Some("/x"));
}
