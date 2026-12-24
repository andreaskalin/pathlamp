//! Raw mode is the terminal's also where standard input is a document,
//! as in `cat x | pathlamp`: the keys come at once and unechoed, and the
//! terminal is as before in the end. The program in the terminal is the
//! fixture's `keys-beside-a-document` step. On a Windows console
//! `console_input.rs` does the same.
#![cfg(unix)]

use std::time::Duration;

use pathlamp_ptytest::{Harness, Options, Size};

const TIMEOUT: Duration = Duration::from_secs(10);

const SIZE: Size = Size { cols: 80, rows: 24 };

#[test]
fn the_terminal_goes_raw_and_back_beside_a_document_on_standard_input() {
    let harness = Harness::spawn(
        env!("CARGO_BIN_EXE_pathlamp-term-fixture"),
        &["keys-beside-a-document"],
        SIZE,
        Options::default(),
    )
    .unwrap();
    let seen = |text: &str| {
        let screen = harness
            .wait_for(
                |screen| screen.contains(text) || screen.contains("fixture:"),
                TIMEOUT,
            )
            .unwrap();
        assert!(screen.contains(text), "no `{text}`:\n{screen}");
    };
    seen("ready");
    assert!(harness.modes().unwrap().raw);
    // No Enter after it: a cooked terminal would keep it.
    harness.send_keys("a").unwrap();
    seen("key Char('a')");
    harness.send_keys("q").unwrap();
    let status = harness.wait_exit(TIMEOUT).unwrap();
    assert!(status.success(), "{status:?}\n{}", harness.screen());
    seen("document \"the document\\n\"");
    assert!(!harness.modes().unwrap().raw, "raw mode was left on");
}
