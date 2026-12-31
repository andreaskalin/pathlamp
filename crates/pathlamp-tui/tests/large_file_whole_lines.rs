//! A selection `sel.set mode=line` made, as a triple click does, above a
//! diagram in a quote of a large markdown file, over the exchange of the
//! file's plain text for the parsed document, which draws the diagram
//! (release 5, send-takes-whole-lines and large-file-parsed-beside-the-loop).

mod large_file_common;

use large_file_common::*;
use pathlamp_layout::Glyphs;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};
use tempfile::TempDir;

const TOP: &str = "above\n\n> ```mermaid\n> flowchart TD\n>     a[Alpha] --> b[Beta]\n> ```\n\n";

/// A viewer that shows the plain text of [`TOP`] and a large file after it.
fn plain() -> (EventLoop, Held, TempDir) {
    let (tmp, path) = project("big.md", &format!("{TOP}{}", markdown()));
    let (view, held) = held(&path, WIDE, Glyphs::Unicode);
    (view, held, tmp)
}

/// The parsed document is there, its diagram drawn.
#[track_caller]
fn exchange(view: &mut EventLoop, held: &Held) {
    release(view, held);
    quiet(view);
    let shown = rows(view);
    assert!(
        shown.iter().any(|row| row.contains("┌ mermaid")),
        "no drawing: {shown:#?}"
    );
}

fn range(view: &mut EventLoop) -> Value {
    ok(view, "sel.get", json!({}))["range"].clone()
}

/// Marks `above` as a triple click on it does.
fn clicked(view: &mut EventLoop) {
    let range = json!({ "start": { "offset": 0 }, "end": { "offset": 5 } });
    ok(view, "sel.set", json!({ "range": range, "mode": "line" }));
}

/// The free end to the diagram's first line within the fences: the row the
/// cursor is on begins with that character when the diagram is drawn too.
fn onto_the_diagram(view: &mut EventLoop) {
    ok(view, "view.cursor", json!({ "line": 4 }));
}

#[test]
fn a_moved_selection_takes_the_drawing_s_whole_lines_as_one_made_by_v_does() {
    let (mut view, held, _tmp) = plain();
    ok(&mut view, "sel.start", json!({ "mode": "line" }));
    onto_the_diagram(&mut view);
    exchange(&mut view, &held);
    let by_v = range(&mut view);

    let (mut view, held, _tmp) = plain();
    clicked(&mut view);
    onto_the_diagram(&mut view);
    exchange(&mut view, &held);
    assert_eq!(range(&mut view), by_v);
}

/// What was marked as given stays so: only the drawing widens it, were it
/// part of it.
#[test]
fn a_selection_not_moved_stays_as_given() {
    let (mut view, held, _tmp) = plain();
    clicked(&mut view);
    let given = range(&mut view);
    exchange(&mut view, &held);
    assert_eq!(range(&mut view), given);

    // Given within the diagram: the whole block, not the quote's mark
    // before it nor the line end after it.
    let (mut view, held, _tmp) = plain();
    let at = TOP.find("Alpha").unwrap();
    let part = json!({ "start": { "offset": at }, "end": { "offset": at + 5 } });
    ok(
        &mut view,
        "sel.set",
        json!({ "range": part, "mode": "line" }),
    );
    exchange(&mut view, &held);
    let block = (TOP.find("```").unwrap(), TOP.rfind("```").unwrap() + 3);
    let got = range(&mut view);
    let got = (&got["start"]["offset"], &got["end"]["offset"]);
    assert_eq!(got, (&json!(block.0), &json!(block.1)));
}
