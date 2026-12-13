//! A viewer that paints colour keeps one highlighting job for a
//! document, whatever the outline asks.

mod token_colours_common;

use std::time::{Duration, Instant};

use serde_json::json;
use token_colours_common::viewing;

const FIXTURE: &str = include_str!("../../../fixtures/code/symbols.rs");

#[test]
fn with_colour_on_one_opened_document_has_one_highlighting_job_that_ends_done() {
    let mut viewer = viewing(&[("symbols.rs", FIXTURE)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    viewer.settle();
    let deadline = Instant::now() + Duration::from_secs(60);
    while viewer.ok("doc.outline", json!({}))["complete"] != true {
        assert!(Instant::now() < deadline, "the outline never completed");
        std::thread::sleep(Duration::from_millis(5));
    }
    viewer.settle();
    let done = viewer
        .jobs()
        .iter()
        .filter(|job| job["state"] == "done")
        .count();
    assert_eq!(done, 1, "{:?}", viewer.jobs());
}
