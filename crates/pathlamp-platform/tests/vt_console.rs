//! A Unix has no console to speak of: what a terminal can do is in the
//! environment.
#![cfg(unix)]

#[test]
fn a_unix_has_no_console() {
    assert!(!pathlamp_platform::tty::vt_console());
}
