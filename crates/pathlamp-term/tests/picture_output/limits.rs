//! What the terminal keeps of the pictures, counted as it counts, and a
//! cell size that is none.

use pathlamp_term::CellSize;
use pathlamp_term::pictures::{Next, Picture};

use crate::bench::{Bench, part, picture, picture_for, whole};
use crate::png;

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

/// Two pictures that together are just what the store may keep, of
/// pixels or of PNG bytes, are both kept.
#[test]
fn pictures_that_just_fill_the_store_are_both_kept() {
    const HALF_OF_THE_PNGS: usize = 32 * 1024 * 1024;
    let square = CellSize {
        width: 16,
        height: 16,
    };
    // 5120 by 4096 pixels of four bytes are 80 MB.
    let by_pixels = [900, 901].map(|length| picture_for(square, 320, 256, length));
    // The PNG is longer than its noise by what wraps it.
    let wrapping = png::noise(100, 100, HALF_OF_THE_PNGS, 0).len() - HALF_OF_THE_PNGS;
    let by_png = [0, 1].map(|seed| {
        let png = png::noise(100, 100, HALF_OF_THE_PNGS - wrapping, seed);
        assert_eq!(png.len(), HALF_OF_THE_PNGS);
        Picture::new(png, 100, 100)
    });
    for (cell, photos) in [(square, by_pixels), (crate::bench::CELL, by_png)] {
        let mut bench = Bench::new();
        bench.caps.cell_size = Some(cell);
        bench
            .terminal
            .set_cell((cell.width.into(), cell.height.into()));
        for photo in &photos {
            bench.show_and_send(&[part(photo, (0, 0), (0, 0), (10, 5))]);
        }
        for photo in &photos {
            assert!(bench.terminal.has(photo.png()), "{photo:?}");
        }
    }
}

#[test]
fn a_picture_is_shown_for_debugging_by_its_size_and_not_its_bytes() {
    let picture = Picture::new(vec![7; 3], 20, 40);
    assert_eq!(format!("{picture:?}"), "Picture(20x40, 3 bytes)");
}

/// The commands for this many places are more than a turn writes; they
/// go with the last chunk, and are written all the same.
#[test]
fn a_command_longer_than_a_turn_is_written_in_one() {
    let mut bench = Bench::new();
    let photo = picture(10, 5, 900);
    let many: Vec<_> = (0..1200u16)
        .map(|n| part(&photo, (n % 60, n / 60), (0, 0), (1, 1)))
        .collect();
    bench.show(&many);
    let (bytes, next) = bench.try_send();
    assert!(bytes.len() > 64 * 1024, "{} bytes", bytes.len());
    assert_ne!(next.unwrap(), Next::Now);
    bench.shows(&many);
}
