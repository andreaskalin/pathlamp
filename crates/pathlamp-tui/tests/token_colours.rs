//! The viewer colours code: the tokens of the highlighting job, in the
//! theme's `token.*` styles, on the cells that show their bytes and no
//! others; under the search marks, the selection, the column cursor and
//! the focused link; and not at all without colour.

mod token_colours_common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_term::ColorDepth;
use pathlamp_theme::Style;
use pathlamp_tui::Event;
use serde_json::json;
use token_colours_common::{SIZE, Viewer, caps, viewing, viewing_prepared, viewing_with};

const DOC: &str = "\
Prose with fn in it and a [link](other.md).

```rust
// a comment
fn main() { let s = \"text\"; }
```

After the code.
";

/// `DOC`'s code rows: the comment's and the function's.
fn code_rows(viewer: &mut Viewer) -> [u16; 2] {
    [viewer.find("// a comment").1, viewer.find("fn main").1]
}

fn all(styles: &[Style], style: Style) -> bool {
    !styles.is_empty() && styles.iter().all(|s| *s == style)
}

#[test]
fn a_rust_blocks_keyword_string_and_comment_have_the_themes_token_colours() {
    let mut viewer = viewing(&[("doc.md", DOC)]);
    viewer.settle();
    let keyword = viewer.class("token.keyword");
    let string = viewer.class("token.string");
    let comment = viewer.class("token.comment");
    assert_ne!(keyword, string);
    assert_ne!(string, comment);
    assert_ne!(comment, viewer.class("code.block"));
    assert!(all(&viewer.styles_of("fn main")[..2], keyword));
    assert!(all(&viewer.styles_of("let"), keyword));
    assert!(all(&viewer.styles_of("\"text\""), string));
    assert!(all(&viewer.styles_of("// a comment"), comment));
}

#[test]
fn the_frame_the_gutter_and_prose_keep_their_styles() {
    // The highlighting job waits at a gate until the plain grid is
    // taken. The gate also opens when its sender is dropped.
    let (gate, gated) = mpsc::channel::<()>();
    let gated = Mutex::new(gated);
    let files = [("doc.md", DOC)];
    let mut viewer = viewing_prepared(&files, caps(ColorDepth::Rgb), |session| {
        session.hold_highlighting(move || {
            let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
        });
    });
    viewer.ok(
        "config.set",
        json!({"name": "view.code_line_numbers", "value": true}),
    );
    let plain = viewer.grid();
    drop(gate);
    viewer.settle();
    let coloured = viewer.grid();
    let rows = code_rows(&mut viewer);
    let code = [viewer.find("// a comment"), viewer.find("fn main")];
    let ends = [
        code[0].0 + 12,
        code[1].0 + u16::try_from("fn main() { let s = \"text\"; }".len()).unwrap(),
    ];
    let mut changed = 0;
    for y in 0..SIZE.height {
        for x in 0..SIZE.width {
            if plain[usize::from(y)][usize::from(x)] == coloured[usize::from(y)][usize::from(x)] {
                continue;
            }
            changed += 1;
            let row = rows.iter().position(|&row| row == y);
            let row = row.unwrap_or_else(|| panic!("cell {x},{y} is not in a code row"));
            assert!(
                (code[row].0..ends[row]).contains(&x),
                "cell {x},{y} is not code"
            );
        }
    }
    assert!(changed > 20, "{changed} cells changed");
    assert!(code[0].0 > 2, "the frame and the line numbers are drawn");
    // The word `fn` in prose is not a keyword.
    assert_eq!(viewer.styles_of("fn in it")[0], plain[1][12]);
}

#[test]
fn the_first_frame_is_uncoloured_and_a_later_one_coloured_with_the_same_text_cursor_and_top() {
    // The highlighting job waits at a gate while the first frame is
    // looked at. The gate also opens when its sender is dropped.
    let (gate, gated) = mpsc::channel::<()>();
    let gated = Mutex::new(gated);
    let files = [("doc.md", DOC)];
    let mut viewer = viewing_prepared(&files, caps(ColorDepth::Rgb), |session| {
        session.hold_highlighting(move || {
            let _ = gated.lock().unwrap_or_else(|e| e.into_inner()).recv();
        });
    });
    let block = viewer.class("code.block");
    assert_eq!(viewer.view.front_end().redraw_count(), 1);
    let (x, y) = viewer.find("// a comment");
    assert_eq!(viewer.style(x, y), block);
    let text = viewer.lines();
    assert!(
        all(&viewer.styles_of("fn main"), block),
        "uncoloured at first"
    );
    let info = viewer.ok("view.info", json!({}));
    drop(gate);
    viewer.settle();
    assert_eq!(viewer.style(x, y), viewer.class("token.comment"));
    assert_eq!(viewer.lines(), text);
    assert_eq!(viewer.ok("view.info", json!({})), info);
}

#[test]
fn a_chunk_redraws_only_the_rows_it_colours() {
    let mut viewer = viewing_with(
        &[("doc.md", &DOC.replace("rust", "nolang"))],
        caps(ColorDepth::Rgb),
    );
    viewer.settle();
    let before = viewer.view.front_end().redraw_count();
    let start = DOC.replace("rust", "nolang").find("fn main").unwrap();
    viewer.feed("doc.md", 1, (5, 5), &[(start, start + 2, "token.keyword")]);
    let (_, row) = viewer.find("fn main");
    let redraws = viewer.view.front_end().redraws();
    assert_eq!(viewer.view.front_end().redraw_count(), before + 1);
    let redraw = redraws.last().unwrap();
    assert!(!redraw.full);
    assert_eq!(redraw.lines.iter().copied().collect::<Vec<_>>(), [row]);
    let keyword = viewer.class("token.keyword");
    assert!(all(&viewer.styles_of("fn main")[..2], keyword));
    assert_ne!(viewer.styles_of("fn main")[3], keyword);
}

/// A chunk wakes the loop: it is drawn without a key or a command. A
/// loop that is not woken would wait for ever, so a watchdog sends it a
/// command after ten seconds, and the test fails if that is what ended
/// the turn.
#[test]
fn a_chunk_is_drawn_when_it_arrives_without_another_event() {
    let text = DOC.replace("rust", "nolang");
    let mut viewer = viewing(&[("doc.md", &text)]);
    viewer.settle();
    let before = viewer.view.front_end().redraw_count();
    let (sender, done) = (viewer.view.sender(), mpsc::channel::<()>());
    let barked = Arc::new(AtomicBool::new(false));
    let watchdog = {
        let barked = Arc::clone(&barked);
        std::thread::spawn(move || {
            if done.1.recv_timeout(Duration::from_secs(10)).is_err() {
                barked.store(true, Ordering::SeqCst);
                let _ = sender.send(Event::Resumed);
            }
        })
    };
    let start = text.find("fn main").unwrap();
    let path = viewer.path("doc.md");
    viewer.publish(&path, 1, (5, 5), &[(start, start + 2, "token.keyword")]);
    viewer.view.turn().unwrap();
    done.0.send(()).unwrap();
    watchdog.join().unwrap();
    assert!(
        !barked.load(Ordering::SeqCst),
        "the chunk did not wake the loop"
    );
    assert_eq!(viewer.view.front_end().redraw_count(), before + 1);
    let keyword = viewer.class("token.keyword");
    assert!(all(&viewer.styles_of("fn main")[..2], keyword));
}

#[test]
fn a_chunk_for_another_document_or_another_revision_colours_nothing() {
    let mut viewer = viewing(&[
        ("doc.md", &DOC.replace("rust", "nolang")),
        ("other.md", "Other.\n"),
    ]);
    viewer.settle();
    let plain = viewer.grid();
    let before = viewer.view.front_end().redraw_count();
    viewer.feed("other.md", 1, (1, 1), &[(0, 400, "token.keyword")]);
    viewer.feed("doc.md", 2, (1, 9), &[(0, 400, "token.keyword")]);
    viewer.feed("doc.md", 0, (1, 9), &[(0, 400, "token.keyword")]);
    assert_eq!(viewer.grid(), plain);
    assert_eq!(viewer.view.front_end().redraw_count(), before);
}

#[test]
fn a_token_that_wraps_colours_both_rows() {
    let long = "x".repeat(100);
    let text = format!("```nolang\n\"{long}\"\n```\n");
    let mut viewer = viewing(&[("doc.md", &text)]);
    viewer.settle();
    viewer.feed("doc.md", 1, (2, 2), &[(10, 112, "token.string")]);
    let string = viewer.class("token.string");
    let rows: Vec<u16> = (1..SIZE.height - 1)
        .filter(|&y| (0..SIZE.width).any(|x| viewer.style(x, y) == string))
        .collect();
    assert!(rows.len() >= 2, "{rows:?}");
    let coloured = rows
        .iter()
        .map(|&y| {
            (0..SIZE.width)
                .filter(|&x| viewer.style(x, y) == string)
                .count()
        })
        .sum::<usize>();
    assert_eq!(coloured, 102);
}

#[test]
fn a_search_mark_shows_over_coloured_code() {
    let mut viewer = viewing(&[("doc.md", DOC)]);
    viewer.settle();
    viewer.key("/");
    viewer.ok("prompt.edit", json!({"action": "insert", "text": "main"}));
    viewer.key("enter");
    let function = viewer.styles_of("fn main");
    let keyword = viewer.class("token.keyword");
    assert!(
        function[..2]
            .iter()
            .all(|style| style.fg == keyword.fg && !style.reverse),
        "the keyword is not marked"
    );
    let marked = &function[3..];
    assert!(marked.iter().all(|style| style.reverse), "{marked:?}");
    assert!(
        marked
            .iter()
            .all(|style| style.fg == viewer.class("token.function").fg)
    );
}

#[test]
fn a_selection_and_the_column_cursor_show_over_coloured_code() {
    let mut viewer = viewing(&[("doc.md", DOC)]);
    viewer.settle();
    viewer.ok("view.goto", json!({"target": "line", "value": 5}));
    let before = viewer.styles_of("fn main() { let s = \"text\"; }");
    assert!(
        before.iter().all(|style| style.bold && !style.reverse),
        "the cursor line"
    );
    assert_eq!(before[0].fg, viewer.class("token.keyword").fg);
    viewer.ok("view.column", json!({"enabled": true}));
    let cursor = viewer.styles_of("fn main");
    assert!(cursor[0].reverse, "the column cursor");
    assert_eq!(cursor[0].fg, viewer.class("token.keyword").fg);
    assert_eq!(cursor[1..], before[1..7]);
    viewer.ok("sel.start", json!({"mode": "line"}));
    let selected = viewer.styles_of("fn main() { let s = \"text\"; }");
    for (selected, before) in selected.iter().zip(&before).skip(1) {
        assert_eq!(
            *selected,
            Style {
                reverse: true,
                ..*before
            }
        );
    }
}

#[test]
fn the_focused_link_shows_beside_coloured_code() {
    let mut viewer = viewing(&[("doc.md", DOC), ("other.md", "Other.\n")]);
    let link = viewer.styles_of("link");
    viewer.settle();
    assert_eq!(viewer.styles_of("link"), link);
    viewer.ok("view.goto", json!({"target": "link", "direction": "next"}));
    let focused = viewer.styles_of("link");
    for (focused, link) in focused.iter().zip(&link) {
        assert_eq!(
            *focused,
            Style {
                reverse: true,
                ..*link
            }
        );
    }
    assert!(all(&viewer.styles_of("let"), viewer.class("token.keyword")));
}

#[test]
fn without_colour_no_job_is_started_and_no_cell_changes() {
    let none = caps(ColorDepth::None);
    let no_color = pathlamp_term::detect(
        &|name| (name == "NO_COLOR").then(|| "1".to_owned()),
        &pathlamp_term::Overrides {
            synchronized_output: Some(false),
            ..pathlamp_term::Overrides::default()
        },
    )
    .caps;
    assert_eq!(no_color.color, ColorDepth::None);
    for caps in [none, no_color] {
        let mut viewer = viewing_with(&[("doc.md", DOC)], caps);
        let plain = viewer.grid();
        let text = viewer.lines();
        assert!(viewer.jobs().is_empty(), "a job was started");
        let start = DOC.find("fn main").unwrap();
        viewer.feed("doc.md", 1, (5, 5), &[(start, start + 2, "token.keyword")]);
        assert!(viewer.jobs().is_empty(), "a job was started");
        assert_eq!(viewer.grid(), plain);
        assert_eq!(viewer.lines(), text);
        assert_eq!(viewer.view.front_end().redraw_count(), 1);
    }
}

const SOURCE: &str = "use std::fmt;\n// a comment\nfn main() { let s = \"text\"; }\n";

#[test]
fn a_source_files_tokens_colour_its_lines_and_not_its_line_numbers() {
    let mut viewer = viewing(&[("main.rs", SOURCE)]);
    viewer.ok(
        "config.set",
        json!({"name": "view.line_numbers", "value": true}),
    );
    viewer.settle();
    let plain = viewer.grid();
    let start = SOURCE.find("fn").unwrap();
    let string = SOURCE.find('"').unwrap();
    viewer.feed(
        "main.rs",
        1,
        (1, 3),
        &[
            (14, 26, "token.comment"),
            (start, start + 2, "token.keyword"),
            (string, string + 6, "token.string"),
        ],
    );
    assert!(all(
        &viewer.styles_of("// a comment"),
        viewer.class("token.comment")
    ));
    assert!(all(
        &viewer.styles_of("fn main")[..2],
        viewer.class("token.keyword")
    ));
    assert!(all(
        &viewer.styles_of("\"text\""),
        viewer.class("token.string")
    ));
    let (x, y) = viewer.find("fn main");
    assert!(x > 0, "line numbers are drawn");
    let coloured = viewer.grid();
    for y in [y - 1, y] {
        let y = usize::from(y);
        assert_eq!(coloured[y][..usize::from(x)], plain[y][..usize::from(x)]);
    }
}

#[test]
fn a_file_without_a_language_is_shown_as_before() {
    let mut viewer = viewing(&[("notes.txt", SOURCE)]);
    let plain = viewer.grid();
    let text = viewer.lines();
    viewer.settle();
    assert_eq!(viewer.grid(), plain);
    assert_eq!(viewer.lines(), text);
}
