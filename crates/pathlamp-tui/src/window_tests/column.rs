//! The column cursor on the large document lays out a window, not the
//! file: `view.column enabled=true`, `view.cursor line=99999 col=3` and
//! the column motions by key across the window's edge (`j` and `w`
//! repeated past three screens, `b` back past three screens) each land
//! on the offset today's view lands on, and after every step the window
//! is within the bound and the blocks laid out in total are bounded by
//! the lines moved over, not by the file.
//!
//! Where today's view lands is worked out from the fixture: every line
//! is `L<n>x line <n> of the large text fixture`, eight words of letters
//! and digits between single spaces, and no line wraps on the 80 columns
//! of [`SIZE`], so `j` keeps the column on the next source line, `w`
//! goes to the next word's first character (the next line's first word
//! after a line's last) and `b` to the previous word's (or the start of
//! the word the cursor is in). This is what today's view does: the
//! offsets were checked against it, with the whole document laid out.

use serde_json::{Value, json};

use super::{
    EventLoop, LINES, Runs, SIZE, assert_bounded, feed, laid_out, large, line_start, ok, text_of,
    viewing, window_bound,
};

/// The blocks laid out per source line the cursor moves over, on top of
/// a window per jump, as `scrolling.rs` allows for scrolling.
const LAID_OUT_PER_LINE: usize = 2;

/// The offset of the first character of each word of source line
/// `line`.
fn word_starts(line: usize) -> Vec<usize> {
    let start = line_start(line);
    let text = text_of(line);
    let bytes = text.as_bytes();
    (0..bytes.len())
        .filter(|&i| bytes[i] != b' ' && (i == 0 || bytes[i - 1] == b' '))
        .map(|i| start + i)
        .collect()
}

/// The source line, from 1, that offset `offset` is on.
fn line_of(offset: usize) -> usize {
    let (mut low, mut high) = (1, LINES);
    while low < high {
        let mid = (low + high).div_ceil(2);
        if line_start(mid) <= offset {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    low
}

/// Where `w` goes from `offset`: the first word start after it.
fn next_word(offset: usize) -> usize {
    let line = line_of(offset);
    word_starts(line)
        .into_iter()
        .find(|&start| start > offset)
        .or_else(|| (line < LINES).then(|| line_start(line + 1)))
        .unwrap_or(offset)
}

/// Where `b` goes from `offset`: the last word start before it.
fn previous_word(offset: usize) -> usize {
    let line = line_of(offset);
    word_starts(line)
        .into_iter()
        .rev()
        .find(|&start| start < offset)
        .or_else(|| (line > 1).then(|| *word_starts(line - 1).last().unwrap()))
        .unwrap_or(offset)
}

/// The column cursor as `view.cursor` reports it: its source line and
/// its offset.
fn column_at(view: &mut EventLoop) -> (u64, u64) {
    let cursor = ok(view, "view.cursor", json!({}));
    let at = |field: &str| {
        cursor[field]
            .as_u64()
            .unwrap_or_else(|| panic!("view.cursor has no {field}: {cursor}"))
    };
    (at("line"), at("offset"))
}

/// What the test has let the view lay out, checked after every step.
struct Budget {
    runs: Runs,
    /// The blocks laid out so far.
    laid_out: usize,
    /// What may have been laid out so far: a window per jump, and
    /// [`LAID_OUT_PER_LINE`] per source line moved over.
    allowed: usize,
    /// The cursor's source line at the last check.
    line: usize,
}

impl Budget {
    fn new(runs: Runs) -> Self {
        Budget {
            runs,
            laid_out: 0,
            allowed: window_bound(SIZE.height),
            line: 1,
        }
    }

    /// Allows a window more, for a jump.
    fn jump(&mut self) {
        self.allowed += window_bound(SIZE.height);
    }

    /// Checks the step `what` that left the column cursor at `offset`
    /// (`want`) on its line: it is where today's view puts it, the
    /// window is within the bound and holds it, and no more has been
    /// laid out than allowed.
    fn check(&mut self, view: &mut EventLoop, want: usize, what: &str) {
        let line = line_of(want);
        assert_eq!(
            column_at(view),
            (line as u64, want as u64),
            "{what}: the column cursor's line and offset"
        );
        assert_bounded(view, SIZE.height, what);
        self.allowed += LAID_OUT_PER_LINE * line.abs_diff(self.line);
        self.line = line;
        self.laid_out += laid_out(&self.runs);
        assert!(
            self.laid_out <= self.allowed,
            "{what}: {} blocks laid out, at most {} allowed",
            self.laid_out,
            self.allowed
        );
    }
}

/// Feeds `key` `times` times, checking after each that the column
/// cursor went where `motion` says from where it was.
fn repeat(
    view: &mut EventLoop,
    budget: &mut Budget,
    key: &str,
    times: usize,
    mut offset: usize,
    motion: impl Fn(usize) -> usize,
) -> usize {
    for i in 1..=times {
        feed(view, key);
        offset = motion(offset);
        budget.check(view, offset, &format!("{key} #{i}"));
    }
    offset
}

/// Three screens of the document's rows, and a few lines more.
fn past_three_screens() -> usize {
    3 * (usize::from(SIZE.height) - 2) + 5
}

#[test]
fn the_column_cursor_and_its_motions_across_the_window_edge_land_where_today_does() {
    let (_tmp, large_path) = large();
    let (mut view, runs) = viewing(&large_path, SIZE, false);
    let mut budget = Budget::new(runs);
    let on: Value = ok(&mut view, "view.column", json!({"enabled": true}));
    assert_eq!(on["enabled"], json!(true), "{on}");
    budget.check(&mut view, 0, "view.column enabled=true");

    // `j` down past three screens, keeping column 1.
    let lines = past_three_screens();
    let mut offset = repeat(&mut view, &mut budget, "j", lines, 0, |offset| {
        line_start(line_of(offset) + 1)
    });
    assert_eq!(line_of(offset), 1 + lines);

    // `w` over three screens of words, eight to a line.
    offset = repeat(
        &mut view,
        &mut budget,
        "w",
        8 * past_three_screens(),
        offset,
        next_word,
    );
    assert_eq!(line_of(offset), 1 + 2 * lines, "w went past three screens");

    // A line far away, by `view.cursor`: a jump.
    budget.jump();
    ok(&mut view, "view.cursor", json!({"line": 99_999, "col": 3}));
    offset = line_start(99_999) + 2;
    budget.check(&mut view, offset, "view.cursor line=99999 col=3");

    // `j` to the last line, keeping column 3, and at the last line `j`
    // does nothing.
    feed(&mut view, "j");
    offset = line_start(LINES) + 2;
    budget.check(&mut view, offset, "j to the last line");
    feed(&mut view, "j");
    budget.check(&mut view, offset, "j at the last line");

    // `b` back past three screens of words.
    offset = repeat(
        &mut view,
        &mut budget,
        "b",
        8 * past_three_screens() + 1,
        offset,
        previous_word,
    );
    assert!(
        line_of(offset) < LINES - past_three_screens() + 5,
        "b went back past three screens"
    );
}
