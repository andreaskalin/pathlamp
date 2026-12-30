//! The bitmap of an image is whole cells of the terminal (markdown 6,
//! images-in-the-terminal): the picture that fits its room, from the top left
//! corner on, and clear pixels right of it and below, in as few cells as hold
//! it. It is never stretched.

#![cfg(feature = "pictures")]

#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;
#[path = "../../../test-support/png_writer.rs"]
mod png_writer;

use pathlamp_draw::{MAX_BITMAP_SIDE, NotDrawn, image_bitmap};
use png_pixels::Pixels;
use png_writer::png;
use proptest::prelude::*;

const WIDE: (u32, u32) = (4096, 4096);

/// The pixels of the bitmap, whose size is as it is told.
#[track_caller]
fn made(bytes: &[u8], turn: u8, room: (u32, u32), cell: (u32, u32)) -> Pixels {
    let made = image_bitmap(bytes, turn, room, cell).unwrap_or_else(|why| panic!("{why:?}"));
    let pixels = png_pixels::read(&made.png).unwrap();
    let told = (made.width as usize, made.height as usize);
    assert_eq!((pixels.width, pixels.height), told, "of the PNG");
    pixels
}

/// Another colour at every pixel, none of them clear.
fn image(width: u32, height: u32) -> Vec<u8> {
    png(width, height, |x, y| [x as u8, y as u8, 200])
}

#[test]
fn a_picture_is_filled_up_to_whole_cells() {
    for (size, room, right) in [
        ((10, 20), WIDE, (10, 20)),
        ((3, 3), WIDE, (10, 20)),
        ((11, 21), WIDE, (20, 40)),
        ((95, 30), WIDE, (100, 40)),
        // 25 by 300 in its room.
        ((100, 1200), (800, 300), (30, 300)),
    ] {
        let bitmap = made(&image(size.0, size.1), 1, room, (10, 20));
        assert_eq!((bitmap.width, bitmap.height), right, "{size:?}");
    }
    // The room is for the picture as it is turned, and so are the cells.
    let bitmap = made(&image(30, 5), 6, WIDE, (10, 20));
    assert_eq!((bitmap.width, bitmap.height), (10, 40));
}

#[test]
fn what_is_added_is_clear_and_the_picture_is_as_it_was() {
    let bitmap = made(&image(13, 7), 1, WIDE, (10, 20));
    assert_eq!((bitmap.width, bitmap.height), (20, 20));
    for y in 0..20 {
        for x in 0..20 {
            let right = if x < 13 && y < 7 {
                [x as u8, y as u8, 200, 255]
            } else {
                [0; 4]
            };
            assert_eq!(bitmap.at(x, y), right, "({x}, {y})");
        }
    }
}

/// Of the cells that are whole within the longest side there may be, the picture
/// has the last pixel too.
#[test]
fn with_what_is_added_no_side_is_over_the_limit() {
    assert_eq!(MAX_BITMAP_SIDE, 4096, "the premise");
    let room = (9000, 9000);
    for (size, right) in [
        ((5000, 10), (4090, 20)),
        ((4095, 10), (4090, 20)),
        ((4090, 10), (4090, 20)),
        ((10, 5000), (10, 4080)),
        ((10, 4090), (10, 4080)),
    ] {
        let bitmap = made(&image(size.0, size.1), 1, room, (10, 20));
        assert_eq!((bitmap.width, bitmap.height), right, "{size:?}");
        let last = if size.0 > size.1 {
            (right.0 - 1, 0)
        } else {
            (0, right.1 - 1)
        };
        assert_ne!(bitmap.at(last.0, last.1), [0; 4], "{size:?}");
    }
}

/// A cell is the least there is of a bitmap, so one over the longest side,
/// wide or high, leaves no bitmap to make.
#[test]
fn a_cell_over_the_longest_side_is_too_large() {
    let file = image(3, 3);
    for cell in [(MAX_BITMAP_SIDE + 1, 20), (10, MAX_BITMAP_SIDE + 1)] {
        let why = image_bitmap(&file, 1, WIDE, cell).map(|made| (made.width, made.height));
        assert_eq!(why, Err(NotDrawn::TooLarge), "{cell:?}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// What is right in cells of one pixel, `tests/image_bitmap.rs` says.
    #[test]
    fn it_is_the_picture_without_cells_in_the_fewest_cells(
        width in 1u32..200,
        height in 1u32..200,
        turn in 1u8..=8,
        room in (0u32..300, 0u32..300),
        cell in (1u32..40, 1u32..60),
    ) {
        let file = image(width, height);
        let picture = made(&file, turn, room, (1, 1));
        let bitmap = made(&file, turn, room, cell);
        let whole = |side: usize, cell: u32| side.next_multiple_of(cell as usize);
        let right = (whole(picture.width, cell.0), whole(picture.height, cell.1));
        prop_assert_eq!((bitmap.width, bitmap.height), right);
        for y in 0..bitmap.height {
            for x in 0..bitmap.width {
                let is_in = x < picture.width && y < picture.height;
                let right = if is_in { picture.at(x, y) } else { [0; 4] };
                prop_assert_eq!(bitmap.at(x, y), right, "({}, {})", x, y);
            }
        }
    }
}
