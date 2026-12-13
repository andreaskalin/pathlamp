//! Scrolling the large document by line, half page and page from the
//! top to the bottom and back never lays a block out twice while it
//! stays in the window, and lays out blocks in proportion to the lines
//! scrolled over.

use std::collections::HashSet;

use serde_json::json;

use super::{EventLoop, LINES, Runs, SIZE, cursor_line, large, viewing, window_bound};
use crate::front_end::Viewing;

/// The blocks laid out per line scrolled over, on top of the first
/// window: a line scrolled over brings at most one block into the
/// window (a block has at least one line), and twice that leaves room
/// for a window that slides a screen or two at a time.
const LAID_OUT_PER_LINE: usize = 2;

/// What has been laid out while scrolling, checked after every step.
struct Ledger {
    /// The blocks laid out and in the window ever since.
    kept: HashSet<usize>,
    /// The blocks laid out so far.
    laid_out: usize,
    /// The source lines the top line has moved over so far.
    scrolled: usize,
    /// The window at the last check.
    window: std::ops::Range<usize>,
}

impl Ledger {
    /// Checks what the view laid out since the last check:
    ///
    /// * A block laid out while it was in the window, and has stayed in
    ///   it since it was last laid out, is laid out twice: never.
    /// * Every block in the window was laid out since it last came into
    ///   it: the probe is told of what the window holds.
    /// * The window holds at most the bound.
    /// * The blocks laid out so far are at most the first window's bound
    ///   and [`LAID_OUT_PER_LINE`] per source line scrolled over.
    fn check(&mut self, view: &mut EventLoop, runs: &Runs, step: &str) {
        let bound = window_bound(SIZE.height);
        let window = view.view_mut().area().window();
        assert!(
            window.len() <= bound,
            "{step}: the window {window:?} holds at most {bound} blocks"
        );
        let laid_out = runs.take();
        let changed = window != self.window || !laid_out.is_empty();
        for run in laid_out {
            self.laid_out += run.len();
            for block in run {
                assert!(
                    !(self.kept.contains(&block) && window.contains(&block)),
                    "{step}: block {block} laid out again while it stayed in the window {window:?}"
                );
                self.kept.insert(block);
            }
        }
        if changed {
            self.kept.retain(|block| window.contains(block));
            if let Some(missing) = window.clone().find(|block| !self.kept.contains(block)) {
                panic!("{step}: block {missing} is in the window {window:?} but was not laid out");
            }
        }
        self.window = window;
        let allowed = bound + LAID_OUT_PER_LINE * self.scrolled;
        assert!(
            self.laid_out <= allowed,
            "{step}: {} blocks laid out, at most {allowed} allowed after {} lines",
            self.laid_out,
            self.scrolled
        );
    }
}

/// The source line of the top line on screen.
fn top_line(view: &mut EventLoop) -> usize {
    view.view_mut().area().top_source_line()
}

/// Scrolls by `count` of `unit` through the session, as its key does.
fn scroll(view: &mut EventLoop, unit: &str, count: i64) {
    view.session_mut()
        .dispatch("view.scroll", json!({"unit": unit, "count": count}))
        .unwrap();
}

/// Scrolls by `unit` from the top to the bottom and back, checking the
/// [`Ledger`] after every step.
fn scroll_down_and_back(unit: &str) {
    let (_tmp, large_path) = large();
    let (mut view, runs) = viewing(&large_path, SIZE, false);
    let mut ledger = Ledger {
        kept: HashSet::new(),
        laid_out: 0,
        scrolled: 0,
        window: 0..0,
    };
    ledger.check(&mut view, &runs, "the first frame");
    let rows = usize::from(SIZE.height) - 2;
    let mut top = top_line(&mut view);
    let mut cursor = cursor_line(&mut view);
    for (direction, count, end) in [("down", 1, LINES - rows + 1), ("up", -1, 1)] {
        loop {
            scroll(&mut view, unit, count);
            let now = top_line(&mut view);
            // A step that only walks the cursor to the margin does not
            // scroll; the end is a step that moves neither.
            if now == top {
                let at = cursor_line(&mut view);
                if at == cursor {
                    break;
                }
                cursor = at;
            }
            ledger.scrolled += now.abs_diff(top);
            top = now;
            let step = format!("{unit} {direction} to top line {now}");
            ledger.check(&mut view, &runs, &step);
        }
        assert_eq!(top, end, "scrolling {direction} by {unit} ends there");
    }
}

#[test]
fn scrolling_by_line_lays_each_block_out_once_while_it_is_in_the_window() {
    scroll_down_and_back("line");
}

#[test]
fn scrolling_by_half_page_lays_each_block_out_once_while_it_is_in_the_window() {
    scroll_down_and_back("half_page");
}

#[test]
fn scrolling_by_page_lays_each_block_out_once_while_it_is_in_the_window() {
    scroll_down_and_back("page");
}
