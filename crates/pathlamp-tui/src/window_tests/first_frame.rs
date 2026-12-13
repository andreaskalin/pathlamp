//! Opening the large document lays out a window of blocks, bounded by
//! the screen, not by the file, and the first frame comes at once.

use std::time::{Duration, Instant};

use super::{SIZE, large, rows, text_of, viewing, window_bound};
use crate::front_end::Viewing;

/// How long the first frame may take, unoptimised: a guard against a
/// pathological slowdown only, as large-files' 20 s is. What the story
/// asks is measured in blocks.
const FIRST_FRAME: Duration = Duration::from_secs(20);

#[test]
fn the_first_frame_lays_out_a_window_of_blocks_not_the_file() {
    let (_tmp, path) = large();
    let start = Instant::now();
    let (mut view, runs) = viewing(&path, SIZE, false);
    let elapsed = start.elapsed();
    let laid_out = runs.take();
    let blocks: usize = laid_out.iter().map(ExactSizeIterator::len).sum();
    assert!(
        blocks <= window_bound(SIZE.height),
        "the first frame laid out {blocks} blocks, at most {} allowed: {laid_out:?}",
        window_bound(SIZE.height)
    );
    assert!(
        elapsed < FIRST_FRAME,
        "the first frame took {elapsed:?}, more than {FIRST_FRAME:?}"
    );
    assert_eq!(rows(&mut view)[1].trim_end(), text_of(1));
    let window = view.view_mut().area().window();
    assert_eq!(window.start, 0, "the window starts at the top: {window:?}");
    assert!(
        window.len() <= window_bound(SIZE.height),
        "the window {window:?} holds at most {} blocks",
        window_bound(SIZE.height)
    );
}
