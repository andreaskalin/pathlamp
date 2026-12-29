//! An image file as a bitmap: each kind gives the pixels expected.
//!
//! The files of `tests/images` were written by Pillow 12.1, those that Pillow
//! cannot write put together from what it wrote; see `make.py` there.

#![cfg(feature = "pictures")]

#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;

use pathlamp_draw::image_bitmap;
use png_pixels::Pixels;

/// A room that makes nothing here smaller.
const WIDE: (u32, u32) = (4096, 4096);

/// The six colours of the files of 3 by 2.
const RGB: [[u8; 3]; 6] = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
    [0, 255, 255],
    [255, 0, 255],
];

fn opaque([red, green, blue]: [u8; 3]) -> [u8; 4] {
    [red, green, blue, 255]
}

fn grey(level: u8) -> [u8; 4] {
    [level, level, level, 255]
}

#[track_caller]
fn shown(bytes: &[u8], turn: u8, room: (u32, u32)) -> Pixels {
    let made = image_bitmap(bytes, turn, room).unwrap_or_else(|why| panic!("{why:?}"));
    let pixels = png_pixels::read(&made.png).unwrap();
    let size = (made.width as usize, made.height as usize);
    assert_eq!((pixels.width, pixels.height), size);
    pixels
}

/// The pixels of a file of `width` by `height` that are expected.
#[track_caller]
fn gives(file: &str, bytes: &[u8], (width, height): (usize, usize), pixels: &[[u8; 4]]) {
    let found = shown(bytes, 1, WIDE);
    assert_eq!((found.width, found.height), (width, height), "{file}");
    assert_eq!(found.pixels, pixels, "{file}");
}

/// As [`gives`], where the colour of a pixel that is not seen at all is any.
#[track_caller]
fn gives_seen(file: &str, bytes: &[u8], size: (usize, usize), pixels: &[[u8; 4]]) {
    let found = shown(bytes, 1, WIDE);
    assert_eq!((found.width, found.height), size, "{file}");
    let seen = |pixel: &[u8; 4]| if pixel[3] == 0 { [0; 4] } else { *pixel };
    let found: Vec<[u8; 4]> = found.pixels.iter().map(seen).collect();
    let right: Vec<[u8; 4]> = pixels.iter().map(seen).collect();
    assert_eq!(found, right, "{file}");
}

#[test]
fn a_png_of_each_kind_gives_its_pixels() {
    let six = RGB.map(opaque);
    gives("rgb", include_bytes!("images/rgb.png"), (3, 2), &six);
    let interlaced = include_bytes!("images/interlaced.png");
    gives("interlaced", interlaced, (3, 2), &six);
    let levels = [0, 50, 100, 150, 200, 250].map(grey);
    gives("grey", include_bytes!("images/grey.png"), (3, 2), &levels);
    let mut clear = levels;
    clear[2][3] = 0;
    let file = include_bytes!("images/grey-clear.png");
    gives_seen("grey with a clear level", file, (3, 2), &clear);
    let mut palette = six;
    palette[2][3] = 0;
    let file = include_bytes!("images/palette.png");
    gives_seen("palette", file, (3, 2), &palette);
    // The high byte of each of 0, 0x1234, 0x8000, 0xABCD, 0xFF00 and 0xFFFF.
    let high = [0, 0x12, 0x80, 0xAB, 0xFF, 0xFF].map(grey);
    let file = include_bytes!("images/sixteen.png");
    gives("16 bits", file, (3, 2), &high);
}

#[test]
fn the_alpha_of_a_png_is_kept() {
    let six: [[u8; 4]; 6] = std::array::from_fn(|at| {
        let [red, green, blue] = RGB[at];
        [red, green, blue, 50 * at as u8]
    });
    let file = include_bytes!("images/rgba.png");
    gives_seen("rgba", file, (3, 2), &six);
    let greys: [[u8; 4]; 6] = std::array::from_fn(|at| {
        let level = 10 * at as u8;
        [level, level, level, 40 * at as u8]
    });
    let file = include_bytes!("images/grey-alpha.png");
    gives_seen("grey with alpha", file, (3, 2), &greys);
}

/// The pixels of `rgb.png`, whose two rows are 0 1 2 and 3 4 5, as each turn
/// of EXIF shows them.
#[test]
fn each_turn_of_exif_is_applied() {
    let file = include_bytes!("images/rgb.png");
    let turns: [(u8, (usize, usize), [usize; 6]); 8] = [
        (1, (3, 2), [0, 1, 2, 3, 4, 5]),
        // Mirrored.
        (2, (3, 2), [2, 1, 0, 5, 4, 3]),
        // Upside down.
        (3, (3, 2), [5, 4, 3, 2, 1, 0]),
        (4, (3, 2), [3, 4, 5, 0, 1, 2]),
        // Laid on its side: 5 about one diagonal, 7 about the other, 6 a
        // quarter to the right and 8 to the left.
        (5, (2, 3), [0, 3, 1, 4, 2, 5]),
        (6, (2, 3), [3, 0, 4, 1, 5, 2]),
        (7, (2, 3), [5, 2, 4, 1, 3, 0]),
        (8, (2, 3), [2, 5, 1, 4, 0, 3]),
    ];
    for (turn, size, order) in turns {
        let found = shown(file, turn, WIDE);
        assert_eq!((found.width, found.height), size, "turn {turn}");
        let right = order.map(|at| opaque(RGB[at]));
        assert_eq!(found.pixels, right, "turn {turn}");
    }
    for other in [0, 9, 255] {
        assert_eq!(shown(file, other, WIDE), shown(file, 1, WIDE), "{other}");
    }
}
