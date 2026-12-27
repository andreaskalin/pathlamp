//! A search that leads to a match in a drawn diagram shows the block as its
//! source, in its frame, with the match marked and the cursor on its line
//! (markdown 6, mermaid-source). Every other diagram stays drawn. The
//! reference is a viewer that never draws, which is given the same.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::{Value, json};

/// Checks that of [`two`] the first diagram is its source and the second is
/// drawn, that `Beta` is marked in it and nothing else, and that the cursor
/// is on the line of it, which the status line says too.
#[track_caller]
fn assert_led_to_beta(view: &mut EventLoop, what: &str) {
    assert_eq!(node(view, "Alpha"), As::Source, "{what}");
    assert_ne!(node(view, "Gamma"), As::Source, "{what}");
    let row = row_with(view, "[Beta]");
    assert_eq!(marks(view), [(row, "Beta".to_owned())], "{what}");
    assert_eq!(cursor(view), 27, "{what}");
    assert_eq!(screen_row(view), row as u64, "{what}");
    assert_eq!(said(view), "27/90 30%", "{what}");
}

/// Each command that moves to a match, by a script.
#[test]
fn every_search_command_opens_the_block_its_match_is_in() {
    let run_all = |commands: &[(&str, Value)]| {
        // All of the document is on the screen.
        let mut v = sized(&two(), 60, 140);
        for (method, params) in commands {
            ok(&mut v.view, method, params.clone());
        }
        let what = format!("{commands:?}");
        assert_led_to_beta(&mut v.view, &what);
        let expected = [source_of(AB, 60), frame_of(CD, 60)];
        assert_eq!(frames(&mut v.view), expected, "{what}");
    };
    let start = |pattern: &str| ("search.start", json!({"pattern": pattern}));
    let none = |method: &'static str| (method, json!({}));
    let above = ("nav.update", json!({"line": 23}));
    let below = ("view.cursor", json!({"line": 30}));
    run_all(&[start("Beta")]);
    run_all(&[start("Bet"), ("search.update", json!({"pattern": "Beta"}))]);
    run_all(&[
        start("paragraph 13"),
        ("search.update", json!({"pattern": "Beta"})),
    ]);
    run_all(&[start("Beta"), none("search.accept")]);
    // The one match, gone to again from elsewhere, before it and after.
    for from in [above, below.clone()] {
        for step in ["search.next", "search.prev"] {
            run_all(&[
                start("Beta"),
                none("search.accept"),
                none("search.clear"),
                from.clone(),
                none(step),
            ]);
        }
    }
    let backward = json!({"pattern": "Beta", "direction": "backward"});
    run_all(&[below, ("search.start", backward)]);
}

#[test]
fn the_search_prompt_opens_the_block_as_the_line_is_typed_and_accepted() {
    for on in [false, true] {
        for (prompt, from) in [("/", 21), ("?", 32)] {
            let what = format!("{prompt}, the cursor mode {on}");
            let mut v = sized(&two(), 60, 40);
            let view = &mut v.view;
            ok(view, "view.cursor", json!({"line": from}));
            cursor_mode(view, on);
            key(view, prompt);
            assert_eq!(node(view, "Alpha"), As::Drawing, "{what}: nothing typed");
            typed(view, "Beta");
            assert_eq!(node(view, "Alpha"), As::Source, "{what}: typed");
            assert_ne!(node(view, "Gamma"), As::Source, "{what}: typed");
            let row = row_with(view, "[Beta]");
            let marked = marks(view);
            assert!(
                marked.contains(&(row, "Beta".to_owned())),
                "{what}: {marked:?}"
            );
            key(view, "enter");
            assert_led_to_beta(view, &format!("{what}: accepted"));
        }
    }
}

/// `n` opens the block again after `esc` has cleared the search, also when
/// the session is at the one match already.
#[test]
fn the_next_match_after_a_clear_opens_its_block_again() {
    for on in [false, true] {
        for keys in ["n", "N"] {
            let what = format!("{keys}, the cursor mode {on}");
            let mut v = sized(&two(), 60, 40);
            let view = &mut v.view;
            cursor_mode(view, on);
            key(view, "/");
            typed(view, "Beta");
            key(view, "enter");
            assert_led_to_beta(view, &what);
            run(view, "search.clear");
            assert_eq!(node(view, "Alpha"), As::Drawing, "{what}: cleared");
            key(view, keys);
            assert_led_to_beta(view, &format!("{what}: again"));
        }
    }
}

/// An empty line repeats the last search.
#[test]
fn an_empty_line_opens_the_block_of_the_match_it_leads_to() {
    for on in [false, true] {
        let mut v = sized(&two(), 60, 140);
        let view = &mut v.view;
        found(view, "Beta");
        run(view, "search.clear");
        ok(view, "view.cursor", json!({"line": 9}));
        cursor_mode(view, on);
        key(view, "/");
        assert_eq!(node(view, "Alpha"), As::Drawing, "{on}");
        key(view, "enter");
        assert_led_to_beta(view, &format!("the cursor mode {on}"));
    }
}

/// What the line of the fence says is not text of the frame, so nothing of
/// it is marked; it is a match in the block all the same.
#[test]
fn a_match_in_the_line_of_the_fence_opens_the_block() {
    let (mut v, mut never) = (sized(&two(), 60, 24), plain(&two(), 60, 24));
    for view in [&mut v.view, &mut never.view] {
        found(view, "mermaid");
    }
    assert_eq!(node(&mut v.view, "Alpha"), As::Source);
    assert_eq!(cursor(&mut v.view), 25);
    let label = row_with(&mut v.view, "┌ mermaid ");
    assert_eq!(screen_row(&mut v.view), label as u64);
    for step in ["search.next", "search.prev", "search.prev"] {
        run(&mut v.view, step);
        run(&mut never.view, step);
        assert_eq!(cursor(&mut v.view), cursor(&mut never.view), "{step}");
    }
}

#[test]
fn a_match_that_begins_in_the_block_and_ends_below_it_opens_it() {
    let mut v = sized(&two(), 60, 40);
    find(&mut v.view, r"Beta\]\n```\n\nparagraph");
    assert_eq!(node(&mut v.view, "Alpha"), As::Source);
    let (row, below) = (
        row_with(&mut v.view, "[Beta]"),
        row_with(&mut v.view, "paragraph 12"),
    );
    let marked = marks(&mut v.view);
    assert!(
        marked
            .iter()
            .any(|(y, m)| *y == row && m.starts_with("Beta]"))
    );
    assert!(
        marked.contains(&(below, "paragraph".to_owned())),
        "{marked:?}"
    );
}

/// All of the matches in the block opened are marked, and none in the other,
/// until the search is there.
#[test]
fn the_matches_of_an_opened_block_are_marked_and_those_of_another_are_not() {
    let mut v = sized(&two(), 60, 140);
    let view = &mut v.view;
    let pattern = "flowchart|Alpha|Beta|Gamma";
    found(view, pattern);
    let first = tops(view)[0];
    let in_ab = [
        (first + 1, "flowchart".to_owned()),
        (first + 2, "Alpha".to_owned()),
        (first + 2, "Beta".to_owned()),
    ];
    for step in 0..3 {
        assert_eq!(
            frames(view),
            [source_of(AB, 60), frame_of(CD, 60)],
            "{step}"
        );
        assert_eq!(marks(view), in_ab, "{step}");
        run(view, "search.next");
    }
    assert_eq!(frames(view), [source_of(AB, 60), source_of(CD, 60)]);
    let second = tops(view)[1];
    let mut both = in_ab.to_vec();
    both.push((second + 1, "flowchart".to_owned()));
    both.push((second + 2, "Gamma".to_owned()));
    assert_eq!(marks(view), both);
}

#[test]
fn a_block_in_a_list_and_one_in_a_quote_are_opened_there() {
    let inside = |source: &str, prefix: &str| -> String {
        let lines = fenced(source);
        lines.lines().map(|l| format!("{prefix}{l}\n")).collect()
    };
    let text = format!(
        "- item\n\n{}\ntext\n\n{}\nend\n",
        inside(AB, "  "),
        inside(CD, "> ")
    );
    for (pattern, opened, drawn) in [("Beta", "Alpha", "Gamma"), ("Delta", "Gamma", "Alpha")] {
        let (mut v, mut never) = (sized(&text, 60, 60), plain(&text, 60, 60));
        for view in [&mut v.view, &mut never.view] {
            find(view, pattern);
        }
        assert_eq!(node(&mut v.view, opened), As::Source, "{pattern}");
        assert_eq!(node(&mut v.view, drawn), As::Drawing, "{pattern}");
        let source = format!("[{pattern}]");
        let rows = [&mut v.view, &mut never.view].map(|view| {
            let row = row_with(view, &source);
            assert_eq!(marks(view), [(row, pattern.to_owned())]);
            body(view)[row].clone()
        });
        assert_eq!(rows[0], rows[1], "the frame is where it was");
        assert_eq!(cursor(&mut v.view), cursor(&mut never.view));
    }
}

/// The match is far below the first row of a block that no screen holds.
#[test]
fn a_match_far_down_in_a_block_taller_than_the_screen_is_on_the_screen() {
    let nodes: String = (0..40).map(|n| format!("    n{n}[Node{n}]\n")).collect();
    let text = format!(
        "{}{}\n{}",
        paragraphs(0..5),
        fenced(&format!("flowchart TD\n{nodes}")),
        paragraphs(5..30)
    );
    for on in [false, true] {
        let mut v = sized(&text, 60, 16);
        let view = &mut v.view;
        assert_ne!(node(view, "Node0"), As::Source, "it is drawn");
        cursor_mode(view, on);
        for (pattern, line) in [("Node35", 48), ("Node3\\]", 16), ("Node39", 52)] {
            key(view, "/");
            typed(view, pattern);
            key(view, "enter");
            let shown = pattern.trim_end_matches("\\]");
            let row = row_with(view, &format!("[{shown}]"));
            let marked = marks(view);
            assert!(
                marked
                    .iter()
                    .any(|(y, m)| *y == row && m.starts_with(shown)),
                "{on} {pattern}: {marked:?}"
            );
            assert_eq!((cursor(view), screen_row(view)), (line, row as u64));
        }
    }
}

/// The search comes to a block whose drawing is still being made: the
/// drawing is kept, and shown when the search is cleared.
#[test]
fn a_drawing_that_comes_for_an_opened_block_waits_for_the_clear() {
    let text = format!("before\n\n{}\nafter\n", fenced(AB));
    let mut v = held(&text);
    let view = &mut v.view;
    found(view, "Beta");
    let before = all(view);
    assert_eq!(drawings(view), ["running"]);
    v.gate.open();
    settle(view);
    assert_eq!(drawings(view), ["done"]);
    assert_eq!(frames(view), [source_of(AB, 80)]);
    assert_eq!(all(view), before, "nothing has moved");
    v.gate.shut();
    run(view, "search.clear");
    assert_eq!(frames(view), [frame_of(AB, 80)]);
    assert_eq!(drawings(view), ["done"]);
}
