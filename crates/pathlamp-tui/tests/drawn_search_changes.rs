//! What changes while a block that a search has opened is shown as its source
//! (markdown 6, mermaid-source): the size of the screen, the drawings that
//! come, the file, the options. The block stays its source, and no other
//! block is ever opened by the change, whatever id it has then.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::{Event, EventLoop, Size};
use serde_json::json;

const WHOLE: u16 = 140;

/// How the diagrams with these nodes are on the screen.
fn shown(view: &mut EventLoop) -> [As; 2] {
    ["Alpha", "Gamma"].map(|name| node(view, name))
}

const FIRST: [As; 2] = [As::Source, As::Drawing];
const SECOND: [As; 2] = [As::Drawing, As::Source];
const NONE: [As; 2] = [As::Drawing, As::Drawing];

#[track_caller]
fn assert_cleared(view: &mut EventLoop, what: &str) {
    run(view, "search.clear");
    settle(view);
    assert_eq!(shown(view), NONE, "{what}: cleared");
}

/// By the command and as the terminal tells it.
#[test]
fn a_resize_leaves_the_block_open() {
    for on in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        cursor_mode(view, on);
        key(view, "/");
        typed(view, "Beta");
        key(view, "enter");
        for (width, height) in [(70, WHOLE), (70, 100), (45, WHOLE), (60, WHOLE)] {
            resize(view, width, height);
            let what = format!("{width} by {height}, {on}");
            assert_eq!(node(view, "Alpha"), As::Source, "{what}: at once");
            settle(view);
            assert_eq!(shown(view), FIRST, "{what}");
            assert_eq!(frames(view)[0], source_of(AB, usize::from(width)), "{what}");
            assert_eq!(cursor(view), 27, "{what}");
        }
        let (width, height) = (50, WHOLE);
        let resized = Event::Resize(Size { width, height });
        view.sender().send(resized).unwrap();
        view.turn().unwrap();
        settle(view);
        assert_eq!(shown(view), FIRST, "told by the terminal, {on}");
        assert_cleared(view, "after a resize");
        assert!((25..=28).contains(&cursor(view)), "{on}: in its block");
    }
}

/// On a small screen the match stays on its row of it.
#[test]
fn a_resize_leaves_the_match_on_the_screen() {
    let mut v = sized(&two(), 60, 24);
    put(&mut v, 23, 9);
    let view = &mut v.view;
    find(view, "Beta");
    let row = row_with(view, "[Beta]");
    for width in [70, 60] {
        resize(view, width, 24);
        settle(view);
        assert_eq!(row_with(view, "[Beta]"), row, "{width}");
        assert_eq!(marks(view), [(row, "Beta".to_owned())], "{width}");
    }
}

/// The search is at the first diagram before any has come.
#[test]
fn the_drawing_that_comes_of_another_block_is_shown() {
    let mut v = held(&two());
    let view = &mut v.view;
    resize(view, 60, WHOLE);
    find(view, "Beta");
    assert_eq!(shown(view), [As::Source, As::Source], "none has come");
    v.gate.open();
    settle(view);
    assert_eq!(shown(view), FIRST);
    let jobs = drawings(view);
    assert_cleared(view, "both have come");
    assert_eq!(drawings(view), jobs);
}

/// Lines and blocks come and go above and below: the ids of the blocks are
/// others, and the first may have the one the second had.
#[test]
fn a_reload_leaves_the_block_open_and_opens_no_other() {
    let text = two();
    let another = "flowchart TD\n    x[Omega] --> y[Psi]\n";
    for (pattern, expected) in [("Beta", FIRST), ("Delta", SECOND)] {
        let changed = [
            ("the same", text.clone()),
            ("a paragraph above", format!("new\n\n{text}")),
            ("a diagram above", format!("{}\n{text}", fenced(another))),
            (
                "the first two gone",
                text.replacen("paragraph 0\n\nparagraph 1\n\n", "", 1),
            ),
            (
                "a paragraph between",
                text.replace("paragraph 13", "one\n\ntwo"),
            ),
            ("a paragraph below", format!("{text}\nnew\n")),
        ];
        for on in [false, true] {
            // Each from the text there was, and one after the other.
            let mut last = sized(&text, 60, WHOLE);
            cursor_mode(&mut last.view, on);
            find(&mut last.view, pattern);
            for (what, new) in &changed {
                let what = format!("{pattern}, {what}, {on}");
                let mut v = sized(&text, 60, WHOLE);
                cursor_mode(&mut v.view, on);
                find(&mut v.view, pattern);
                for v in [&mut v, &mut last] {
                    reload(v, new);
                    settle(&mut v.view);
                    let view = &mut v.view;
                    assert_eq!(shown(view), expected, "{what}");
                    if new.contains("Omega") {
                        assert_eq!(node(view, "Omega"), As::Drawing, "{what}");
                    }
                    let row = row_with(view, &format!("[{pattern}]"));
                    assert_eq!(screen_row(view), row as u64, "{what}");
                }
                assert_cleared(&mut v.view, &what);
            }
        }
    }
}

/// An agent goes on editing the diagram that the reader has searched in.
#[test]
fn an_edit_in_the_opened_block_leaves_it_open() {
    for accepted in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        find(&mut v.view, "Beta");
        if accepted {
            run(&mut v.view, "search.accept");
        }
        let new = two().replace("b[Beta]\n", "b[Beta]\n    b --> e[Epsilon]\n");
        reload(&mut v, &new);
        settle(&mut v.view);
        assert_eq!(shown(&mut v.view), FIRST, "{accepted}");
        assert_eq!(node(&mut v.view, "Epsilon"), As::Source, "{accepted}");
        assert_cleared(&mut v.view, "edited");
        assert_eq!(node(&mut v.view, "Epsilon"), As::Drawing, "{accepted}");
    }
}

/// The block is gone, or is another one now: the ones that are left stay
/// drawn, whichever has its id or its place.
#[test]
fn a_reload_that_takes_the_block_away_opens_none() {
    let text = two();
    let gone = text.replace(&fenced(AB), "");
    let swapped = text
        .replace(&fenced(AB), "<>")
        .replace(&fenced(CD), &fenced(AB))
        .replace("<>", &fenced(CD));
    for accepted in [false, true] {
        for (what, new) in [("gone", &gone), ("swapped", &swapped)] {
            let mut v = sized(&text, 60, WHOLE);
            find(&mut v.view, "Beta");
            assert_eq!(shown(&mut v.view), FIRST, "{what}, {accepted}");
            if accepted {
                run(&mut v.view, "search.accept");
            }
            reload(&mut v, new);
            settle(&mut v.view);
            let view = &mut v.view;
            assert_eq!(node(view, "Gamma"), As::Drawing, "{what}, {accepted}");
            run(view, "search.clear");
            for frame in frames(view) {
                assert!(!frame[1].contains("flowchart"), "{what}: {frame:#?}");
            }
        }
    }
}

/// Two that are the same: the one the search came to stays open.
#[test]
fn of_two_diagrams_that_are_the_same_the_one_come_to_stays_open() {
    let text = format!("one\n\n{0}\ntwo\n\n{0}\nthree\n", fenced(AB));
    for second in [false, true] {
        let mut v = sized(&text, 60, 60);
        find(&mut v.view, "Beta");
        if second {
            run(&mut v.view, "search.abort");
            ok(&mut v.view, "view.cursor", json!({"line": 8}));
            find(&mut v.view, "Beta");
        }
        let (source, drawing) = (source_of(AB, 60), frame_of(AB, 60));
        let expected = if second {
            [drawing, source]
        } else {
            [source, drawing]
        };
        assert_eq!(frames(&mut v.view), expected);
        for new in [
            format!("zero\n\n{text}"),
            format!("zero\n\n{text}\nfour\n"),
            text.clone(),
        ] {
            reload(&mut v, &new);
            settle(&mut v.view);
            assert_eq!(frames(&mut v.view), expected, "second: {second}, {new:?}");
        }
    }
}

/// The block was opened by the search before the one that is given up after
/// the reload: it is still the one that is open.
#[test]
fn an_abort_after_a_reload_gives_back_the_block_that_was_open() {
    let mut v = sized(&two(), 60, WHOLE);
    found(&mut v.view, "Delta");
    find(&mut v.view, "Beta");
    assert_eq!(shown(&mut v.view), [As::Source, As::Source]);
    reload(&mut v, &format!("new\n\n{}", two()));
    settle(&mut v.view);
    assert_eq!(shown(&mut v.view), [As::Source, As::Source]);
    run(&mut v.view, "search.abort");
    assert_eq!(shown(&mut v.view), SECOND);
    assert_cleared(&mut v.view, "aborted");
}

/// The option and `=` there and back show no other document: what was opened
/// is still so.
#[test]
fn an_option_that_goes_there_and_back_leaves_the_block_open() {
    let mut v = sized(&two(), 60, WHOLE);
    let view = &mut v.view;
    found(view, "Beta");
    set_draw(view, false);
    assert_eq!(shown(view), [As::Source, As::Source]);
    set_draw(view, true);
    settle(view);
    assert_eq!(shown(view), FIRST, "view.draw");
    for _ in 0..2 {
        key(view, "=");
    }
    settle(view);
    assert_eq!(shown(view), FIRST, "=");
    let numbers = |on: bool| json!({"name": "view.line_numbers", "value": on});
    for on in [true, false] {
        ok(view, "config.set", numbers(on));
        settle(view);
        assert_eq!(shown(view), FIRST, "line numbers {on}");
    }
    // Cleared while nothing is drawn.
    key(view, "=");
    run(view, "search.clear");
    key(view, "=");
    settle(view);
    assert_eq!(shown(view), NONE, "cleared as written");
}
