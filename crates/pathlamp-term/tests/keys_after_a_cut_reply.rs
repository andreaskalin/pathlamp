//! A graphics reply whose end never comes takes the keys typed after it
//! for its own, but not for longer than a moment, however fast they come.

use std::path::Path;
use std::thread::sleep;
use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(20);

/// Sends a cut reply and, `pause` later, keys as a reader types who does
/// not wait for a second; how many of the 20 came.
fn keys_that_come(pause: Duration) -> usize {
    let fixture = Path::new(env!("CARGO_BIN_EXE_pathlamp-term-fixture"));
    let size = Size { cols: 80, rows: 24 };
    let harness = Harness::spawn(fixture, &["keys"], size, Options::default()).unwrap();
    harness.wait_for(|s| s.contains("ready"), TIMEOUT).unwrap();
    harness.send_raw(b"\x1b_Gi=31;O").unwrap();
    sleep(pause);
    for _ in 0..20 {
        harness.send_raw(b"j").unwrap();
        sleep(Duration::from_millis(300));
    }
    let screen = harness.screen().to_string();
    screen.matches("key Char('j')").count()
}

#[test]
fn keys_typed_after_a_cut_graphics_reply_was_given_up_on_come() {
    let came = keys_that_come(Duration::from_millis(1500));
    assert!(came >= 19, "{came} of 20 keys came");
}

/// The first of them come while the end of the reply is waited for: at
/// most five in a second and a half.
#[test]
fn keys_typed_right_after_a_cut_graphics_reply_do_not_keep_it_waiting() {
    let came = keys_that_come(Duration::from_millis(100));
    assert!(came >= 14, "{came} of 20 keys came");
}
