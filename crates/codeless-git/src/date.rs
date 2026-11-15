//! Git's dates: the zone git prints, and the civil date of an epoch
//! second in it. No `time` or `chrono`: a few lines of calendar
//! arithmetic are all `git blame`'s `YYYY-MM-DD` needs.

/// The minutes east of UTC that a `±HHMM` zone, as git prints it
/// (`+0100`, `-0530`), stands for; `None` when `zone` is not of that
/// form.
pub fn parse_zone(_zone: &str) -> Option<i32> {
    todo!()
}

/// The year, month (1 to 12) and day (1 to 31) of `epoch` seconds since
/// 1970-01-01T00:00:00Z, on the clock of a zone `zone_minutes` east of
/// UTC.
pub fn civil_date(_epoch: i64, _zone_minutes: i32) -> (i64, u32, u32) {
    todo!()
}

/// The date as `YYYY-MM-DD`, as `git blame` shows it.
pub fn format_date(_epoch: i64, _zone_minutes: i32) -> String {
    todo!()
}
