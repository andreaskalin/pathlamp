//! What the terminal keeps of the pictures, counted as it counts, and a
//! cell size that is none.

use pathlamp_term::CellSize;

use crate::bench::{Bench, part, picture, whole};

#[test]
fn a_cell_without_a_width_or_a_height_shows_nothing() {
    for (width, height) in [(0, 20), (10, 0), (0, 0)] {
        let mut bench = Bench::new();
        bench.caps.cell_size = Some(CellSize { width, height });
        let bytes = bench.show(&[whole(&picture(10, 5, 900), 0, 2)]);
        assert!(!bytes.contains("\x1b_G"), "{width}x{height}: {bytes:?}");
    }
}

/// A terminal keeps pixels, not PNGs, and kitty keeps 320 MB of them:
/// the pictures here have 14.7 MB each and 900 bytes as a PNG.
#[test]
fn a_picture_the_terminal_has_dropped_for_its_pixels_is_sent_again() {
    let mut bench = Bench::new();
    let photos: Vec<_> = (0..30).map(|n| picture(198, 93, 900 + n)).collect();
    let top = |photo| part(photo, (0, 0), (0, 0), (40, 12));
    for photo in &photos {
        bench.show_and_send(&[top(photo)]);
    }
    let begun = bench.terminal.transfers();
    bench.show_and_send(&[top(&photos[0])]);
    assert_eq!(
        bench.terminal.transfers(),
        begun + 1,
        "placed without being sent"
    );
}

/// Eleven of them are 155 MB, twelve 169 (of 1024 * 1024 bytes, as the
/// 64 MB of PNGs).
#[test]
fn at_most_160_mb_of_pixels_are_kept_of_what_is_not_shown() {
    let mut bench = Bench::new();
    let photos: Vec<_> = (0..13).map(|n| picture(198, 93, 900 + n)).collect();
    let top = |photo| part(photo, (0, 0), (0, 0), (10, 5));
    let kept = |bench: &Bench| {
        let kept = photos
            .iter()
            .filter(|photo| bench.terminal.has(photo.png()));
        kept.count()
    };
    for (n, photo) in photos.iter().enumerate() {
        bench.show_and_send(&[top(photo)]);
        assert_eq!(kept(&bench), (n + 1).min(11));
    }
    // What is shown stays, however much it is.
    let all: Vec<_> = photos.iter().map(top).collect();
    bench.show(&all);
    bench.send_all();
    assert_eq!(kept(&bench), 13);
    bench.shows(&all);
}
