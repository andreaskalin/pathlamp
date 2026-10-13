//! A viewer starts one highlighting job for a source document it
//! shows: its own with colour on, the outline's with colour off. No
//! job is started only to be cancelled by the next.

mod token_colours_common;

use codeless_term::ColorDepth;
use serde_json::json;
use token_colours_common::{Viewer, caps, viewing, viewing_with};

const FIXTURE: &str = include_str!("../../../fixtures/code/symbols.rs");
const OTHER: &str = "fn one() {}\n\nfn two() {}\n";

/// The states of the highlighting jobs, in the order they were started,
/// once none runs.
fn states(viewer: &mut Viewer) -> Vec<String> {
    viewer.settle();
    viewer
        .jobs()
        .iter()
        .map(|job| job["state"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn with_colour_on_an_opened_source_document_has_one_job_and_none_cancelled() {
    let mut viewer = viewing(&[("symbols.rs", FIXTURE)]);
    assert_eq!(states(&mut viewer), ["done"]);
    assert_eq!(viewer.ok("doc.outline", json!({}))["complete"], true);
}

#[test]
fn with_colour_on_a_second_source_document_adds_one_job_and_none_cancelled() {
    let mut viewer = viewing(&[("symbols.rs", FIXTURE), ("other.rs", OTHER)]);
    assert_eq!(states(&mut viewer), ["done"]);
    let other = viewer.path("other.rs");
    viewer.ok("doc.open", json!({"path": other}));
    assert_eq!(states(&mut viewer), ["done", "done"]);
    let outline = viewer.ok("doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 2);
}

#[test]
fn with_colour_on_the_pane_of_a_second_source_document_lists_its_definitions() {
    let mut viewer = viewing(&[("symbols.rs", FIXTURE), ("other.rs", OTHER)]);
    viewer.ok("pane.open", json!({"name": "toc"}));
    let other = viewer.path("other.rs");
    viewer.ok("doc.open", json!({"path": other}));
    states(&mut viewer);
    let lines = viewer.lines();
    assert!(
        lines[2].contains("one") && lines[3].contains("two"),
        "{lines:#?}"
    );
}

#[test]
fn with_colour_off_an_opened_source_document_has_one_job_and_it_is_done() {
    let mut viewer = viewing_with(&[("symbols.rs", FIXTURE)], caps(ColorDepth::None));
    assert_eq!(states(&mut viewer), ["done"]);
    assert_eq!(viewer.ok("doc.outline", json!({}))["complete"], true);
}
