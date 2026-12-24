//! A source file's outline on a viewer that paints no colour: the
//! contents pane lists the definitions after the highlighting job the
//! outline started, `view.goto target=heading` steps through them, and
//! the screen is what it was.

mod token_colours_common;

use std::time::{Duration, Instant};

use pathlamp_term::ColorDepth;
use serde_json::{Value, json};
use token_colours_common::{Viewer, caps, viewing_with};

const FIXTURE: &str = include_str!("../../../fixtures/code/symbols.rs");

fn colourless() -> Viewer {
    viewing_with(&[("symbols.rs", FIXTURE)], caps(ColorDepth::None))
}

/// Far beyond what the highlighting job takes, also on a machine that is
/// slow or busy: a test that waits this long waits for ever.
const HANG: Duration = Duration::from_secs(30);

/// The definitions `doc.outline` gives, as `(name, line)`, once the
/// outline is complete; fails after [`HANG`].
fn definitions(viewer: &mut Viewer) -> Vec<(String, u64)> {
    let deadline = Instant::now() + HANG;
    loop {
        let outline = viewer.ok("doc.outline", json!({}));
        if outline["complete"] == true {
            return outline["headings"]
                .as_array()
                .unwrap()
                .iter()
                .map(|h| {
                    (
                        h["text"].as_str().unwrap().to_owned(),
                        h["location"]["pos"]["line"].as_u64().unwrap(),
                    )
                })
                .collect();
        }
        assert!(
            Instant::now() < deadline,
            "the outline of a viewer without colour never completed: {outline}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The pane's names, one per row, in order.
fn pane_names(viewer: &mut Viewer) -> Vec<String> {
    viewer
        .lines()
        .iter()
        .skip(2)
        .take(11)
        .map(|row| row.split('│').next().unwrap_or("").trim_end().to_owned())
        .filter(|row| !row.is_empty())
        .map(|row| {
            let name: String = row.chars().skip(1).collect();
            let name = name.trim();
            // The fold glyph of an entry with entries below it.
            ["▼ ", "▶ "]
                .iter()
                .find_map(|glyph| name.strip_prefix(glyph))
                .unwrap_or(name)
                .to_owned()
        })
        .collect()
}

fn line(viewer: &mut Viewer) -> u64 {
    viewer.ok("view.cursor", json!({}))["line"]
        .as_u64()
        .unwrap()
}

fn next_heading(viewer: &mut Viewer) -> Result<Value, Value> {
    viewer.dispatch(
        "view.goto",
        json!({"target": "heading", "direction": "next"}),
    )
}

#[test]
fn on_a_viewer_without_colour_the_pane_lists_the_definitions_after_the_job() {
    let mut viewer = colourless();
    viewer.ok("pane.open", json!({"name": "toc"}));
    let defined = definitions(&mut viewer);
    // Tree-sitter's query has no constants and no trait signatures, and
    // has the `impl` block (code 5).
    let source = viewer.ok("sym.outline", json!({}))["source"].clone();
    assert_eq!(defined.len(), if source == "tree-sitter" { 11 } else { 12 });
    let shown = pane_names(&mut viewer);
    let expected: Vec<String> = defined.iter().map(|(name, _)| name.clone()).collect();
    let n = shown.len().min(expected.len());
    assert!(n >= 4, "the pane lists definitions: {shown:?}");
    assert_eq!(shown[..n], expected[..n]);
}

#[test]
fn on_a_viewer_without_colour_heading_motion_steps_through_the_definitions() {
    let mut viewer = colourless();
    let defined = definitions(&mut viewer);
    assert!(defined.len() >= 3);
    viewer.ok(
        "view.goto",
        json!({"target": "line", "value": defined[0].1}),
    );
    next_heading(&mut viewer).unwrap();
    assert_eq!(line(&mut viewer), defined[1].1);
    next_heading(&mut viewer).unwrap();
    assert_eq!(line(&mut viewer), defined[2].1);
}

#[test]
fn the_job_the_outline_started_changes_neither_the_text_nor_a_style_of_the_screen() {
    let mut viewer = colourless();
    let text = viewer.lines();
    let styles = viewer.grid();
    definitions(&mut viewer);
    assert_eq!(viewer.lines(), text);
    assert_eq!(viewer.grid(), styles);
}
