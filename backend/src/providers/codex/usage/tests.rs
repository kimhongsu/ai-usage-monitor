use super::*;

pub const FIXTURE: &str = include_str!("fixtures/codex.json");

fn data(json: &str) -> UsageData {
    into_usage_data(parse_body(json).unwrap(), None, None, None).unwrap()
}

fn credits(balance: &str, has_credits: bool) -> Credits {
    Credits {
        has_credits,
        unlimited: false,
        overage_limit_reached: false,
        balance: Some(balance.into()),
    }
}

#[test]
fn the_fixture_fills_both_windows() {
    let data = into_usage_data(
        parse_body(FIXTURE).unwrap(),
        None,
        Some("fixture-account"),
        Some("/x/auth.json".into()),
    )
    .unwrap();
    assert_eq!(
        data.session,
        UsageSection {
            available: true,
            percentage: 42.0,
            resets_at: Some(1_764_807_000)
        }
    );
    assert_eq!(
        data.weekly,
        UsageSection {
            available: true,
            percentage: 13.0,
            resets_at: Some(1_765_200_000)
        }
    );
    assert_eq!(data.weekly_label, None);
    assert_eq!(data.credits, None);
    assert_eq!(data.source.as_deref(), Some("/x/auth.json"));
    let state = CreditsState::from_value(data.provider_state.as_ref()).unwrap();
    assert_eq!(state.account_id.as_deref(), Some("fixture-account"));
    assert_eq!(state.balance, 0.0);
}

#[test]
fn a_lone_weekly_window_lands_in_the_weekly_bar() {
    let data = data(
        r#"{"plan_type":"plus","rate_limit":{"allowed":true,"limit_reached":false,
            "primary_window":{"used_percent":30,"limit_window_seconds":604800,
                              "reset_after_seconds":100,"reset_at":1765200000},
            "secondary_window":null}}"#,
    );
    assert!(!data.session.available);
    assert_eq!(data.weekly.percentage, 30.0);
}

#[test]
fn windows_are_assigned_by_length_regardless_of_slot() {
    let data = data(
        r#"{"rate_limit":{
            "primary_window":{"used_percent":70,"limit_window_seconds":604800,"reset_at":2},
            "secondary_window":{"used_percent":5,"limit_window_seconds":18000,"reset_at":1}}}"#,
    );
    assert_eq!(data.session.percentage, 5.0);
    assert_eq!(data.weekly.percentage, 70.0);
}

#[test]
fn unlabelled_windows_keep_the_slot_mapping() {
    let data = data(
        r#"{"rate_limit":{"primary_window":{"used_percent":1,"reset_at":1},
                           "secondary_window":{"used_percent":2,"reset_at":2}}}"#,
    );
    assert_eq!(data.session.percentage, 1.0);
    assert_eq!(data.weekly.percentage, 2.0);
}

#[test]
fn an_individual_limit_fills_a_missing_weekly_bar() {
    let data = data(
        r#"{"rate_limit":{"primary_window":{"used_percent":10,"limit_window_seconds":18000,"reset_at":5}},
            "spend_control":{"reached":false,"individual_limit":{"used_percent":120,"reset_at":9}}}"#,
    );
    assert_eq!(data.session.percentage, 10.0);
    assert_eq!(data.weekly.percentage, 100.0);
    assert_eq!(data.weekly.resets_at, Some(9));
    assert_eq!(data.weekly_label.as_deref(), Some("30d"));

    let weekly_wins = data_with_weekly_and_limit();
    assert_eq!(weekly_wins.weekly.percentage, 40.0);
    assert_eq!(weekly_wins.weekly_label, None);
}

fn data_with_weekly_and_limit() -> UsageData {
    data(
        r#"{"rate_limit":{"secondary_window":{"used_percent":40,"limit_window_seconds":604800,"reset_at":5}},
            "spend_control":{"individual_limit":{"used_percent":80,"reset_at":9}}}"#,
    )
}

#[test]
fn responses_without_limits_are_unexpected() {
    assert!(into_usage_data(parse_body("{}").unwrap(), None, None, None).is_none());
    assert!(
        into_usage_data(
            parse_body(r#"{"spend_control":{"individual_limit":{"used_percent":null}}}"#).unwrap(),
            None,
            None,
            None
        )
        .is_none()
    );
    assert!(parse_body("<html>").is_none());
}

#[test]
fn the_first_balance_seeds_the_baseline_and_reads_untouched() {
    let (state, section) = credits_gauge(None, &credits("500", true), true, Some("a"));
    assert_eq!(state.baseline, 500.0);
    assert_eq!(section, None);
}

#[test]
fn spending_against_a_baseline_fills_the_gauge() {
    let previous = CreditsState {
        account_id: Some("a".into()),
        balance: 500.0,
        baseline: 500.0,
    };
    let (state, section) = credits_gauge(Some(previous), &credits("375", true), true, Some("a"));
    assert_eq!(state.baseline, 500.0);
    let section = section.unwrap();
    assert_eq!(section.percentage, 25.0);
    assert_eq!(section.remaining, 15.0);
    assert_eq!(section.total, 20.0);
}

#[test]
fn a_rise_is_a_top_up_and_rebaselines() {
    let previous = CreditsState {
        account_id: Some("a".into()),
        balance: 100.0,
        baseline: 500.0,
    };
    let (state, section) = credits_gauge(Some(previous), &credits("800", true), true, Some("a"));
    assert_eq!(state.baseline, 800.0);
    assert_eq!(section, None);
}

#[test]
fn another_account_reseeds_the_baseline() {
    let previous = CreditsState {
        account_id: Some("a".into()),
        balance: 100.0,
        baseline: 500.0,
    };
    let (state, _) = credits_gauge(Some(previous), &credits("50", true), true, Some("b"));
    assert_eq!(state.baseline, 50.0);
}

#[test]
fn the_gauge_hides_while_an_allowance_remains_or_without_credits() {
    let previous = CreditsState {
        account_id: None,
        balance: 500.0,
        baseline: 500.0,
    };
    let (_, section) = credits_gauge(Some(previous.clone()), &credits("400", true), false, None);
    assert_eq!(section, None);
    let (_, section) = credits_gauge(Some(previous), &credits("400", false), true, None);
    assert_eq!(section, None);
}

#[test]
fn a_reached_overage_limit_pins_the_gauge_full() {
    let previous = CreditsState {
        account_id: None,
        balance: 500.0,
        baseline: 500.0,
    };
    let mut spent = credits("490", true);
    spent.overage_limit_reached = true;
    let (_, section) = credits_gauge(Some(previous), &spent, true, None);
    assert_eq!(section.unwrap().percentage, 100.0);
}

#[test]
fn a_long_window_other_than_seven_days_gets_its_own_label() {
    // The free plan: one 30-day window in the primary slot.
    let data = data(
        r#"{"plan_type":"free","rate_limit":{"allowed":true,"limit_reached":false,
            "primary_window":{"used_percent":1,"limit_window_seconds":2592000,
                              "reset_after_seconds":2235551,"reset_at":1798621199},
            "secondary_window":null}}"#,
    );
    assert!(!data.session.available);
    assert_eq!(data.weekly.percentage, 1.0);
    assert_eq!(data.weekly_label.as_deref(), Some("30d"));
    assert_eq!(long_window_label(604_800), None);
    assert_eq!(long_window_label(86_400), Some("1d".into()));
}
