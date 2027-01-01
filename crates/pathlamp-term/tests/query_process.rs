//! The process's own capabilities, which `term.caps` answers with. One
//! test only: they are global.

use pathlamp_term::query::{self, QueryState};
use pathlamp_term::{Overrides, detect};

#[test]
fn a_session_that_asks_nothing_has_the_detected_capabilities_and_says_so() {
    assert_eq!(query::report(), None, "nothing is set up yet");
    let detected = detect(
        &|name| (name == "TERM").then(|| "xterm-kitty".to_owned()),
        &Overrides::default(),
    );
    let caps = detected.caps.clone();
    query::skip(detected);
    let report = query::report().expect("set up by `skip`");
    assert_eq!(report.query.state, QueryState::Skipped);
    assert_eq!(report.caps, caps);
    assert_eq!(query::deadline(), None, "nothing is waited for");
}
