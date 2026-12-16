//! ISO-8601 UTC timestamps for history entries: formatting the current
//! time and validating stored strings, with the calendar conversion
//! (leap years included) kept here instead of a date dependency.

use std::time::{SystemTime, UNIX_EPOCH};

/// The current UTC time as an ISO-8601 `...Z` timestamp (one-second
/// resolution; history ordering comes from the entry sequence).
pub(crate) fn now_timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    format_timestamp(seconds)
}

/// Format seconds since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ` (UTC).
fn format_timestamp(epoch_secs: u64) -> String {
    let days = (epoch_secs / 86_400) as i64;
    let secs_of_day = epoch_secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        secs_of_day / 3_600,
        (secs_of_day % 3_600) / 60,
        secs_of_day % 60,
    )
}

/// Parse a `YYYY-MM-DDTHH:MM:SS[.fraction]Z` UTC timestamp back to epoch
/// seconds, validating the calendar date (leap days included). Offsets,
/// missing `Z`, and impossible dates are rejected.
pub(crate) fn parse_timestamp(text: &str) -> Option<u64> {
    let bytes = text.as_bytes();
    // "YYYY-MM-DDTHH:MM:SSZ" is 20 bytes; an optional ".digits" fraction
    // may sit between the seconds and the closing Z.
    if bytes.len() < 20
        || bytes[bytes.len() - 1] != b'Z'
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return None;
    }
    if bytes.len() > 20 {
        let fraction = &bytes[20..bytes.len() - 1];
        if bytes[19] != b'.'
            || fraction.is_empty()
            || !fraction.iter().all(|byte| byte.is_ascii_digit())
        {
            return None;
        }
    }
    let field = |range: std::ops::Range<usize>| text.get(range)?.parse::<u32>().ok();
    let (year, month, day, hour, minute, second) = (
        field(0..4)?,
        field(5..7)?,
        field(8..10)?,
        field(11..13)?,
        field(14..16)?,
        field(17..19)?,
    );
    if !(1..=12).contains(&month)
        || day < 1
        || day > days_in_month(year, month)
        || hour > 23
        || minute > 59
        || second > 59
    {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let seconds =
        days * 86_400 + i64::from(hour) * 3_600 + i64::from(minute) * 60 + i64::from(second);
    u64::try_from(seconds).ok()
}

fn is_leap_year(year: u32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        _ => 28,
    }
}

/// Days since 1970-01-01 → (year, month, day), proleptic Gregorian
/// (Howard Hinnant's civil-from-days algorithm).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let z = days_since_epoch + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * month_prime + 2) / 5 + 1) as u32;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    } as u32;
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

/// (year, month, day) → days since 1970-01-01 (Hinnant's days-from-civil).
fn days_from_civil(year: u32, month: u32, day: u32) -> i64 {
    let mut year = i64::from(year);
    if month <= 2 {
        year -= 1;
    }
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_prime = if month > 2 { month - 3 } else { month + 9 };
    let day_of_year = (153 * i64::from(month_prime) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_format_known_epochs_and_calendar_edges() {
        assert_eq!(format_timestamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_timestamp(86_399), "1970-01-01T23:59:59Z");
        assert_eq!(format_timestamp(86_400), "1970-01-02T00:00:00Z");
        // 2000 is a leap year (divisible by 400): Feb 29 exists.
        assert_eq!(format_timestamp(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_timestamp(951_868_799), "2000-02-29T23:59:59Z");
        assert_eq!(format_timestamp(951_868_800), "2000-03-01T00:00:00Z");
        // 2024 leap day and the day after it.
        assert_eq!(format_timestamp(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(format_timestamp(1_709_251_200), "2024-03-01T00:00:00Z");
        assert_eq!(format_timestamp(978_307_200), "2001-01-01T00:00:00Z");
        // 2100 is not a leap year, but its Jan 1 epoch is independent of that.
        assert_eq!(format_timestamp(4_102_444_800), "2100-01-01T00:00:00Z");
    }

    #[test]
    fn timestamps_parse_back_and_reject_impossible_instants() {
        for (epoch, text) in [
            (0u64, "1970-01-01T00:00:00Z"),
            (951_782_400, "2000-02-29T00:00:00Z"),
            (1_709_209_815, "2024-02-29T12:30:15Z"),
            (978_307_200, "2001-01-01T00:00:00Z"),
        ] {
            assert_eq!(parse_timestamp(text), Some(epoch), "{text}");
            assert_eq!(format_timestamp(epoch), text, "{epoch}");
        }
        // A fractional part is accepted and does not change the second.
        assert_eq!(
            parse_timestamp("2024-02-29T00:00:00.250Z"),
            Some(1_709_164_800)
        );
        for invalid in [
            "2023-02-29T00:00:00Z",      // 2023 is not a leap year
            "2100-02-29T00:00:00Z",      // 2100 is not a leap year (century rule)
            "2024-13-01T00:00:00Z",      // month 13
            "2024-00-10T00:00:00Z",      // month 0
            "2024-04-31T00:00:00Z",      // April has 30 days
            "2024-01-00T00:00:00Z",      // day 0
            "2024-01-01T24:00:00Z",      // hour 24
            "2024-01-01T00:60:00Z",      // minute 60
            "2024-01-01T00:00:60Z",      // second 60
            "2024-01-01 00:00:00Z",      // space, not T
            "2024-01-01T00:00:00",       // missing Z
            "2024-01-01T00:00:00+00:00", // offset form is not the stored form
            "2024-01-01T00:00:00.Z",     // empty fraction
            "2024-1-01T00:00:00Z",       // unpadded month
            "not-a-timestamp",
            "",
        ] {
            assert_eq!(parse_timestamp(invalid), None, "{invalid:?}");
        }
    }
}
