//! The marks the library draws small, since those are of one width
//! everywhere, are drawn large enough to be seen: arrows, the ends of
//! class relations and the diamonds that are nodes.

mod common;

use common::marks::{MARKED, MARKS, is_small, marks};
use common::{DIAGRAMS, drawn, texts};
use pathlamp_draw::{Glyphs, Role, TextDrawing};

fn unicode(source: &str) -> TextDrawing {
    drawn(source, 80, Glyphs::Unicode)
}

/// The marks of the diagram in [`MARKED`] called `name`.
fn marks_of(name: &str) -> Vec<(char, Role)> {
    let (_, source) = MARKED.iter().find(|(n, _)| *n == name).unwrap();
    marks(&unicode(source))
}

fn all(marks: &str, role: Role) -> Vec<(char, Role)> {
    marks.chars().map(|c| (c, role)).collect()
}

/// A drawing as its characters with their roles.
fn characters(drawing: &TextDrawing) -> Vec<Vec<(char, Role)>> {
    let row = |row: &Vec<pathlamp_draw::Run>| {
        row.iter()
            .flat_map(|run| run.text.chars().map(|c| (c, run.role)))
            .collect()
    };
    drawing.rows.iter().map(row).collect()
}

#[test]
fn an_arrow_is_large_in_each_direction() {
    for (name, mark) in [("up", "▲"), ("right", "▶"), ("down", "▼"), ("left", "◀")] {
        assert_eq!(marks_of(name), all(mark, Role::Edge), "{name}");
    }
    assert_eq!(
        texts(&unicode("flowchart LR\n  a[A] --> b[B]")),
        ["┌───┐      ┌───┐", "│ A ├─────▶│ B │", "└───┘      └───┘"]
    );
}

/// There, back, to itself, and both ways at once.
#[test]
fn the_arrow_of_a_message_is_large() {
    assert_eq!(marks_of("messages"), all("▶◀◀◀▶", Role::Edge));
}

#[test]
fn inheritance_is_a_large_hollow_triangle_in_each_direction() {
    for (name, mark) in [
        ("inherits up", "△"),
        ("inherits right", "▷"),
        ("inherits down", "▽"),
        ("inherits left", "◁"),
    ] {
        assert_eq!(marks_of(name), all(mark, Role::Edge), "{name}");
    }
}

#[test]
fn composition_and_aggregation_are_large_diamonds() {
    for direction in ["TB", "LR", "BT", "RL"] {
        for (relation, mark) in [("*--", "◆"), ("o--", "◇")] {
            let source = format!("classDiagram\n  direction {direction}\n  A {relation} B\n");
            let found = marks(&unicode(&source));
            assert_eq!(found, all(mark, Role::Edge), "{source}");
        }
    }
}

/// Marks the library draws as a node, or on the outline of one: not each
/// is the end of a line.
#[test]
fn a_mark_that_is_a_node_or_on_one_is_large() {
    let nodes = |name: &str| -> String {
        let of_nodes = marks_of(name).into_iter().filter(|m| m.1 == Role::Node);
        of_nodes.map(|m| m.0).collect()
    };
    assert_eq!(nodes("choice"), "◆");
    assert_eq!(nodes("commits"), "◆");
    // A plain milestone, one done, one under way and a critical one.
    assert_eq!(nodes("milestones"), "◆◆◆◆");
    let mut block_arrows: Vec<char> = nodes("block arrows").chars().collect();
    block_arrows.sort_unstable();
    assert_eq!(block_arrows, ['△', '▷', '▽', '◁']);
}

/// Each mark stands where ASCII has the one of the same direction, and
/// none of the small ones is anywhere.
#[test]
fn no_small_mark_is_left_in_a_drawing_of_any_type() {
    for (name, source) in DIAGRAMS.iter().chain(&MARKED) {
        for width in [40, 80, 120] {
            let Ok(drawing) = pathlamp_draw::mermaid_text(source, width, Glyphs::Unicode) else {
                assert!(width < 80, "{name} is not drawn at {width}");
                continue;
            };
            let picture = texts(&drawing).join("\n");
            assert!(!picture.contains(is_small), "{name} at {width}\n{picture}");
            // A selector would make some of them emoji, two cells wide.
            assert!(!picture.contains('\u{fe0f}'), "{name}\n{picture}");
            let ascii = characters(&drawn(source, width, Glyphs::Ascii));
            let ours = characters(&drawing);
            for (ours, ascii) in ours.iter().flatten().zip(ascii.iter().flatten()) {
                if let Some(mark) = MARKS.iter().find(|mark| mark.1 == ours.0) {
                    assert!(mark.2.contains(ascii.0), "{ours:?}, {ascii:?}\n{picture}");
                }
            }
        }
    }
}
