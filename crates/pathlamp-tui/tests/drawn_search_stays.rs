//! How long a block that a search has opened is shown as its source
//! (markdown 6, mermaid-source): until `search.clear`, or until another
//! document is shown. `search.abort` gives back the drawings, the place and
//! the screen from before the search, and what a line that is typed opened
//! is drawn again when the match has left it.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

/// More rows than [`two`] has: both diagrams are on the screen.
const WHOLE: u16 = 140;

/// Which of the diagrams of [`two`] are their source.
fn opened(view: &mut EventLoop) -> [bool; 2] {
    ["Alpha", "Gamma"].map(|name| match node(view, name) {
        As::Source => true,
        As::Drawing => false,
        As::Nowhere => panic!("{name} is not on the screen"),
    })
}

#[test]
fn a_block_stays_open_while_the_search_goes_on_elsewhere() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    found(view, "Beta|paragraph 13|Delta");
    assert_eq!(opened(view), [true, false]);
    run(view, "search.next");
    assert_eq!((cursor(view), opened(view)), (32, [true, false]));
    run(view, "search.next");
    assert_eq!((cursor(view), opened(view)), (40, [true, true]));
    let wrapped = run(view, "search.next");
    assert_eq!(wrapped["wrapped"], true);
    assert_eq!((cursor(view), opened(view)), (27, [true, true]));
    // A motion, a jump, the way back, another search, one that finds
    // nothing.
    ok(view, "view.cursor", json!({"line": 60}));
    assert_eq!(opened(view), [true, true], "a motion");
    let path = v.path.to_str().unwrap().to_owned();
    ok(view, "nav.goto", json!({"path": path, "line": 1}));
    assert_eq!(opened(view), [true, true], "a jump");
    run(view, "nav.back");
    assert_eq!(opened(view), [true, true], "back");
    find(view, "paragraph 20");
    assert_eq!(opened(view), [true, true], "another search");
    run(view, "search.accept");
    assert_eq!(opened(view), [true, true], "accepted");
    find(view, "nowhere");
    assert_eq!(opened(view), [true, true], "without a match");
    run(view, "search.clear");
    assert_eq!(opened(view), [false, false]);
}

/// The gate is shut: a drawing made anew would not come.
#[test]
fn a_clear_draws_every_block_again_at_once_with_no_new_job() {
    for by_key in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        let before = body(view);
        let jobs = drawings(view);
        v.gate.shut();
        found(view, "Beta|Delta");
        run(view, "search.next");
        assert_eq!(opened(view), [true, true]);
        if by_key {
            key(view, "esc");
        } else {
            run(view, "search.clear");
        }
        assert_eq!(body(view), before, "by key: {by_key}");
        assert_eq!(marks(view), []);
        assert_eq!(drawings(view), jobs);
    }
}

/// While the search is in progress too: it goes on, and opens the block of
/// the next match it comes to.
#[test]
fn a_clear_while_the_search_is_in_progress_draws_the_block_again() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    find(view, "Beta");
    assert_eq!(opened(view), [true, false]);
    run(view, "search.clear");
    assert_eq!(opened(view), [false, false]);
    ok(view, "search.update", json!({"pattern": "Delta"}));
    assert_eq!(opened(view), [false, true]);
}

/// A search from each place, on a small screen: over a block, on it, under
/// it and far away, with the cursor mode on and off, with another block
/// opened by the search before or not.
#[test]
fn an_abort_gives_back_the_screen_from_before_the_search() {
    for on in [false, true] {
        for (line, row) in [(21, 9), (26, 10), (23, 2), (32, 15), (34, 19), (71, 10)] {
            for earlier in [None, Some("Delta")] {
                let mut v = sized(&two(), 60, 24);
                let view = &mut v.view;
                if let Some(pattern) = earlier {
                    found(view, pattern);
                }
                put(&mut v, line, row);
                let view = &mut v.view;
                cursor_mode(view, on);
                let before = all(view);
                let jobs = drawings(view);
                let what = format!("{line} on row {row}, {earlier:?}, the cursor mode {on}");

                find(view, "Beta");
                assert_eq!(node(view, "Alpha"), As::Source, "{what}");
                run(view, "search.abort");
                assert_eq!(all(view), before, "{what}: a script");

                key(view, "/");
                typed(view, "Beta");
                assert_eq!(node(view, "Alpha"), As::Source, "{what}");
                key(view, "esc");
                assert_eq!(all(view), before, "{what}: the prompt");

                // By way of a match elsewhere, and of one that is gone.
                key(view, "/");
                typed(view, "Betax");
                key(view, "backspace");
                assert_eq!(node(view, "Alpha"), As::Source, "{what}");
                key(view, "esc");
                assert_eq!(all(view), before, "{what}: a character taken back");
                assert_eq!(drawings(view), jobs, "{what}");
            }
        }
    }
}

/// `search.next` while the search is in progress leaves the block of the
/// first match open; the abort closes both.
#[test]
fn an_abort_closes_all_that_the_search_opened_and_nothing_else() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    find(view, "Beta|Delta");
    run(view, "search.next");
    assert_eq!(opened(view), [true, true]);
    run(view, "search.abort");
    assert_eq!(opened(view), [false, false]);
    found(view, "Delta");
    find(view, "Beta");
    assert_eq!(opened(view), [true, true]);
    run(view, "search.abort");
    assert_eq!(opened(view), [false, true]);
}

const ZEBRA: &str = "flowchart TD\n    a[zebra] --> b[one]\n";
const ZENITH: &str = "flowchart TD\n    c[zenith] --> d[other]\n";

/// The match moves as the line is typed: over two diagrams, and to a
/// paragraph under them.
#[test]
fn a_block_that_the_match_has_left_while_typing_is_drawn_again() {
    let text = format!(
        "first\n\n{}\n{}\nzest\n\nlast\n",
        fenced(ZEBRA),
        fenced(ZENITH)
    );
    for on in [false, true] {
        let mut v = sized(&text, 60, 60);
        let view = &mut v.view;
        cursor_mode(view, on);
        let before = all(view);
        let now = |view: &mut EventLoop, name: &str| {
            key(view, name);
            ["zebra", "zenith"].map(|name| node(view, name))
        };
        use As::{Drawing, Source};
        assert_eq!(now(view, "/"), [Drawing, Drawing], "{on}");
        assert_eq!(now(view, "z"), [Source, Drawing], "{on}");
        assert_eq!(now(view, "e"), [Source, Drawing], "{on}");
        assert_eq!(now(view, "n"), [Drawing, Source], "{on}: zen");
        assert_eq!(now(view, "x"), [Drawing, Drawing], "{on}: no match");
        assert_eq!(
            body(view),
            before["screen"].as_array().unwrap()[1..59].to_vec()
        );
        assert_eq!(now(view, "backspace"), [Drawing, Source], "{on}: zen");
        assert_eq!(now(view, "backspace"), [Source, Drawing], "{on}: ze");
        assert_eq!(now(view, "s"), [Drawing, Drawing], "{on}: zes");
        let marked = marks(view);
        assert!(marked.iter().any(|(_, m)| m == "zes"), "{on}: {marked:?}");
        assert_eq!(now(view, "backspace"), [Source, Drawing], "{on}: ze");
        assert_eq!(now(view, "enter"), [Source, Drawing], "{on}: accepted");
        // What was open before the line was typed stays so.
        key(view, "/");
        assert_eq!(now(view, "z")[0], Source, "{on}: again z");
        assert_eq!(now(view, "e")[0], Source, "{on}: again ze");
        assert_eq!(now(view, "s"), [Source, Drawing], "{on}: again zes");
        assert_eq!(now(view, "esc"), [Source, Drawing], "{on}: given up");
        run(view, "search.clear");
        assert_eq!(now(view, "j"), [Drawing, Drawing], "{on}: cleared");
    }
}

/// The way back to a document is no search, wherever in it it leads.
#[test]
fn a_document_shown_again_has_its_diagrams_drawn() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    let jobs = drawings(view);
    found(view, "Beta");
    assert_eq!(opened(view), [true, false]);
    let other = v.dir.path().join("other.md");
    ok(view, "doc.open", json!({"path": other}));
    run(view, "nav.back");
    assert_eq!(cursor(view), 27);
    assert_eq!(opened(view), [false, false]);
    assert_eq!(drawings(view), jobs);
    run(view, "search.next");
    assert_eq!(opened(view), [true, false], "and opened by the next");
}

/// With the block opened a selection in it is of its characters, and a click
/// goes to the line clicked; drawn again the block is one again.
#[test]
fn an_opened_block_is_a_code_block_to_the_mouse_and_a_selection() {
    let mut v = with_mouse(&two(), 60, WHOLE);
    let view = &mut v.view;
    found(view, "Beta");
    let (start, end) = (location(view).1, location(view).1 + 4);
    let beta = json!({"range": {"start": {"offset": start}, "end": {"offset": end}}});
    ok(view, "sel.set", beta);
    assert_eq!(run(view, "sel.get")["text"], "Beta");
    run(view, "sel.clear");
    let (col, row) = cell_of(view, "flowchart TD", 0);
    click(view, col, row);
    assert_eq!(cursor(view), 26);
    run(view, "search.clear");
    ok(
        view,
        "sel.set",
        json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
    );
    let all_of_it = fenced(AB);
    assert_eq!(run(view, "sel.get")["text"], all_of_it.trim_end());
}
