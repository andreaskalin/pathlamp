//! The `timeout` format: an integer and a unit (`ms`, `s`, `m`), no
//! spaces, and above zero.

use std::time::Duration;

use pathlamp_ext::parse_duration;

#[test]
fn an_integer_and_a_unit_is_that_long() {
    assert_eq!(parse_duration("200ms"), Ok(Duration::from_millis(200)));
    assert_eq!(parse_duration("2s"), Ok(Duration::from_secs(2)));
    assert_eq!(parse_duration("1m"), Ok(Duration::from_secs(60)));
    assert_eq!(parse_duration("0015s"), Ok(Duration::from_secs(15)));
}

#[test]
fn anything_else_is_refused_with_a_message_naming_the_format() {
    for bad in [
        "", "5", "s", "ms", "2 s", " 2s", "2s ", "2S", "2h", "1.5s", "-1s", "+1s", "2sec", "1m30s",
        "٣s", "0s", "0ms", "0m",
    ] {
        let error = parse_duration(bad).expect_err(bad);
        assert!(error.to_string().contains("ms"), "{bad:?}: {error}");
    }
}

#[test]
fn a_value_too_large_to_count_is_refused_not_wrapped() {
    assert!(parse_duration("99999999999999999999999999s").is_err());
    assert!(parse_duration(&format!("{}m", u64::MAX)).is_err());
}
