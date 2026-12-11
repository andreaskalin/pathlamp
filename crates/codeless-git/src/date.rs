//! Git's dates: the zone git prints, and the civil date of an epoch
//! second in it. No `time` or `chrono`: a few lines of calendar
//! arithmetic are all `git blame`'s `YYYY-MM-DD` needs.

/// The minutes east of UTC that a `±HHMM` zone, as git prints it
/// (`+0100`, `-0530`), stands for; `None` when `zone` is not of that
/// form.
pub fn parse_zone(zone: &str) -> Option<i32> {
    let b = zone.as_bytes();
    if b.len() != 5 || !matches!(b[0], b'+' | b'-') || !b[1..].iter().all(u8::is_ascii_digit) {
        return None;
    }
    let digit = |i: usize| i32::from(b[i] - b'0');
    let (hours, minutes) = (digit(1) * 10 + digit(2), digit(3) * 10 + digit(4));
    if minutes > 59 {
        return None;
    }
    let total = hours * 60 + minutes;
    Some(if b[0] == b'-' { -total } else { total })
}

/// The year, month (1 to 12) and day (1 to 31) of `epoch` seconds since
/// 1970-01-01T00:00:00Z, on the clock of a zone `zone_minutes` east of
/// UTC.
pub fn civil_date(epoch: i64, zone_minutes: i32) -> (i64, u32, u32) {
    let days = epoch
        .saturating_add(i64::from(zone_minutes) * 60)
        .div_euclid(86_400);
    // Howard Hinnant's `civil_from_days`.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The date as `YYYY-MM-DD`, as `git blame` shows it.
pub fn format_date(epoch: i64, zone_minutes: i32) -> String {
    let (y, m, d) = civil_date(epoch, zone_minutes);
    format!("{y:04}-{m:02}-{d:02}")
}

/// The date and time as `YYYY-MM-DD HH:MM`, on the clock of a zone
/// `zone_minutes` east of UTC.
pub fn format_date_time(epoch: i64, zone_minutes: i32) -> String {
    let minute_of_day = epoch
        .saturating_add(i64::from(zone_minutes) * 60)
        .rem_euclid(86_400)
        / 60;
    format!(
        "{} {:02}:{:02}",
        format_date(epoch, zone_minutes),
        minute_of_day / 60,
        minute_of_day % 60
    )
}
