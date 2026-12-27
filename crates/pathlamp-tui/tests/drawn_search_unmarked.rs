//! A drawn diagram that a search has not opened has no cell marked (markdown
//! 6, mermaid-source), its frame included, whatever of its block a match has.

mod draw_common;
mod drawn_search_common;

use draw_common::*;
use drawn_search_common::*;
use pathlamp_tui::EventLoop;

const WHOLE: u16 = 140;

#[track_caller]
fn assert_drawn(view: &mut EventLoop, what: &str) {
    assert_eq!(frames(view), [frame_of(AB, 60), frame_of(CD, 60)], "{what}");
}

/// The rows of the frames on the screen.
fn rows_of_frames(view: &mut EventLoop) -> Vec<std::ops::Range<usize>> {
    let sizes: Vec<usize> = frames(view).iter().map(Vec::len).collect();
    let tops = tops(view);
    tops.into_iter()
        .zip(sizes)
        .map(|(top, rows)| top..top + rows)
        .collect()
}

/// The search is at a paragraph over the diagrams, and has matches in all
/// parts of them: the fences, the code, the ends.
#[test]
fn a_block_that_is_not_opened_has_no_cell_marked() {
    for pattern in [
        "paragraph 0|flowchart|Alpha|Beta|Gamma",
        "paragraph 0|mermaid|TD",
        "paragraph 0|```",
        "paragraph 0|.",
        r"paragraph 0|paragraph 11\n\n```mermaid\nflow",
        r"paragraph 0|```\n\nparagraph 12",
    ] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        find(view, pattern);
        assert_eq!(cursor(view), 1, "{pattern}");
        assert_drawn(view, pattern);
        let drawn = rows_of_frames(view);
        let marked = marks(view);
        assert!(!marked.is_empty(), "{pattern}");
        for (row, text) in marked {
            assert!(
                !drawn.iter().any(|rows| rows.contains(&row)),
                "{pattern}: {text:?} on row {row}"
            );
        }
    }
}

/// The match begins over the block, where the cursor is, and is seen there.
#[test]
fn a_match_that_begins_above_the_block_leaves_it_drawn() {
    for on in [false, true] {
        let mut v = sized(&two(), 60, WHOLE);
        let view = &mut v.view;
        cursor_mode(view, on);
        find(view, r"11\n\n```mermaid\nflow");
        assert_drawn(view, "the search is at it");
        run(view, "search.accept");
        assert_eq!(cursor(view), 23);
        assert_drawn(view, "accepted");
        let row = row_with(view, "paragraph 11");
        assert_eq!(marks(view), [(row, "11".to_owned())]);
    }
}
