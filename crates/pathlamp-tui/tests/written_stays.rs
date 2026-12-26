//! Markdown shown as it is written stays so (markdown 6,
//! markdown-as-written) whatever the session does to the document: it is
//! reloaded, its implicit links are found, its diagrams are drawn, its
//! code is coloured, its change marks come, the screen or a pane changes,
//! or an option does. Each of these makes the view show the session's
//! document again, which is the rendered one.

mod written_common;

use pathlamp_tui::{Event, Size};
use serde_json::{Value, json};
use written_common::*;

/// `[ref]: other.md` is drawn by the source view only.
const SOURCE_ONLY: &str = "[ref]: other.md";

fn text() -> String {
    let filler: String = (0..40).map(|n| format!("filler {n}\n\n")).collect();
    format!("# Title\n\na **b** c\n\n{SOURCE_ONLY}\n\n[down](#far)\n\n{filler}## Far\n\nend\n")
}

#[test]
fn over_a_reload() {
    let mut v = written(&text());
    for n in 0..3 {
        v.write_file(
            "doc.md",
            &text().replace("a **b** c", &format!("a **b{n}** c")),
        );
        v.ok("doc.reload", json!({}));
        v.assert_written(SOURCE_ONLY);
        v.assert_shows(&format!("a **b{n}** c"));
    }
    // The way back is of the new text.
    v.render();
    v.assert_shows("a b2 c");
    v.write_file("doc.md", &text());
    v.ok("doc.reload", json!({}));
    assert_eq!(v.format(), as_rendered());
}

/// Lines come above the reader: the cursor stays on its text and on its
/// row, as in a text file.
#[test]
fn over_a_reload_on_its_place() {
    let changed = text().replace("a **b** c\n", "a **b** c\n\n[n1]: a.md\n[n2]: a.md\n");
    let mut v = written(&text());
    let mut expected = text_viewer(&text(), SIZE, &[]);
    for (v, name) in [(&mut v, "doc.md"), (&mut expected, "doc.txt")] {
        v.go_to(41);
        v.ok("view.scroll", json!({"unit": "line", "count": -3}));
        v.write_file(name, &changed);
        v.ok("doc.reload", json!({}));
    }
    assert_eq!(v.place(), expected.place());
    assert_eq!(v.format(), as_written());
}

/// The reload and the switch are caught up with at once, in either order.
#[test]
fn over_a_reload_in_one_request_with_the_switch() {
    let changed = text().replace("a **b** c", "a **new** c");
    let reload = ("doc.reload", json!({}));
    let switch = ("view.format", json!({}));
    for commands in [
        [reload.clone(), switch.clone()],
        [switch.clone(), reload.clone()],
    ] {
        let mut v = viewer(&text());
        v.write_file("doc.md", &changed);
        let answers = v.batch(&commands);
        for answer in &answers {
            assert!(answer.get("error").is_none(), "{answer}");
        }
        v.assert_written(SOURCE_ONLY);
        v.assert_shows("a **new** c");
        // And the other way.
        v.write_file("doc.md", &text());
        v.batch(&commands);
        assert_eq!(v.format(), as_rendered(), "{commands:?}");
        assert!(!v.shows(SOURCE_ONLY));
        v.assert_shows("a b c");
    }
}

/// A reload and a key that wait for the loop together.
#[test]
fn over_a_reload_with_a_key_behind_it() {
    let changed = text().replace("a **b** c", "a **new** c");
    for (key, stays) in [("j", true), ("=", false), ("G", true)] {
        for key_first in [false, true] {
            let mut v = written(&text());
            v.write_file("doc.md", &changed);
            let reload = Event::Command {
                method: "doc.reload".into(),
                params: json!({}),
                reply: None,
            };
            let press = Event::Key(pathlamp_keymap::parse(key).unwrap());
            let events = if key_first {
                [press, reload]
            } else {
                [reload, press]
            };
            let sender = v.view.sender();
            for event in events {
                sender.send(event).unwrap();
            }
            v.ok("job.list", json!({}));
            let expected = if stays { as_written() } else { as_rendered() };
            assert_eq!(v.format(), expected, "{key}, first {key_first}");
            v.ok("view.goto", json!({"target": "top"}));
            assert_eq!(v.shows(SOURCE_ONLY), stays, "{key}, first {key_first}");
            let new = if stays { "a **new** c" } else { "a new c" };
            v.assert_shows(new);
        }
    }
}

/// Switched before the job that finds the links has been collected, the
/// view has them when it has, and is not rendered.
#[test]
fn over_the_implicit_links() {
    let text = format!("See docs/found.md here.\n\n{}", text());
    let files = [
        ("doc.md", text.as_str()),
        ("docs/found.md", "# Found\n"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];
    let mut v = viewer_with(&files, SIZE, &[]);
    v.press(&["="]);
    v.settle();
    assert_eq!(v.ok("doc.links", json!({}))["complete"], true);
    v.assert_written(SOURCE_ONLY);
    let uris = v.hyperlinks("docs/found.md");
    assert!(uris.iter().all(Option::is_some), "{uris:?}");
    v.ok("view.goto", json!({"target": "link", "direction": "next"}));
    v.ok("view.follow", json!({}));
    assert_eq!(v.current(), "found.md");
}

/// The place, the selection and the focused link are the reader's, and
/// links that come do not touch them.
#[test]
fn the_implicit_links_leave_the_place() {
    let text = format!("{}\nSee docs/found.md here.\n", text());
    let files = [
        ("doc.md", text.as_str()),
        ("docs/found.md", "# Found\n"),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];
    // Off, so that the links are there only when they are asked for.
    let off = [("nav.implicit_links", json!(false))];
    let mut v = viewer_with(&files, SIZE, &off);
    v.write_out();
    v.go_to(5);
    v.ok("view.cursor", json!({"line": 7, "col": 3}));
    v.ok("sel.start", json!({"mode": "char"}));
    v.ok("view.cursor", json!({"line": 7, "col": 6}));
    let before = v.place();
    let selected = v.ok("sel.get", json!({}));
    v.set("nav.implicit_links", true);
    v.ok("doc.links", json!({}));
    v.settle();
    assert_eq!(v.place(), before);
    assert_eq!(v.ok("sel.get", json!({})), selected);
    assert_eq!(v.format(), as_written());
}

/// A drawing is of the rendered view: the fence stays as it is written
/// when one comes, and it is drawn after the way back.
#[test]
fn over_a_drawing_that_comes() {
    let fence = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```";
    let text = format!("# T\n\n{fence}\n\nafter\n");
    let mut v = viewer(&text);
    v.write_out();
    v.settle();
    let expected = text_rows(&text, SIZE, &[]);
    assert_eq!(v.body(), expected);
    v.render();
    v.settle();
    v.assert_shows("│ Alpha │");
    v.write_out();
    assert_eq!(v.body(), expected);
    v.settle();
    assert_eq!(v.body(), expected);
}

/// What each cell of the document's rows is drawn as.
fn styles(v: &Viewer) -> Vec<String> {
    (1..SIZE.height - 1)
        .flat_map(|y| (0..SIZE.width).map(move |x| (x, y)))
        .map(|(x, y)| format!("{:?}", v.view.front_end().style_at(x, y)))
        .collect()
}

const CODE: &str = "\
Prose with fn main in it, and let too.

| a wide column of words | b |
|---|---|
| fn x | let y |

```rust
// a comment
fn main() { let s = \"text\"; }
```

After fn main and \"text\" again.
";

/// The colours of the code are the rendered view's, whether the switch
/// came before they did or after, and are never on other text of it.
#[test]
fn the_colours_of_the_rendered_view_are_right_after_the_way_back() {
    let mut expected = viewer(CODE);
    expected.settle();
    let expected = styles(&expected);
    let plain = styles(&viewer_with(
        &[("doc.md", &CODE.replace("```rust", "```nolang"))],
        SIZE,
        &[],
    ));
    assert_ne!(expected, plain, "the premise: the code is coloured");
    for early in [true, false] {
        for wait in [true, false] {
            let mut v = viewer(CODE);
            if !early {
                v.settle();
            }
            v.write_out();
            if wait {
                v.settle();
            }
            v.render();
            v.settle();
            assert_eq!(styles(&v), expected, "early {early}, wait {wait}");
        }
    }
}

/// The words of prose are not code, wherever the code's colours are kept.
#[test]
fn the_colours_of_the_code_are_not_on_the_prose_of_the_source() {
    let mut v = viewer(CODE);
    v.settle();
    let style = |v: &mut Viewer, needle: &str| {
        let (x, y) = v.cell(needle);
        format!("{:?}", v.view.front_end().style_at(x, y))
    };
    let keyword = style(&mut v, "fn main() {");
    assert_ne!(keyword, style(&mut v, "Prose"), "the premise");
    v.write_out();
    for settled in [false, true] {
        if settled {
            v.settle();
        }
        for prose in ["fn main in", "let too", "fn x", "let y", "fn main and"] {
            assert_ne!(style(&mut v, prose), keyword, "{prose}, {settled}");
        }
    }
}

#[test]
fn over_a_resize() {
    let text = text();
    let mut v = written(&text);
    for (width, height) in [(30, 20), (100, 24), (60, 8), (60, 20)] {
        v.ok("view.resize", json!({"width": width, "height": height}));
        let size = Size { width, height };
        assert_eq!(v.format(), as_written(), "{width} by {height}");
        assert_eq!(v.body(), text_rows(&text, size, &[]), "{width} by {height}");
    }
}

#[test]
fn over_panes_that_open_and_close() {
    let mut v = written(&text());
    for name in ["toc", "history", "dir"] {
        v.ok("pane.open", json!({"name": name, "focus": false}));
        v.settle();
        v.assert_written(SOURCE_ONLY);
        v.ok("pane.focus", json!({"name": name}));
        v.assert_written(SOURCE_ONLY);
        v.ok("pane.close", json!({"name": name}));
        v.assert_written(SOURCE_ONLY);
    }
}

/// Every option of the view, on and off: those of a source file count, as
/// they do for a text file, and those of rendered markdown change nothing.
#[test]
fn over_the_options_of_the_view() {
    let long = "words of a long line ".repeat(8);
    let text = format!("one\ntwo\n\n\ttab\n\n```rust\nfn f() {{}}\n```\n\n{long}\n\n[r]: a.md\n");
    let mut v = written(&text);
    let mut expected = text_viewer(&text, SIZE, &[]);
    for (name, value) in [
        ("view.join_lines", json!(false)),
        ("view.code_line_numbers", json!(true)),
        ("view.line_numbers", json!(true)),
        ("view.wrap", json!(false)),
        ("tabs.width", json!(2)),
        ("view.draw", json!(false)),
        ("view.wrap", json!(true)),
        ("view.line_numbers", json!(false)),
        ("view.join_lines", json!(true)),
        ("view.code_line_numbers", json!(false)),
        ("view.draw", json!(true)),
    ] {
        v.set(name, value.clone());
        expected.set(name, value.clone());
        assert_eq!(v.format(), as_written(), "{name} {value}");
        assert_eq!(v.body(), expected.body(), "{name} {value}");
    }
}

/// `[down](#far)` moves within the document, and so does the way back.
#[test]
fn over_a_link_within_the_document_and_back() {
    let mut v = written(&text());
    v.go_to(7);
    v.ok("view.goto", json!({"target": "link", "direction": "next"}));
    let before = v.place();
    v.ok("view.follow", json!({}));
    assert_eq!(v.format(), as_written());
    assert_eq!(v.cursor_row(), "## Far");
    v.ok("nav.back", json!({}));
    assert_eq!(v.format(), as_written());
    let after = v.place();
    assert_eq!(after.body, before.body);
    assert_eq!(after.cursor["line"], before.cursor["line"]);
    v.ok("nav.forward", json!({}));
    assert_eq!(v.cursor_row(), "## Far");
    assert_eq!(v.format(), as_written());
}

#[cfg(unix)]
#[path = "../../pathlamp-core/tests/git_support/mod.rs"]
mod git_support;

/// The marks are of lines of the file, and in the source view each line
/// has its own.
#[cfg(unix)]
#[test]
fn over_the_change_marks() {
    let mut repo = git_support::Repo::new("tui-written-marks");
    repo.write("doc.md", b"# T\n\njoined one\njoined two\n\n[r]: a.md\n");
    repo.commit("Add doc");
    repo.write("doc.md", b"# T\n\njoined one\njoined 2\n\n[r]: b.md\nnew\n");
    let file = repo.path("doc.md");
    let mut v = viewer_with(&[("start.txt", "start\n")], SIZE, &[]);
    v.ok("doc.open", json!({"path": file}));
    v.write_out();
    // Marks are made once git was asked about and the file is shown again.
    v.ok("git.status", json!({}));
    v.settle();
    v.ok("doc.open", json!({"path": file}));
    v.settle();
    assert_eq!(v.format(), as_written());
    let body = v.body();
    let expected = [
        "  # T",
        "",
        "  joined one",
        "~ joined 2",
        "",
        "~ [r]: b.md",
        "+ new",
    ];
    assert_eq!(body[..expected.len()], expected, "{body:#?}");
    // Switched with the marks there.
    v.render();
    v.write_out();
    assert_eq!(v.body(), body);
}

/// Commands that look at the document and do not change the view.
#[test]
fn over_a_look_at_another_document_by_command() {
    let mut v = written(&text());
    let before = v.place();
    let other = v.path("other.md");
    for (method, params) in [
        ("doc.outline", json!({"path": other})),
        ("doc.text", json!({"path": other})),
        ("doc.blocks", json!({"path": v.path("doc.md")})),
        ("doc.links", json!({"check": true})),
        ("view.redraw", json!({})),
    ] {
        let _: Value = v.ok(method, params);
        assert_eq!(v.place(), before, "{method}");
        assert_eq!(v.format(), as_written(), "{method}");
    }
}
