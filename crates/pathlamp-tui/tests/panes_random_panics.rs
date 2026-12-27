//! Panes, the help, resizes, reloads and `view.format` in any order never
//! end the program: not a panic in the layout of a window, not an
//! overflow on a screen too narrow for its line numbers.
//!
//! The two hand-made cases are the smallest steps found by a random
//! search of 2026-12-20 (story `panes-random-panics`); the property is
//! the same search, kept.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use proptest::prelude::*;
use serde_json::{Value, json};

fn lines() -> String {
    (1..=40)
        .map(|n| format!("short {n} {}\n", "alpha beta ".repeat(n % 7)))
        .collect()
}

fn markdown() -> String {
    (1..=12)
        .map(|n| {
            format!(
                "## Part {n}\n\nalpha {n} beta gamma delta see src/a{n}.rs\n\n- item {n}\n\n\
                 | a | b |\n|---|---|\n| one | two three four five six |\n\n\
                 ```rust\nfn f{n}() {{}}\n```\n\n"
            )
        })
        .collect()
}

fn json_text() -> String {
    let items: Vec<String> = (1..=15)
        .map(|n| format!("{{\"id\":{n},\"text\":\"{}\"}}", "some words ".repeat(6)))
        .collect();
    format!("[{}]\n", items.join(","))
}

/// The three kinds of document of the property: its file name and text.
fn document(kind: usize) -> (&'static str, String) {
    match kind {
        0 => ("a.txt", lines()),
        1 => ("a.md", markdown()),
        _ => ("a.json", json_text()),
    }
}

#[derive(Clone, Debug)]
enum Step {
    Key(&'static str),
    Command(&'static str, Value),
    Resize(u16, u16),
    /// The file changes on disk (one of three ways), then `doc.reload`.
    Reload(u8),
}

fn command(method: &'static str, params: Value) -> Step {
    Step::Command(method, params)
}

fn play(view: &mut EventLoop, path: &std::path::Path, step: &Step) {
    match step {
        Step::Key(notation) => key(view, notation),
        Step::Command(method, params) => {
            let _ = dispatch(view, method, params.clone());
        }
        Step::Resize(width, height) => {
            let _ = dispatch(
                view,
                "view.resize",
                json!({"width": width, "height": height}),
            );
        }
        Step::Reload(how) => {
            let old = std::fs::read_to_string(path).unwrap();
            let new: String = match how % 3 {
                0 => format!("new words\n\n{old}"),
                1 => old.split_inclusive('\n').skip(2).collect(),
                _ => format!("{old}\nlast line\n"),
            };
            std::fs::write(path, new).unwrap();
            let _ = dispatch(view, "doc.reload", json!({"path": path}));
        }
    }
}

fn run(kind: usize, steps: &[Step]) {
    let (name, text) = document(kind);
    let (_dir, path) = file(name, &text);
    let mut view = viewing_path(
        &path,
        Size {
            width: 40,
            height: 12,
        },
        true,
    );
    for step in steps {
        play(&mut view, &path, step);
        let info = ok(&mut view, "doc.info", json!({}));
        assert!(info.get("parse_failed").is_none(), "{info}");
    }
}

fn toggle_dir() -> Step {
    command("pane.toggle", json!({"name": "dir"}))
}

fn cursor_at(line: u32, col: u32) -> Step {
    command("view.cursor", json!({"line": line, "col": col}))
}

fn line_numbers() -> Step {
    command(
        "config.set",
        json!({"name": "view.line_numbers", "value": true}),
    )
}

#[test]
fn closing_the_directory_pane_after_a_resize_with_the_cursor_in_a_wrapped_line_does_not_panic() {
    // Open the directory pane, put the cursor in the middle of a long
    // wrapped line, make the screen narrower, close the pane: the layout
    // of the window slices the rows with an index that is not there
    // (`window.rs`, `&self.layout.lines[..(found + 1) - base]`).
    run(
        0,
        &[
            toggle_dir(),
            cursor_at(28, 60),
            Step::Resize(30, 12),
            toggle_dir(),
        ],
    );
}

#[test]
fn a_screen_narrower_than_the_line_number_gutter_does_not_panic() {
    // With line numbers on, a screen of 2 columns is narrower than the
    // gutter; the width of the text is `size.width - left` and underflows
    // (`view.rs`, `render_body`).
    run(0, &[line_numbers(), Step::Resize(2, 12)]);
}

#[test]
fn opening_the_directory_pane_on_a_narrow_screen_with_line_numbers_does_not_panic() {
    run(0, &[Step::Resize(3, 12), toggle_dir(), line_numbers()]);
}

fn step() -> impl Strategy<Value = Step> {
    let keys = prop::sample::select(vec!["-", "f1", "q", "esc", "j", "tab", "enter"]);
    let width = prop_oneof![
        Just(1u16),
        Just(2),
        Just(3),
        Just(5),
        Just(25),
        Just(33),
        Just(40),
        Just(80)
    ];
    let height = prop_oneof![Just(1u16), Just(2), Just(7), Just(12), Just(30)];
    prop_oneof![
        3 => keys.prop_map(Step::Key),
        2 => Just(toggle_dir()),
        1 => Just(command("pane.open", json!({"name": "dir"}))),
        1 => Just(command("pane.close", json!({"name": "dir"}))),
        2 => Just(command("help.open", json!({}))),
        2 => any::<bool>().prop_map(|on| command("view.format", json!({"enabled": on}))),
        2 => any::<bool>().prop_map(|on| command("config.set", json!({"name": "view.line_numbers", "value": on}))),
        1 => any::<bool>().prop_map(|on| command("config.set", json!({"name": "view.wrap", "value": on}))),
        1 => any::<bool>().prop_map(|on| command("config.set", json!({"name": "view.join_lines", "value": on}))),
        1 => any::<bool>().prop_map(|on| command("view.column", json!({"enabled": on}))),
        2 => (1u32..=40, 1u32..=100).prop_map(|(line, col)| cursor_at(line, col)),
        1 => (-4i32..=9).prop_map(|count| command("view.scroll", json!({"unit": "line", "count": count}))),
        1 => Just(command("nav.back", json!({}))),
        3 => (0u8..3).prop_map(Step::Reload),
        4 => (width, height).prop_map(|(w, h)| Step::Resize(w, h)),
    ]
}

/// The case count: 64 unless `PROPTEST_CASES` says otherwise. The story
/// asks for 2000 cases, which take about four minutes in a debug build:
/// run them with `PROPTEST_CASES=2000` after a change to panes, reloads or
/// the narrow screen.
fn config() -> ProptestConfig {
    let mut config = ProptestConfig {
        max_shrink_iters: 300,
        failure_persistence: None,
        ..ProptestConfig::default()
    };
    if std::env::var_os("PROPTEST_CASES").is_none() {
        config.cases = 64;
    }
    config
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn panes_the_help_resizes_reloads_and_formatting_never_panic(
        kind in 0usize..3,
        steps in prop::collection::vec(step(), 1..8),
    ) {
        run(kind, &steps);
    }
}

/// A directory of `a.txt` and thirty files, `f00.txt` to `f29.txt`, with
/// the directory pane's cursor taken fifteen entries down (on `f14.txt`,
/// the listing starting at `f12.txt`), and the pane closed again.
fn closed_on_the_fifteenth_entry() -> (EventLoop, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    for n in 0..30 {
        std::fs::write(dir.path().join(format!("f{n:02}.txt")), "x\n").unwrap();
    }
    let path = dir.path().join("a.txt");
    std::fs::write(&path, "one\ntwo\n").unwrap();
    let size = Size {
        width: 40,
        height: 12,
    };
    let mut viewer = viewing_path(&path, size, true);
    ok(&mut viewer, "pane.toggle", json!({"name": "dir"}));
    for _ in 0..15 {
        key(&mut viewer, "j");
    }
    let listing = pane_listing(&mut viewer);
    assert_eq!(listing[0], "   f12.txt", "set-up: the listing's top");
    assert!(
        listing.contains(&">  f14.txt".to_string()),
        "set-up: the cursor"
    );
    ok(&mut viewer, "pane.close", json!({"name": "dir"}));
    (viewer, dir)
}

/// The directory pane's listing as drawn: the screen's rows below the
/// path row and the pane's title, left of its border, trailing blanks cut
/// off.
fn pane_listing(viewer: &mut EventLoop) -> Vec<String> {
    let rows = screen(viewer);
    rows[2..rows.len() - 1]
        .iter()
        .map(|row| row.split('\u{2502}').next().unwrap().trim_end().to_string())
        .collect()
}

fn assert_back_where_it_was(viewer: &mut EventLoop) {
    let listing = pane_listing(viewer);
    assert_eq!(listing[0], "   f12.txt", "the listing starts where it did");
    assert!(
        listing.contains(&">  f14.txt".to_string()),
        "the cursor is on the entry it was on: {listing:?}"
    );
}

#[test]
fn the_directory_pane_opened_again_unfocused_is_where_it_was_left() {
    let (mut viewer, _dir) = closed_on_the_fifteenth_entry();
    ok(
        &mut viewer,
        "pane.open",
        json!({"name": "dir", "focus": false}),
    );
    assert_back_where_it_was(&mut viewer);
}

#[test]
fn the_directory_pane_opened_again_while_the_help_shows_is_where_it_was_left() {
    let (mut viewer, _dir) = closed_on_the_fifteenth_entry();
    ok(&mut viewer, "help.open", json!({}));
    ok(
        &mut viewer,
        "pane.open",
        json!({"name": "dir", "focus": false}),
    );
    assert_back_where_it_was(&mut viewer);
}
