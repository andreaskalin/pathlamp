//! The `lastIndexed` time of `codegraph status --json`: known times
//! at the edges of the calendar, every form that is refused, and a
//! property against a reference that counts days one month at a time.

use codeless_index::codegraph::parse_status;
use proptest::prelude::*;
use serde_json::json;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn parsed(text: &str) -> Result<SystemTime, String> {
    parse_status(&json!({"lastIndexed": text}).to_string())
}

fn after_epoch(seconds: u64, nanos: u32) -> SystemTime {
    UNIX_EPOCH + Duration::new(seconds, nanos)
}

#[test]
fn known_times_are_read_to_the_second() {
    // Values from `date -u -d <time> +%s`.
    for (text, seconds) in [
        ("1970-01-01T00:00:00Z", 0_u64),
        ("1970-01-31T00:00:00Z", 2_592_000),
        ("1970-02-01T00:00:00Z", 2_678_400),
        ("1970-03-01T00:00:00Z", 5_097_600),
        ("1972-02-29T00:00:00Z", 68_169_600),
        ("1972-03-01T00:00:00Z", 68_256_000),
        ("1999-12-31T23:59:59Z", 946_684_799),
        ("2000-02-29T12:34:56Z", 951_827_696),
        ("2000-03-01T00:00:00Z", 951_868_800),
        ("2000-04-30T00:00:00Z", 957_052_800),
        ("2000-12-31T23:59:59Z", 978_307_199),
        ("2023-03-01T00:00:00Z", 1_677_628_800),
        ("2023-05-31T00:00:00Z", 1_685_491_200),
        ("2023-06-30T00:00:00Z", 1_688_083_200),
        ("2023-07-31T00:00:00Z", 1_690_761_600),
        ("2023-08-31T00:00:00Z", 1_693_440_000),
        ("2023-09-30T00:00:00Z", 1_696_032_000),
        ("2023-10-31T00:00:00Z", 1_698_710_400),
        ("2023-11-30T00:00:00Z", 1_701_302_400),
        ("2023-12-01T00:00:00Z", 1_701_388_800),
        ("2024-02-29T00:00:00Z", 1_709_164_800),
        ("2024-03-01T00:00:00Z", 1_709_251_200),
        ("2100-03-01T00:00:00Z", 4_107_542_400),
        ("9999-12-31T23:59:59Z", 253_402_300_799),
    ] {
        assert_eq!(parsed(text), Ok(after_epoch(seconds, 0)), "{text}");
    }
}

#[test]
fn the_longest_day_of_each_month_is_accepted_and_the_next_is_not() {
    for (month, longest) in [
        (1, 31),
        (2, 28),
        (3, 31),
        (4, 30),
        (5, 31),
        (6, 30),
        (7, 31),
        (8, 31),
        (9, 30),
        (10, 31),
        (11, 30),
        (12, 31),
    ] {
        let last = format!("2023-{month:02}-{longest:02}T00:00:00Z");
        let past = format!("2023-{month:02}-{:02}T00:00:00Z", longest + 1);
        assert!(parsed(&last).is_ok(), "{last}");
        assert!(parsed(&past).is_err(), "{past}");
    }
}

#[test]
fn only_a_year_divisible_by_four_and_not_by_a_hundred_or_by_four_hundred_has_a_leap_day() {
    for (year, leap) in [
        (1972, true),
        (2000, true),
        (2024, true),
        (2400, true),
        (1971, false),
        (2023, false),
        (2100, false),
        (2200, false),
        (2300, false),
        (2026, false),
    ] {
        let text = format!("{year}-02-29T00:00:00Z");
        assert_eq!(parsed(&text).is_ok(), leap, "{text}");
        assert!(
            parsed(&format!("{year}-02-28T00:00:00Z")).is_ok(),
            "{year}"
        );
        assert!(
            parsed(&format!("{year}-02-30T00:00:00Z")).is_err(),
            "{year}"
        );
    }
}

#[test]
fn a_month_or_day_off_the_calendar_is_refused() {
    for text in [
        "2023-00-10T00:00:00Z",
        "2023-13-10T00:00:00Z",
        "2023-99-10T00:00:00Z",
        "2023-01-00T00:00:00Z",
        "2023-01-32T00:00:00Z",
        "2023-04-31T00:00:00Z",
        "2023-06-31T00:00:00Z",
        "2023-09-31T00:00:00Z",
        "2023-11-31T00:00:00Z",
    ] {
        assert!(parsed(text).is_err(), "{text}");
    }
}

#[test]
fn a_time_before_the_epoch_is_refused() {
    for text in [
        "1969-12-31T23:59:59Z",
        "1969-01-01T00:00:00Z",
        "1900-01-01T00:00:00Z",
        "0000-01-01T00:00:00Z",
    ] {
        assert!(parsed(text).is_err(), "{text}");
    }
}

#[test]
fn the_clock_edges_are_in_and_the_next_value_is_out() {
    assert_eq!(
        parsed("2020-06-15T23:59:59Z"),
        Ok(after_epoch(1_592_265_599, 0))
    );
    assert_eq!(
        parsed("2020-06-15T00:00:00Z"),
        Ok(after_epoch(1_592_179_200, 0))
    );
    for text in [
        "2020-06-15T24:00:00Z",
        "2020-06-15T99:00:00Z",
        "2020-06-15T00:60:00Z",
        "2020-06-15T00:99:00Z",
        "2020-06-15T00:00:60Z",
        "2020-06-15T00:00:99Z",
    ] {
        assert!(parsed(text).is_err(), "{text}");
    }
    // Each field counts: one hour, one minute, one second.
    let base = parsed("2020-06-15T00:00:00Z").unwrap();
    assert_eq!(
        parsed("2020-06-15T01:00:00Z").unwrap(),
        base + Duration::from_secs(3600)
    );
    assert_eq!(
        parsed("2020-06-15T00:01:00Z").unwrap(),
        base + Duration::from_secs(60)
    );
    assert_eq!(
        parsed("2020-06-15T00:00:01Z").unwrap(),
        base + Duration::from_secs(1)
    );
}

#[test]
fn a_form_other_than_the_programs_is_refused() {
    for text in [
        "",
        "2020-06-15",
        "2020-06-15T10:20:30",
        "2020-06-15T10:20:30z",
        "2020-06-15 10:20:30Z",
        "2020-06-15t10:20:30Z",
        "2020-06-15T10:20:30+00:00",
        "Z",
        "T",
        "TZ",
        "20-06-15T10:20:30Z",
        "2020-6-15T10:20:30Z",
        "2020-06-5T10:20:30Z",
        "02020-06-15T10:20:30Z",
        "2020-006-15T10:20:30Z",
        "2020-06-15T1:20:30Z",
        "2020-06-15T10:2:30Z",
        "2020-06-15T10:20:3Z",
        "2020-06-15T010:20:30Z",
        "2020-06-15T10:20Z",
        "2020-06-15T10Z",
        "2020-06T10:20:30Z",
        "2020T10:20:30Z",
        "2020-06-15-01T10:20:30Z",
        "2020-06-15T10:20:30:40Z",
        "20x0-06-15T10:20:30Z",
        "2020-0a-15T10:20:30Z",
        "2020-06-1xT10:20:30Z",
        "2020-06-15T1x:20:30Z",
        "2020-06-15T10:2x:30Z",
        "2020-06-15T10:20:3xZ",
        "+020-06-15T10:20:30Z",
        "2020--6-15T10:20:30Z",
        "2020-06-15T10:20:30ZZ",
        "2020-06-15T10:20:30Z ",
        " 2020-06-15T10:20:30Z",
    ] {
        assert!(parsed(text).is_err(), "{text:?}");
    }
}

#[test]
fn a_fraction_is_nanoseconds_cut_at_nine_digits_and_padded() {
    let second = 1_592_216_430; // 2020-06-15T10:20:30
    for (text, nanos) in [
        ("2020-06-15T10:20:30.5Z", 500_000_000_u32),
        ("2020-06-15T10:20:30.012Z", 12_000_000),
        ("2020-06-15T10:20:30.000000001Z", 1),
        ("2020-06-15T10:20:30.123456789Z", 123_456_789),
        ("2020-06-15T10:20:30.1234567891Z", 123_456_789),
        ("2020-06-15T10:20:30.999999999999Z", 999_999_999),
        ("2020-06-15T10:20:30.0Z", 0),
    ] {
        assert_eq!(parsed(text), Ok(after_epoch(second, nanos)), "{text}");
    }
    for text in [
        "2020-06-15T10:20:30.Z",
        "2020-06-15T10:20:30.xZ",
        "2020-06-15T10:20:30.5xZ",
        "2020-06-15T10:20:30.x5Z",
        "2020-06-15T10:20:30.-5Z",
        "2020-06-15T10:20:30.5.5Z",
    ] {
        assert!(parsed(text).is_err(), "{text:?}");
    }
}

/// Days from 1970-01-01 to the first of `month` of `year`, counted by
/// walking the calendar one month at a time (no closed formula).
fn days_by_walking(year: u64, month: u64, day: u64) -> Option<u64> {
    let leap = |y: u64| (y % 400 == 0) || (y % 4 == 0 && y % 100 != 0);
    let length = |y: u64, m: u64| -> u64 {
        match m {
            2 if leap(y) => 29,
            2 => 28,
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    };
    if day > length(year, month) {
        return None;
    }
    let (mut y, mut m, mut days) = (1970, 1, 0);
    while (y, m) != (year, month) {
        days += length(y, m);
        m += 1;
        if m == 13 {
            m = 1;
            y += 1;
        }
    }
    Some(days + day - 1)
}

proptest! {
    #[test]
    fn any_valid_time_from_1970_to_9999_is_read_as_walked_days_plus_the_clock(
        year in 1970_u64..=9999,
        month in 1_u64..=12,
        day in 1_u64..=31,
        hour in 0_u64..24,
        minute in 0_u64..60,
        second in 0_u64..60,
        fraction in proptest::option::of("[0-9]{1,12}"),
    ) {
        let mut text = format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}");
        let mut nanos = 0_u32;
        if let Some(digits) = &fraction {
            text.push('.');
            text.push_str(digits);
            let mut nine: String = digits.chars().take(9).collect();
            while nine.len() < 9 {
                nine.push('0');
            }
            nanos = nine.parse().unwrap();
        }
        text.push('Z');
        match days_by_walking(year, month, day) {
            Some(days) => prop_assert_eq!(
                parsed(&text),
                Ok(after_epoch(days * 86_400 + hour * 3600 + minute * 60 + second, nanos)),
                "{}", text
            ),
            None => prop_assert!(parsed(&text).is_err(), "{}", text),
        }
    }

    #[test]
    fn a_time_before_1970_is_always_refused(
        year in 0_u64..1970,
        month in 1_u64..=12,
        day in 1_u64..=28,
    ) {
        let text = format!("{year:04}-{month:02}-{day:02}T00:00:00Z");
        prop_assert!(parsed(&text).is_err(), "{}", text);
    }
}
