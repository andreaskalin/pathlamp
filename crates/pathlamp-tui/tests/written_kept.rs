//! The choice made with `=` is kept for each markdown file while the
//! viewer runs (markdown 6, markdown-as-written; P122): after the help,
//! after another document and after the file was closed, it is shown as it
//! was left, on its place, in the first frame. It is of the file, not of
//! an entry of the history.
//!
//! The place is the one a text file of the same text is shown on after the
//! same steps: a view as it is written has the same rows.

mod written_common;

use pathlamp_tui::Size;
use serde_json::{Value, json};
use written_common::*;

/// The markdown and the text viewer are compared, and their files are
/// `doc.md` and `doc.txt` in directories of their own.
fn text() -> String {
    let filler: String = (0..60).map(|n| format!("- item **{n}** of it\n")).collect();
    format!("---\ntitle: T\n---\n\n# Title\n\n{filler}\n[ref]: other.md\n")
}

/// Drawn by the source view only, and on the screen also when the front
/// matter above it is not.
const ITEM: &str = "- item **3** of it";

type Step = (&'static str, Value);

/// The steps with `$DOC` as the document's path and `$OTHER` as the path
/// of another one. Every step but the last is made; it is given back.
fn walk(v: &mut Viewer, name: &str, steps: &[Step]) {
    let (doc, other) = (v.path(name), v.path("other.md"));
    for (method, params) in steps {
        let params = params.to_string();
        let params = params.replace("$DOC", &doc).replace("$OTHER", &other);
        v.ok(method, serde_json::from_str(&params).unwrap());
    }
}

/// The ways to leave a document and come back to it. The last step is the
/// one that shows it again.
fn ways() -> Vec<(&'static str, Vec<Step>)> {
    let open_other = ("doc.open", json!({"path": "$OTHER"}));
    let open = ("doc.open", json!({"path": "$DOC"}));
    let close = ("doc.close", json!({"path": "$DOC"}));
    let back = ("nav.back", json!({}));
    vec![
        ("the help", vec![("help.open", json!({})), back.clone()]),
        (
            "another document and back",
            vec![open_other.clone(), back.clone()],
        ),
        (
            "another document, opened again",
            vec![open_other.clone(), open.clone()],
        ),
        (
            "two steps back",
            vec![
                open_other.clone(),
                ("help.open", json!({})),
                ("nav.back", json!({"count": 2})),
            ],
        ),
        (
            "a jump in the history",
            vec![open_other.clone(), ("nav.jump", json!({"index": 0}))],
        ),
        (
            "a list and back",
            vec![
                ("search.filter_lines", json!({"pattern": "item"})),
                back.clone(),
            ],
        ),
        (
            "closed, and opened again",
            vec![open_other.clone(), close.clone(), open.clone()],
        ),
        (
            "closed, and back",
            vec![open_other.clone(), close.clone(), back.clone()],
        ),
        ("closed when shown, and opened", vec![close, open]),
    ]
}

/// The document's rows and the cursor's line.
fn seen(v: &mut Viewer) -> (Vec<String>, Value) {
    let frame = v.frame();
    (frame, v.ok("view.cursor", json!({}))["line"].clone())
}

#[test]
fn the_file_is_shown_as_it_was_left_whatever_was_shown_between() {
    for (way, steps) in ways() {
        let mut v = viewer(&text());
        v.write_out();
        let mut expected = text_viewer(&text(), SIZE, &[]);
        for (v, name) in [(&mut v, "doc.md"), (&mut expected, "doc.txt")] {
            v.go_to(30);
            v.ok("view.scroll", json!({"unit": "line", "count": -4}));
            walk(v, name, &steps);
        }
        // Of the turn that showed it, before any other.
        assert_eq!(seen(&mut v), seen(&mut expected), "{way}");
        assert_eq!(v.format(), as_written(), "{way}");
        assert_eq!(v.current(), "doc.md", "{way}");
        // And when the jobs of the document shown again have ended.
        v.settle();
        expected.settle();
        assert_eq!(seen(&mut v), seen(&mut expected), "{way}, settled");
        assert_eq!(v.format(), as_written(), "{way}, settled");
    }
}

/// The choice to have it rendered is kept as well.
#[test]
fn a_file_switched_back_to_rendered_is_rendered_again() {
    for (way, steps) in ways() {
        let mut v = viewer(&text());
        v.write_out();
        walk(&mut v, "doc.md", &steps);
        v.render();
        let shown = v.body();
        walk(&mut v, "doc.md", &steps);
        assert_eq!(v.format(), as_rendered(), "{way}");
        assert!(v.shows("• item 3 of it"), "{way}: {:#?}", v.body());
        assert!(shown.iter().any(|row| row.contains("• item 3 of it")));
    }
}

/// Left straight after the switch, from the top of the document, where the
/// front matter is shown above the line the cursor is on.
#[test]
fn the_screen_of_the_switch_is_the_one_come_back_to() {
    for (way, steps) in ways() {
        // A file opened is shown from its first line, as any is.
        if steps.last().unwrap().0 == "doc.open" {
            continue;
        }
        let mut v = viewer(&text());
        v.write_out();
        let before = v.place();
        walk(&mut v, "doc.md", &steps);
        assert_eq!(v.place(), before, "{way}");
    }
}

/// By the keys, as a reader does it.
#[test]
fn the_help_by_its_key_and_back() {
    let mut v = viewer(&text());
    v.press(&["=", "f1"]);
    assert_eq!(v.ok("doc.info", json!({}))["kind"], "help");
    v.press(&["q"]);
    v.assert_written(ITEM);
}

/// Each file has its own choice.
#[test]
fn another_markdown_file_starts_rendered() {
    let mut v = viewer(&text());
    v.write_out();
    let (doc, other, a) = (v.path("doc.md"), v.path("other.md"), v.path("a.md"));
    v.ok("doc.open", json!({"path": other}));
    assert_eq!(v.format(), as_rendered());
    v.assert_shows("body of other");
    v.write_out();
    v.assert_shows("body of **other**");
    v.ok("doc.open", json!({"path": a}));
    assert_eq!(v.format(), as_rendered());
    v.ok("doc.open", json!({"path": doc}));
    v.assert_written(ITEM);
    v.render();
    v.ok("doc.open", json!({"path": other}));
    v.assert_written("body of **other**");
    v.ok("doc.open", json!({"path": doc}));
    assert_eq!(v.format(), as_rendered());
}

/// A link from a file as it is written leads to a file that is rendered.
#[test]
fn a_followed_link_leads_to_a_rendered_file() {
    let mut v = written("see [other](other.md)\n");
    v.ok("view.goto", json!({"target": "link", "direction": "next"}));
    v.ok("view.follow", json!({}));
    assert_eq!(v.current(), "other.md");
    assert_eq!(v.format(), as_rendered());
    v.assert_shows("body of other");
}

/// The history has places, not choices: a place left before `=` is shown
/// as the file was left last.
#[test]
fn back_does_not_bring_an_older_choice() {
    let mut v = viewer(&text());
    let doc = v.path("doc.md");
    v.ok("nav.goto", json!({"path": doc, "line": 40}));
    v.write_out();
    v.ok("nav.back", json!({}));
    v.assert_written(ITEM);
    v.ok("nav.forward", json!({}));
    v.assert_written("- item **33** of it");
    // From another file, over the place it was rendered at.
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    v.ok("nav.back", json!({"count": 2}));
    v.assert_written(ITEM);
    v.render();
    v.ok("nav.forward", json!({}));
    assert_eq!(v.format(), as_rendered());
}

/// The panes show a file too: the history's entries and the directory's.
#[test]
fn a_file_picked_in_a_pane_is_shown_as_it_was_left() {
    let mut v = viewer(&text());
    v.write_out();
    let other = v.path("other.md");
    v.ok("doc.open", json!({"path": other}));
    v.ok("pane.open", json!({"name": "history", "focus": true}));
    v.ok("pane.move", json!({"index": 0}));
    v.ok("pane.pick", json!({}));
    assert_eq!(v.current(), "doc.md");
    v.assert_written(ITEM);
    v.ok("pane.close", json!({"name": "history"}));

    v.ok("doc.open", json!({"path": v.path("other.md")}));
    v.ok("pane.open", json!({"name": "dir", "focus": true}));
    v.ok(
        "pane.find",
        json!({"name": "dir", "text": "doc.md", "direction": "next"}),
    );
    v.ok("pane.pick", json!({"name": "dir"}));
    assert_eq!(v.current(), "doc.md");
    v.assert_written(ITEM);
}

/// Opened from a list at a line: the choice stands and the line is shown.
#[test]
fn a_hit_followed_from_a_list_shows_the_file_as_it_was_left() {
    let mut v = written(&text());
    v.ok("search.filter_lines", json!({"pattern": "**47**"}));
    // The first row is of the list itself.
    v.ok("view.scroll", json!({"unit": "line"}));
    v.ok("view.follow", json!({}));
    assert_eq!(v.current(), "doc.md");
    assert_eq!(v.format(), as_written());
    assert_eq!(v.cursor_row(), "- item **47** of it");
}

/// The file was written to while another was shown, or while it was
/// closed: it is the same file.
#[test]
fn a_file_changed_behind_the_reader_is_shown_as_it_was_left() {
    for close in [false, true] {
        let mut v = written(&text());
        let (doc, other) = (v.path("doc.md"), v.path("other.md"));
        v.ok("doc.open", json!({"path": other}));
        if close {
            v.ok("doc.close", json!({"path": doc}));
        }
        v.write_file("doc.md", &text().replace("item **3**", "new **3**"));
        if !close {
            v.ok("doc.reload", json!({"path": doc}));
        }
        v.ok("doc.open", json!({"path": doc}));
        v.assert_written("- new **3** of it");
    }
}

/// Another place, another size: what is kept is the choice.
#[test]
fn it_is_kept_over_a_resize_while_another_file_is_shown() {
    let mut v = written(&text());
    let (doc, other) = (v.path("doc.md"), v.path("other.md"));
    v.ok("doc.open", json!({"path": other}));
    v.ok("view.resize", json!({"width": 40, "height": 12}));
    v.ok("doc.open", json!({"path": doc}));
    v.ok("view.goto", json!({"target": "top"}));
    let size = Size {
        width: 40,
        height: 12,
    };
    assert_eq!(v.body(), text_rows(&text(), size, &[]));
}

/// Away and back in one request the view catches up with once.
#[test]
fn it_is_kept_when_the_view_never_showed_the_other_file() {
    let mut v = written(&text());
    let (doc, other) = (v.path("doc.md"), v.path("other.md"));
    v.batch(&[
        ("doc.open", json!({"path": other})),
        ("doc.close", json!({"path": doc})),
        ("doc.open", json!({"path": doc})),
    ]);
    v.assert_written(ITEM);
    v.ok("doc.open", json!({"path": other}));
    assert_eq!(v.format(), as_rendered());
}

/// It is not a choice for the next viewer, nor for one beside this.
#[test]
fn a_new_viewer_starts_rendered() {
    let mut first = written(&text());
    let path = first.path("doc.md");
    let mut second = viewer("# Elsewhere\n");
    second.ok("doc.open", json!({"path": path}));
    assert_eq!(second.format(), as_rendered());
    first.assert_written(ITEM);
}
