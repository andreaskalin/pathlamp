//! `date`: git's zone and the civil date of an epoch second.

use pathlamp_git::date::{civil_date, format_date, format_date_time, parse_zone};
use proptest::prelude::*;

/// Days since 1970-01-01 of a civil date (Howard Hinnant's
/// `days_from_civil`), the reference the epoch's date must round-trip
/// through.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[test]
fn the_epoch_is_the_first_of_january_1970() {
    assert_eq!(civil_date(0, 0), (1970, 1, 1));
    assert_eq!(format_date(0, 0), "1970-01-01");
}

#[test]
fn the_year_2038_problem_day() {
    assert_eq!(format_date(2_147_483_647, 0), "2038-01-19");
}

#[test]
fn a_leap_day_and_the_end_of_a_year() {
    assert_eq!(format_date(1_709_164_800, 0), "2024-02-29");
    assert_eq!(format_date(1_704_067_199, 0), "2023-12-31");
}

#[test]
fn the_zone_moves_the_date_across_midnight() {
    // 2022-12-31T23:59:59 +0900 is 14:59:59 UTC.
    assert_eq!(format_date(1_672_498_799, 540), "2022-12-31");
    assert_eq!(format_date(1_672_498_799, 0), "2022-12-31");
    assert_eq!(format_date(1_672_498_799, 540 + 60), "2023-01-01");
    assert_eq!(format_date(0, -1), "1969-12-31");
}

#[test]
fn century_and_four_century_years_are_leap_only_every_400_years() {
    // 1900 and 2100 have no 29 February; 1600, 2000 and 2400 have one.
    for (epoch, date) in [
        (-2_203_977_600, "1900-02-28"),
        (-2_203_891_200, "1900-03-01"),
        (-2_208_988_800, "1900-01-01"),
        (951_782_400, "2000-02-29"),
        (951_868_800, "2000-03-01"),
        (978_220_800, "2000-12-31"),
        (4_107_456_000, "2100-02-28"),
        (4_107_542_400, "2100-03-01"),
        (-11_670_998_400, "1600-02-29"),
        (13_574_563_200, "2400-02-29"),
    ] {
        assert_eq!(format_date(epoch, 0), date, "{epoch}");
    }
}

#[test]
fn dates_before_1970_count_back_from_the_epoch() {
    assert_eq!(civil_date(-1, 0), (1969, 12, 31));
    assert_eq!(civil_date(-86_400, 0), (1969, 12, 31));
    assert_eq!(civil_date(-86_401, 0), (1969, 12, 30));
    assert_eq!(civil_date(-310_521_600, 0), (1960, 2, 29));
}

#[test]
fn a_zone_s_hours_weigh_60_minutes_each_and_its_minutes_one() {
    assert_eq!(parse_zone("+0130"), Some(90));
    assert_eq!(parse_zone("-0130"), Some(-90));
    assert_eq!(parse_zone("+0059"), Some(59));
    assert_eq!(parse_zone("-0059"), Some(-59));
    assert_eq!(parse_zone("+0100"), Some(60));
    assert_eq!(parse_zone("+1400"), Some(840));
    assert_eq!(parse_zone("+0060"), None);
    assert_eq!(parse_zone("+0159"), Some(119));
}

#[test]
fn zones_as_git_prints_them() {
    assert_eq!(parse_zone("+0100"), Some(60));
    assert_eq!(parse_zone("-0530"), Some(-330));
    assert_eq!(parse_zone("+0000"), Some(0));
    assert_eq!(parse_zone("-0000"), Some(0));
}

#[test]
fn zones_that_git_does_not_print_are_none() {
    for bad in [
        "", "0100", "+100", "+01000", "+01:00", "+0160", "+ab00", "Z",
    ] {
        assert_eq!(parse_zone(bad), None, "{bad:?}");
    }
}

#[test]
fn the_time_is_the_clock_of_the_zone() {
    assert_eq!(format_date_time(0, 0), "1970-01-01 00:00");
    assert_eq!(format_date_time(1_700_000_100, 0), "2023-11-14 22:15");
    assert_eq!(format_date_time(1_700_000_100, 60), "2023-11-14 23:15");
    assert_eq!(format_date_time(1_700_000_100, 150), "2023-11-15 00:45");
    assert_eq!(format_date_time(1_700_000_100, -300), "2023-11-14 17:15");
    assert_eq!(format_date_time(59, 0), "1970-01-01 00:00");
}

proptest! {
    #[test]
    fn the_date_time_starts_with_the_date_and_has_a_valid_clock(
        epoch in -62_000_000_000i64..253_000_000_000i64,
        zone in -14 * 60..=14 * 60i32,
    ) {
        let s = format_date_time(epoch, zone);
        prop_assert_eq!(&s[..10], format_date(epoch, zone));
        let b = s.as_bytes();
        prop_assert_eq!(b.len(), 16);
        prop_assert_eq!(b[10], b' ');
        prop_assert_eq!(b[13], b':');
        let (h, m): (u32, u32) = (s[11..13].parse().unwrap(), s[14..16].parse().unwrap());
        prop_assert!(h < 24 && m < 60);
    }

    #[test]
    fn the_date_agrees_with_the_reference(
        epoch in -62_000_000_000i64..253_000_000_000i64,
        zone in -14 * 60..=14 * 60i32,
    ) {
        let (y, m, d) = civil_date(epoch, zone);
        prop_assert!((1..=12).contains(&m));
        prop_assert!((1..=31).contains(&d));
        let local = epoch + i64::from(zone) * 60;
        let day = days_from_civil(y, i64::from(m), i64::from(d));
        prop_assert!(day * 86_400 <= local && local < (day + 1) * 86_400);
    }

    #[test]
    fn the_formatted_date_has_the_shape(epoch in 0i64..253_000_000_000i64, zone in -14 * 60..=14 * 60i32) {
        let s = format_date(epoch, zone);
        let b = s.as_bytes();
        prop_assert_eq!(b.len(), 10);
        prop_assert!(b[4] == b'-' && b[7] == b'-');
    }
}
