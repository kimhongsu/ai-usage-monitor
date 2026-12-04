//! Retry-After cooldown for the usage endpoint, persisted between runs.
//!
//! Ported from the original `poller/retry_after.rs`. The original keeps the
//! cooldown in memory inside a long-running app; this backend is started by
//! the widget for every poll, so the same rules work on a cooldown stored in
//! the state file, with wall-clock milliseconds instead of `Instant`:
//!
//! - A 429 or 5xx with a usable `Retry-After` starts a cooldown, capped at 15
//!   minutes. A 429 without one still cools down for 60 seconds; a 5xx
//!   without one does not.
//! - While cooling down, automatic polls send nothing.
//! - A manual refresh (`poll --force`) may probe once per minute, counted from
//!   the cooldown start or the previous probe. A failed probe never extends
//!   or replaces the original deadline.
//! - A later, longer cooldown replaces a shorter one; a shorter one never
//!   shortens the current deadline. Any 2xx clears the cooldown.

use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

// Bound the stored cooldown so a bad header cannot lock out an account.
pub const MAX_RETRY_AFTER: Duration = Duration::from_secs(15 * 60);
pub const MANUAL_RETRY_AFTER: Duration = Duration::from_secs(60);
pub const DEFAULT_RATE_LIMIT_DELAY: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cooldown {
    /// When the rate-limited response arrived, Unix milliseconds.
    pub received_at_ms: i64,
    pub delay_ms: i64,
    pub status: u16,
    /// Last manual probe sent during this cooldown, Unix milliseconds.
    pub last_probe_ms: Option<i64>,
}

impl Cooldown {
    pub fn until_ms(&self) -> i64 {
        self.received_at_ms.saturating_add(self.delay_ms)
    }

    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        (self.until_ms() - now_ms).max(0)
    }

    /// The deadline in whole Unix seconds, rounded up so the widget never
    /// retries just before it.
    pub fn until_secs(&self) -> i64 {
        self.until_ms().saturating_add(999).div_euclid(1000)
    }
}

/// Whether a usage request may be sent now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gate {
    Send { manual_probe: bool },
    Blocked(Cooldown),
}

/// Decides whether to send, dropping an expired cooldown and recording a
/// manual probe when one is admitted.
pub fn gate(cooldown: &mut Option<Cooldown>, now_ms: i64, manual: bool) -> Gate {
    if cooldown.is_some_and(|c| c.remaining_ms(now_ms) == 0) {
        *cooldown = None;
    }
    let Some(active) = cooldown.as_mut() else {
        return Gate::Send {
            manual_probe: false,
        };
    };
    let since_probe = now_ms - active.last_probe_ms.unwrap_or(active.received_at_ms);
    if !manual || since_probe <= MANUAL_RETRY_AFTER.as_millis() as i64 {
        return Gate::Blocked(*active);
    }
    // Admit one manual probe per minute without extending the deadline,
    // even if the request then fails to connect.
    active.last_probe_ms = Some(now_ms);
    Gate::Send { manual_probe: true }
}

/// Updates the cooldown from a usage endpoint response.
pub fn record_response(
    cooldown: &mut Option<Cooldown>,
    status: u16,
    retry_after: Option<&str>,
    manual_probe: bool,
    now_ms: i64,
    now: SystemTime,
) {
    let rate_limited = status == 429 || (500..600).contains(&status);
    if (200..300).contains(&status) {
        *cooldown = None;
        return;
    }
    // A probe tests recovery from an existing cooldown; a failed probe keeps
    // its original deadline, even with a new Retry-After header.
    if manual_probe || !rate_limited {
        return;
    }
    let Some(delay) = retry_after
        .and_then(|value| parse_retry_after(value, now))
        .filter(|delay| !delay.is_zero())
        // Some rate-limit responses omit Retry-After. Still throttle manual
        // refreshes, which can bypass the widget's poll timer.
        .or_else(|| (status == 429).then_some(DEFAULT_RATE_LIMIT_DELAY))
    else {
        return;
    };
    let delay_ms = delay.as_millis() as i64;
    let longer = cooldown.is_none_or(|current| delay_ms > current.remaining_ms(now_ms));
    if longer {
        *cooldown = Some(Cooldown {
            received_at_ms: now_ms,
            delay_ms,
            status,
            last_probe_ms: None,
        });
    }
}

/// Seconds or an HTTP date, capped at [`MAX_RETRY_AFTER`]. Past dates are zero.
pub fn parse_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
    let value = value.trim();
    let delay = if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        Duration::from_secs(value.parse().unwrap_or(MAX_RETRY_AFTER.as_secs()))
    } else {
        let deadline = httpdate::parse_http_date(value).ok()?;
        deadline.duration_since(now).unwrap_or_default()
    };
    Some(delay.min(MAX_RETRY_AFTER))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW_MS: i64 = 1_800_000_000_000;

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_millis(NOW_MS as u64)
    }

    fn cooled(status: u16, retry_after: Option<&str>) -> Option<Cooldown> {
        let mut cooldown = None;
        record_response(&mut cooldown, status, retry_after, false, NOW_MS, now());
        cooldown
    }

    #[test]
    fn parses_seconds_dates_and_invalid_values() {
        let now = httpdate::parse_http_date("Wed, 23 Sep 2026 00:00:00 GMT").unwrap();
        for value in ["120", " 120 ", "Wed, 23 Sep 2026 00:02:00 GMT"] {
            assert_eq!(
                parse_retry_after(value, now),
                Some(Duration::from_secs(120))
            );
        }
        for value in ["0", "Tue, 22 Sep 2026 00:00:00 GMT"] {
            assert_eq!(parse_retry_after(value, now), Some(Duration::ZERO));
        }
        for value in ["", " ", "-1", "+1", "1.5", "tomorrow"] {
            assert_eq!(parse_retry_after(value, now), None, "{value}");
        }
    }

    #[test]
    fn caps_seconds_and_http_dates_at_fifteen_minutes() {
        let now = httpdate::parse_http_date("Wed, 23 Sep 2026 00:00:00 GMT").unwrap();
        for (seconds, date) in [
            (899, "Wed, 23 Sep 2026 00:14:59 GMT"),
            (900, "Wed, 23 Sep 2026 00:15:00 GMT"),
            (901, "Wed, 23 Sep 2026 00:15:01 GMT"),
        ] {
            let expected = Some(Duration::from_secs(seconds.min(900)));
            assert_eq!(parse_retry_after(&seconds.to_string(), now), expected);
            assert_eq!(parse_retry_after(date, now), expected);
        }
        for value in [
            "18446744073709551615",
            "999999999999999999999999999999",
            "Fri, 31 Dec 9999 23:59:59 GMT",
        ] {
            assert_eq!(parse_retry_after(value, now), Some(MAX_RETRY_AFTER));
        }
    }

    #[test]
    fn rate_limits_and_server_errors_with_retry_after_cool_down_bounded() {
        for status in [429, 500, 503] {
            let cooldown = cooled(status, Some("999999")).unwrap();
            assert_eq!(cooldown.delay_ms, 900_000);
            assert_eq!(cooldown.status, status);
            assert_eq!(cooldown.until_secs(), NOW_MS / 1000 + 900);
        }
    }

    #[test]
    fn missing_or_unusable_retry_after_defaults_only_for_429() {
        for header in [
            None,
            Some("invalid"),
            Some("0"),
            Some("Sun, 06 Nov 1994 08:49:37 GMT"),
        ] {
            assert_eq!(cooled(429, header).unwrap().delay_ms, 60_000, "{header:?}");
            assert_eq!(cooled(503, header), None, "{header:?}");
        }
        // Other failures never cool down.
        for status in [400, 401, 403, 404] {
            assert_eq!(cooled(status, Some("120")), None);
        }
    }

    #[test]
    fn automatic_polls_are_blocked_until_expiry() {
        let mut cooldown = cooled(429, Some("120"));
        for offset in [0, 1_000, 119_999] {
            assert!(matches!(
                gate(&mut cooldown, NOW_MS + offset, false),
                Gate::Blocked(_)
            ));
        }
        assert_eq!(
            gate(&mut cooldown, NOW_MS + 120_000, false),
            Gate::Send {
                manual_probe: false
            }
        );
        assert_eq!(cooldown, None, "expired cooldowns are dropped");
    }

    #[test]
    fn manual_refresh_waits_a_minute_then_probes_once_per_minute() {
        let mut cooldown = cooled(429, Some("900"));
        assert!(matches!(
            gate(&mut cooldown, NOW_MS + 59_000, true),
            Gate::Blocked(_)
        ));
        assert!(matches!(
            gate(&mut cooldown, NOW_MS + 60_000, true),
            Gate::Blocked(_)
        ));
        // Automatic polls never probe.
        assert!(matches!(
            gate(&mut cooldown, NOW_MS + 61_000, false),
            Gate::Blocked(_)
        ));
        assert_eq!(
            gate(&mut cooldown, NOW_MS + 61_000, true),
            Gate::Send { manual_probe: true }
        );
        assert_eq!(cooldown.unwrap().last_probe_ms, Some(NOW_MS + 61_000));
        // The probe counts even if it never connects: no repeat within a minute.
        assert!(matches!(
            gate(&mut cooldown, NOW_MS + 100_000, true),
            Gate::Blocked(_)
        ));
        assert_eq!(
            gate(&mut cooldown, NOW_MS + 122_000, true),
            Gate::Send { manual_probe: true }
        );
    }

    #[test]
    fn failed_manual_probe_keeps_the_original_deadline() {
        for status in [429, 503] {
            for header in [None, Some("900"), Some("999999999999999999999999999999")] {
                let mut cooldown = cooled(status, Some("900"));
                let original = cooldown.unwrap();
                let probe_at = NOW_MS + 61_000;
                assert_eq!(
                    gate(&mut cooldown, probe_at, true),
                    Gate::Send { manual_probe: true }
                );
                record_response(&mut cooldown, status, header, true, probe_at, now());
                let after = cooldown.unwrap();
                assert_eq!(after.received_at_ms, original.received_at_ms);
                assert_eq!(after.delay_ms, original.delay_ms);
                assert_eq!(after.last_probe_ms, Some(probe_at));
            }
        }
    }

    #[test]
    fn successful_responses_clear_the_cooldown() {
        let mut cooldown = cooled(429, Some("900"));
        let probe_at = NOW_MS + 61_000;
        gate(&mut cooldown, probe_at, true);
        record_response(&mut cooldown, 200, None, true, probe_at, now());
        assert_eq!(cooldown, None);
    }

    #[test]
    fn shorter_cooldowns_never_shorten_the_deadline() {
        let mut cooldown = cooled(429, Some("600"));
        record_response(&mut cooldown, 429, Some("60"), false, NOW_MS + 1_000, now());
        assert_eq!(cooldown.unwrap().received_at_ms, NOW_MS);
        record_response(
            &mut cooldown,
            503,
            Some("900"),
            false,
            NOW_MS + 1_000,
            now(),
        );
        let longer = cooldown.unwrap();
        assert_eq!(longer.received_at_ms, NOW_MS + 1_000);
        assert_eq!(longer.delay_ms, 900_000);
        assert_eq!(longer.status, 503);
    }

    #[test]
    fn deadline_seconds_round_up() {
        let cooldown = Cooldown {
            received_at_ms: 1_000_500,
            delay_ms: 60_000,
            status: 429,
            last_probe_ms: None,
        };
        assert_eq!(cooldown.until_secs(), 1_061);
        assert_eq!(cooldown.remaining_ms(1_060_000), 500);
        assert_eq!(cooldown.remaining_ms(2_000_000), 0);
    }
}
