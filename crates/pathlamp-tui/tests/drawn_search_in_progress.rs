//! A search in progress that leads into drawn diagrams (markdown 6,
//! mermaid-source): another pattern by a script, a clear before the search is
//! given up, a search begun over another, a step within an open block, the
//! end by a script, and a reload of the file while the line is typed.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;
use serde_json::json;

const WHOLE: u16 = 140;

/// How the two diagrams of [`two`] are on the screen.
fn shown(view: &mut EventLoop) -> [As; 2] {
    ["Alpha", "Gamma"].map(|name| node(view, name))
}

const NONE: [As; 2] = [As::Drawing, As::Drawing];
const FIRST: [As; 2] = [As::Source, As::Drawing];
const SECOND: [As; 2] = [As::Drawing, As::Source];
const BOTH: [As; 2] = [As::Source, As::Source];

fn update(view: &mut EventLoop, pattern: &str) {
    ok(view, "search.update", json!({"pattern": pattern}));
}

#[test]
fn another_pattern_by_a_script_draws_the_block_again_that_the_match_has_left() {
    for on in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        cursor_mode(view, on);
        let before = all(view);
        find(view, "Beta");
        assert_eq!(shown(view), FIRST, "{on}");
        update(view, "Delta");
        assert_eq!(shown(view), SECOND, "{on}");
        run(view, "search.prev");
        update(view, "paragraph 13");
        assert_eq!((shown(view), cursor(view)), (NONE, 32), "{on}");
        update(view, "nowhere");
        assert_eq!(all(view), before, "{on}: no match");
        update(view, "Beta");
        run(view, "search.abort");
        assert_eq!(all(view), before, "{on}: given up");
    }
}

/// Wherever the reader was, with a block open from an earlier search.
#[test]
fn an_abort_after_a_clear_gives_the_place_back_with_every_block_drawn() {
    for on in [false, true] {
        for (line, row) in [(21, 9), (34, 12), (71, 10)] {
            let what = format!("{line} on row {row}, {on}");
            let mut v = sized(&two(), 60, 24);
            found(&mut v.view, "Delta");
            put(&mut v, line, row);
            let view = &mut v.view;
            cursor_mode(view, on);
            let at = location(view);
            find(view, "Beta");
            run(view, "search.clear");
            run(view, "search.abort");
            assert_eq!((cursor(view), screen_row(view)), (line, row), "{what}");
            assert_eq!(location(view), at, "{what}");
            resize(view, 60, WHOLE);
            assert_eq!(shown(view), NONE, "{what}");
        }
    }
}

#[test]
fn a_search_begun_over_another_gives_back_what_was_open_when_it_began() {
    for by_prompt in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        find(view, "Beta");
        if by_prompt {
            key(view, "/");
            assert_eq!(shown(view), FIRST, "the prompt opened");
            typed(view, "Delta");
        } else {
            find(view, "Delta");
        }
        assert_eq!(shown(view), BOTH, "{by_prompt}");
        if by_prompt {
            key(view, "esc");
        } else {
            run(view, "search.abort");
        }
        assert_eq!(shown(view), FIRST, "{by_prompt}");
        run(view, "search.clear");
        assert_eq!(shown(view), NONE, "{by_prompt}");
    }
}

/// The line typed goes on in the text of the reload, where its first match is
/// in another block.
#[test]
fn a_reload_while_the_line_is_typed_opens_the_block_of_the_match_there_is_then() {
    for on in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        cursor_mode(&mut v.view, on);
        key(&mut v.view, "/");
        typed(&mut v.view, "eta|Delta");
        assert_eq!(shown(&mut v.view), FIRST, "{on}");
        reload(&mut v, &two().replace("Beta", "Bxxx"));
        settle(&mut v.view);
        assert_eq!(shown(&mut v.view), SECOND, "{on}");
        assert_eq!(location(&mut v.view).0, 40, "{on}");
    }
}

/// A block taller than the screen, with a node to a line.
fn tall() -> String {
    let nodes: String = (0..40).map(|n| format!("    n{n}[Node{n}]\n")).collect();
    let source = format!("flowchart TD\n{nodes}");
    let (above, below) = (paragraphs(0..12), paragraphs(12..40));
    format!("{above}{}\n{below}", fenced(&source))
}

/// The steps within the block that is open are those in a block that is never
/// drawn, the screen included.
#[test]
fn a_step_within_an_open_block_goes_by_the_rules_of_any_search() {
    for on in [false, true] {
        let mut twins = [sized(&tall(), 60, 16), plain(&tall(), 60, 16)];
        for v in &mut twins {
            put(v, 21, 8);
            cursor_mode(&mut v.view, on);
            found(&mut v.view, "Node1");
        }
        for step in 0..12 {
            let [mine, other] = twins.each_mut().map(|v| {
                run(&mut v.view, "search.next");
                (body(&mut v.view), cursor(&mut v.view))
            });
            assert_eq!(mine, other, "{step}, {on}");
        }
    }
}

/// The match is under the first row of its block, not at the top of the
/// screen, where a jump would put it.
#[test]
fn the_end_of_a_search_by_a_script_leaves_the_screen_where_it_is() {
    for (line, row) in [(21, 5), (23, 9), (71, 3)] {
        let mut v = sized(&two(), 60, 24);
        put(&mut v, line, row);
        let view = &mut v.view;
        find(view, "Beta");
        let before = (body(view), marks(view), top(view));
        run(view, "search.accept");
        let after = (body(view), marks(view), top(view));
        assert_eq!(after, before, "from {line} on row {row}");
    }
}
