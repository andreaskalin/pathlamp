//! What changes while diagrams are drawn (markdown 6, mermaid-diagrams):
//! the width, the file, the option `view.draw`, the document shown. A
//! drawing is of one text at one width, and never shown for another.

mod draw_common;

use draw_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::json;

fn reload(v: &mut Viewer, text: &str) {
    std::fs::write(&v.path, text).unwrap();
    let path = v.path.to_str().unwrap().to_owned();
    ok(&mut v.view, "doc.reload", json!({"path": path}));
}

#[test]
fn a_resize_draws_again_at_the_new_width() {
    let mut v = drawn(&fenced(GANTT));
    assert_eq!(frames(&mut v.view), [frame_of(GANTT, 80)]);
    v.gate.shut();
    resize(&mut v.view, 50, 60);
    let meanwhile = body(&mut v.view);
    assert!(meanwhile[1].starts_with("│ gantt "), "{meanwhile:#?}");
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(GANTT, 50)]);
}

/// As the terminal tells it, which is no command: nothing else is run.
#[test]
fn a_terminal_that_changes_its_width_has_its_diagrams_drawn_again() {
    let mut v = drawn(&fenced(GANTT));
    let (width, height) = (50, 60);
    let resized = Event::Resize(Size { width, height });
    v.view.sender().send(resized).unwrap();
    v.view.turn().unwrap();
    assert_eq!(peek(&mut v.view, "").0, 2, "asked for in the same turn");
    let last = frame_of(GANTT, 50);
    // The axis: another at this width than at 80.
    turn_until_shown(&mut v.view, &last[last.len() - 2]);
    assert_eq!(frames(&mut v.view), [last]);
}

/// While a window is dragged: one drawing is under way, and when it is
/// done only the last width is drawn.
#[test]
fn of_several_fast_resizes_only_the_last_is_drawn() {
    let mut v = held(&fenced(GANTT));
    assert_eq!(drawings(&mut v.view).len(), 1);
    for width in [75, 70, 65, 60] {
        resize(&mut v.view, width, 60);
        assert!(running(&mut v.view) <= 1, "{:?}", drawings(&mut v.view));
    }
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(GANTT, 60)]);
    assert_eq!(drawings(&mut v.view).len(), 2, "the first and the last");
}

#[test]
fn a_resize_there_and_back_shows_the_drawing_of_the_width_there_is() {
    let mut v = held(&fenced(GANTT));
    assert_eq!(running(&mut v.view), 1);
    resize(&mut v.view, 60, 60);
    resize(&mut v.view, 80, 60);
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(GANTT, 80)]);
}

/// Whether a drawing of any of the nodes is on the screen: the source
/// has their names in brackets.
fn shows_node(view: &mut EventLoop, name: &str) -> bool {
    body(view)
        .iter()
        .any(|row| row.contains(&format!("│ {name} │")))
}

/// The two diagrams change places, so that the id of each block is the
/// other's: neither the drawing there was nor one still under way is
/// shown for the other's text. What was drawn is shown for its own text
/// at once.
#[test]
fn a_reload_never_shows_a_drawing_of_the_old_text() {
    let ab_cd = format!("{}\ntext\n\n{}", fenced(AB), fenced(CD));
    let cd_ab = format!("{}\ntext\n\n{}", fenced(CD), fenced(AB));
    for drawn_before in [true, false] {
        let mut v = if drawn_before {
            drawn(&ab_cd)
        } else {
            held(&ab_cd)
        };
        assert_eq!(shows_node(&mut v.view, "Alpha"), drawn_before);
        v.gate.shut();
        reload(&mut v, &cd_ab);
        let meanwhile = frames(&mut v.view);
        if drawn_before {
            assert_eq!(meanwhile, [frame_of(CD, 80), frame_of(AB, 80)]);
        } else {
            assert_eq!(meanwhile.len(), 2, "{meanwhile:#?}");
            for (frame, name) in meanwhile.iter().zip(["Gamma", "Alpha"]) {
                assert!(frame[2].contains(&format!("[{name}]")), "{frame:#?}");
            }
        }
        v.gate.open();
        // Whichever drawing comes first, each frame is its own block's.
        while running(&mut v.view) > 0 {
            let shown = frames(&mut v.view);
            let node = |frame: &[String], name: &str| {
                let node = format!("│ {name} │");
                frame.iter().any(|row| row.contains(&node))
            };
            assert!(!node(&shown[0], "Alpha"), "{shown:#?}");
            assert!(!node(&shown[1], "Gamma"), "{shown:#?}");
        }
        settle(&mut v.view);
        assert_eq!(frames(&mut v.view), [frame_of(CD, 80), frame_of(AB, 80)]);
    }
}

/// A file that an agent goes on saving: a diagram that is as it was does
/// not flicker, though its block has another id and place. The one that
/// changed is its source until it is drawn.
#[test]
fn a_reload_keeps_the_drawing_of_a_diagram_that_is_as_it_was() {
    let mut v = drawn(&fenced(AB));
    v.gate.shut();
    for text in ["one\n\n", "one\n\ntwo\n\n", ""] {
        reload(&mut v, &format!("{text}{}", fenced(AB)));
        assert_eq!(frames(&mut v.view), [frame_of(AB, 80)], "{text:?}");
    }
    assert_eq!(drawings(&mut v.view), ["done"], "drawn once");

    reload(&mut v, &format!("{}\ntext\n\n{}", fenced(CD), fenced(AB)));
    let meanwhile = frames(&mut v.view);
    assert!(meanwhile[0][2].contains("[Gamma]"), "{meanwhile:#?}");
    assert_eq!(meanwhile[1], frame_of(AB, 80));
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(CD, 80), frame_of(AB, 80)]);
    assert_eq!(drawings(&mut v.view), ["done", "done"]);
}

/// Saved faster than it is drawn: the drawing under way goes on, and is
/// shown when it comes.
#[test]
fn a_reload_leaves_the_drawing_under_way_of_a_diagram_that_is_as_it_was() {
    let mut v = held(&fenced(AB));
    for text in ["one\n\n", "one\n\ntwo\n\n"] {
        reload(&mut v, &format!("{text}{}", fenced(AB)));
        assert_eq!(drawings(&mut v.view), ["running"], "{text:?}");
    }
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(AB, 80)]);
    assert_eq!(drawings(&mut v.view), ["done"]);
}

#[test]
fn a_diagram_that_is_broken_by_a_reload_is_its_source_and_drawn_when_mended() {
    let broken = "flowchart LR\n  a[Open --> b]]\n  ((c\n";
    let mut v = drawn(&fenced(AB));
    assert!(shows_node(&mut v.view, "Alpha"));
    reload(&mut v, &fenced(broken));
    settle(&mut v.view);
    assert!(frames(&mut v.view)[0][1].starts_with("│ flowchart LR "));
    reload(&mut v, &fenced(CD));
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(CD, 80)]);
}

/// The other document is shown as it is, whatever the job left behind
/// does, and the closed one is drawn when it is opened again.
#[test]
fn a_document_closed_while_its_diagram_is_drawn_leaves_nothing() {
    let mut v = held(&fenced(AB));
    assert_eq!(running(&mut v.view), 1);
    let path = v.path.to_str().unwrap().to_owned();
    let other = v.dir.path().join("other.md");
    ok(&mut v.view, "doc.open", json!({"path": other}));
    ok(&mut v.view, "doc.close", json!({"path": path}));
    let before = body(&mut v.view);
    assert_eq!(running(&mut v.view), 0, "closing cancels the job");
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(body(&mut v.view), before);
    ok(&mut v.view, "doc.open", json!({"path": path}));
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(AB, 80)]);
}

#[test]
fn with_view_draw_false_no_job_starts() {
    let setup = Setup {
        draw: false,
        ..Setup::default()
    };
    let mut v = viewer(&fenced(AB), setup);
    for _ in 0..3 {
        key(&mut v.view, "j");
    }
    resize(&mut v.view, 60, 60);
    assert_eq!(drawings(&mut v.view), [""; 0]);
    assert!(frames(&mut v.view)[0][1].starts_with("│ flowchart TD "));
    // Turned on, the document shown is drawn.
    set_draw(&mut v.view, true);
    settle(&mut v.view);
    assert_eq!(frames(&mut v.view), [frame_of(AB, 60)]);
}

/// The place is kept, as over every option that changes the layout, and
/// turning the option back brings back the same screen.
#[test]
fn view_draw_changes_the_document_shown_there_and_back() {
    let paragraphs: String = (0..60).map(|n| format!("paragraph {n}\n\n")).collect();
    let text = format!("{paragraphs}{}\n{paragraphs}", fenced(AB));
    let mut v = drawn(&text);
    // The first paragraph under the diagram, which stands above it.
    ok(&mut v.view, "view.cursor", json!({"line": 126}));
    settle(&mut v.view);
    let with = screen(&mut v.view);
    assert!(shows_node(&mut v.view, "Alpha"), "{with:#?}");
    let row = |view: &mut EventLoop| {
        let at = ok(view, "view.cursor", json!({}));
        at["index"].as_u64().unwrap() - top(view)
    };
    let at = (cursor(&mut v.view), row(&mut v.view));
    set_draw(&mut v.view, false);
    let without = screen(&mut v.view);
    assert!(without.iter().any(|r| r.contains("a[Alpha] --> b[Beta]")));
    assert_eq!((cursor(&mut v.view), row(&mut v.view)), at);
    set_draw(&mut v.view, true);
    settle(&mut v.view);
    assert_eq!(screen(&mut v.view), with);
}

#[test]
fn a_drawing_that_comes_after_view_draw_went_false_is_not_shown() {
    let text = fenced(AB);
    let mut v = held(&text);
    assert_eq!(running(&mut v.view), 1);
    set_draw(&mut v.view, false);
    v.gate.open();
    settle(&mut v.view);
    assert_eq!(whole_screen(&mut v), never_drawn(&text));
}
