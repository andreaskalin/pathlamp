//! An image file as a bitmap: each kind gives the pixels expected.
//!
//! The files of `tests/images` were written by Pillow 12.1, those that Pillow
//! cannot write put together from what it wrote; see `make.py` there.

#![cfg(feature = "pictures")]

#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;

use pathlamp_draw::{MAX_BITMAP_SIDE, NotDrawn, image_bitmap};
use png_pixels::Pixels;
use proptest::prelude::*;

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
    let made = image_bitmap(bytes, turn, room, (1, 1)).unwrap_or_else(|why| panic!("{why:?}"));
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

/// The first pictures of files of 5 by 4 whose first frame, of 3 by 2, is at
/// (`left`, `top`): nothing round it.
fn framed((left, top): (usize, usize), size: (usize, usize)) -> Vec<[u8; 4]> {
    let mut pixels = vec![[0; 4]; size.0 * size.1];
    for (at, colour) in RGB.into_iter().enumerate() {
        let (x, y) = (left + at % 3, top + at / 3);
        if x < size.0 && y < size.1 {
            pixels[y * size.0 + x] = opaque(colour);
        }
    }
    pixels
}

#[test]
fn a_gif_gives_its_first_frame_at_its_place_on_a_clear_background() {
    let six = RGB.map(opaque);
    gives("plain", include_bytes!("images/plain.gif"), (3, 2), &six);
    // The first pixel of the frame has the colour that is clear.
    let mut right = framed((1, 1), (5, 4));
    right[5 + 1] = [0; 4];
    let file = include_bytes!("images/offset.gif");
    gives_seen("offset", file, (5, 4), &right);
    // What is outside the screen of the file is cut off.
    let mut small = file.to_vec();
    small[6..10].copy_from_slice(&[3, 0, 2, 0]);
    let mut right = framed((1, 1), (3, 2));
    right[3 + 1] = [0; 4];
    gives_seen("outside", &small, (3, 2), &right);
}

#[test]
fn an_interlaced_gif_gives_its_rows_in_order() {
    let found = shown(include_bytes!("images/interlaced.gif"), 1, WIDE);
    assert_eq!((found.width, found.height), (2, 16));
    for (at, pixel) in found.pixels.iter().enumerate() {
        let row = (at / 2) as u8;
        assert_eq!(*pixel, [row * 16, 0, 255 - row * 16, 255], "row {row}");
    }
}

/// A file of 32 by 8, four flat blocks side by side, is near `colours`, which
/// are what Pillow reads of it.
#[track_caller]
fn blocks(file: &str, bytes: &[u8], colours: [[u8; 3]; 4]) {
    let found = shown(bytes, 1, WIDE);
    assert_eq!((found.width, found.height), (32, 8), "{file}");
    for (block, colour) in colours.into_iter().enumerate() {
        let pixel = found.at(8 * block + 4, 4);
        let mut both = pixel.iter().zip(opaque(colour));
        let near = both.all(|(&found, right)| found.abs_diff(right) <= 3);
        assert!(near, "{file}, block {block}: {pixel:?}, not {colour:?}");
    }
}

#[test]
fn a_jpeg_of_each_kind_gives_its_pixels() {
    let colours = [[200, 30, 39], [30, 179, 59], [40, 50, 210], [220, 209, 29]];
    blocks("colour", include_bytes!("images/colour.jpg"), colours);
    let file = include_bytes!("images/subsampled.jpg");
    blocks("subsampled", file, colours);
    let file = include_bytes!("images/progressive.jpg");
    blocks("progressive", file, colours);
    let greys = [20, 90, 160, 230].map(|level| [level; 3]);
    blocks("grey", include_bytes!("images/grey.jpg"), greys);
}

/// Adobe writes the inks the other way round, and YCCK is its own.
#[test]
fn a_jpeg_of_inks_gives_their_colours() {
    let colours = [[0, 255, 255], [255, 0, 255], [215, 215, 0], [117, 107, 97]];
    blocks("cmyk", include_bytes!("images/cmyk.jpg"), colours);
    let file = include_bytes!("images/cmyk-progressive.jpg");
    blocks("progressive cmyk", file, colours);
    let colours = [[77, 255, 30], [0, 47, 227], [151, 0, 0], [0, 49, 0]];
    blocks("ycck", include_bytes!("images/ycck.jpg"), colours);
}

#[test]
fn a_webp_of_each_kind_gives_its_pixels() {
    let six = RGB.map(opaque);
    let file = include_bytes!("images/lossless.webp");
    gives("lossless", file, (3, 2), &six);
    let clear: [[u8; 4]; 6] = std::array::from_fn(|at| {
        let [red, green, blue] = RGB[at];
        [red, green, blue, 50 * at as u8 + 5]
    });
    let file = include_bytes!("images/lossless-alpha.webp");
    gives("lossless with alpha", file, (3, 2), &clear);
    let colours = [[200, 30, 39], [30, 179, 61], [40, 50, 210], [219, 210, 29]];
    blocks("lossy", include_bytes!("images/lossy.webp"), colours);
    let found = shown(include_bytes!("images/lossy-alpha.webp"), 1, WIDE);
    assert_eq!((found.width, found.height), (32, 8));
    for (block, alpha) in [255, 128, 0, 60].into_iter().enumerate() {
        let pixel = found.at(8 * block + 4, 4);
        assert_eq!(pixel[3], alpha, "block {block}");
        let colour = if alpha == 0 { [0; 3] } else { colours[block] };
        let near = pixel.iter().zip(colour);
        let mut near = near.map(|(&found, right)| found.abs_diff(right));
        assert!(near.all(|off| off <= 3), "block {block}: {pixel:?}");
    }
}

/// The frame is at (2, 2) of 6 by 4, on a background the file says is white.
#[test]
fn an_animated_webp_gives_its_first_frame_at_its_place_on_a_clear_background() {
    let right = framed((2, 2), (6, 4));
    let file = include_bytes!("images/offset.webp");
    gives_seen("without the flag of alpha", file, (6, 4), &right);
    let file = include_bytes!("images/offset-alpha.webp");
    gives_seen("with it", file, (6, 4), &right);
}

#[test]
fn a_file_of_another_kind_is_unsupported() {
    for bytes in [&b""[..], b"BM\0\0", b"<svg/>", b"RIFF\0\0\0\0WAVE"] {
        let given = image_bitmap(bytes, 1, WIDE, (1, 1));
        assert_eq!(given, Err(NotDrawn::Unsupported), "{bytes:?}");
    }
}

/// A PNG of `width` by `height` pixels of red, green, blue and alpha.
fn png_of((width, height): (u32, u32), pixels: &[[u8; 4]]) -> Vec<u8> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(pixels.as_flattened()).unwrap();
    writer.finish().unwrap();
    file
}

#[test]
fn a_pixel_is_the_average_of_the_area_it_covers() {
    let row = |pixels: &[[u8; 4]]| png_of((pixels.len() as u32, 1), pixels);
    let halves = shown(&row(&[grey(0), grey(255)]), 1, (1, 1));
    assert_eq!(halves.pixels, [grey(128)]);
    // The middle one of three is half in each of two.
    let thirds = shown(&row(&[grey(0), grey(90), grey(180)]), 1, (2, 1));
    assert_eq!(thirds.pixels, [grey(30), grey(150)]);
    let square = png_of((2, 2), &[grey(10), grey(20), grey(30), grey(60)]);
    assert_eq!(shown(&square, 1, (1, 1)).pixels, [grey(30)]);
}

/// The green of a pixel that is not seen gives no rim.
#[test]
fn what_is_clear_gives_no_colour() {
    let file = png_of((2, 1), &[[255, 0, 0, 255], [0, 255, 0, 0]]);
    assert_eq!(shown(&file, 1, (1, 1)).pixels, [[255, 0, 0, 128]]);
    let file = png_of((2, 1), &[[200, 0, 0, 30], [0, 0, 100, 90]]);
    assert_eq!(shown(&file, 1, (1, 1)).pixels, [[50, 0, 75, 60]]);
    let file = png_of((2, 1), &[[1, 2, 3, 0], [4, 5, 6, 0]]);
    assert_eq!(shown(&file, 1, (1, 1)).pixels, [[0; 4]]);
}

fn size_of(width: u32, height: u32, turn: u8, room: (u32, u32)) -> (usize, usize) {
    let pixels = vec![grey(7); (width * height) as usize];
    let found = shown(&png_of((width, height), &pixels), turn, room);
    (found.width, found.height)
}

#[test]
fn an_image_is_made_to_fit_its_room_and_never_larger() {
    assert_eq!(size_of(100, 50, 1, (10, 10)), (10, 5));
    assert_eq!(size_of(50, 100, 1, (10, 10)), (5, 10));
    // Turned before it is fitted.
    assert_eq!(size_of(100, 50, 6, (10, 10)), (5, 10));
    assert_eq!(size_of(100, 50, 6, (40, 1000)), (40, 80));
    assert_eq!(size_of(8, 6, 1, (1000, 1000)), (8, 6));
    assert_eq!(size_of(3, 1000, 1, (100, 100)), (1, 100));
    assert_eq!(size_of(1000, 3, 1, (100, 100)), (100, 1));
    assert_eq!(size_of(30, 20, 1, (0, 0)), (1, 1));
    let side = MAX_BITMAP_SIDE;
    let long = size_of(side + 904, 2, 1, (u32::MAX, u32::MAX));
    assert_eq!(long, (side as usize, 2));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Within the room and the image, at least a pixel each way, and each side
    /// within half a pixel of what keeps the proportions.
    #[test]
    fn a_picture_keeps_its_proportions_within_its_room(
        width in 1u32..300,
        height in 1u32..300,
        turn in 1u8..=8,
        room in (0u32..400, 0u32..400),
    ) {
        let (found_width, found_height) = size_of(width, height, turn, room);
        let (wide, high) = if turn > 4 { (height, width) } else { (width, height) };
        prop_assert!(found_width <= (room.0.max(1) as usize).min(wide as usize));
        prop_assert!(found_height <= (room.1.max(1) as usize).min(high as usize));
        let part = |side: u32, room: u32| f64::from(room.max(1)) / f64::from(side);
        let scale = part(wide, room.0).min(part(high, room.1)).min(1.0);
        for (found, whole) in [(found_width, wide), (found_height, high)] {
            let right = (f64::from(whole) * scale).max(1.0);
            // A half, which is rounded up, may be off by a hair here.
            prop_assert!((found as f64 - right).abs() <= 0.500_001, "{found}, not {right}");
        }
    }
}

/// A colour profile, EXIF and XMP are chunks of their own, before and after
/// the picture.
#[test]
fn a_webp_with_all_that_comes_beside_a_picture_is_read() {
    let files: [&[u8]; 4] = [
        include_bytes!("images/about-lossy.webp"),
        include_bytes!("images/about-lossless.webp"),
        include_bytes!("images/about-moving-lossy.webp"),
        include_bytes!("images/about-moving-lossless.webp"),
    ];
    for file in files {
        let found = pathlamp_draw::image_bitmap(file, 1, WIDE, (1, 1));
        assert!(found.is_ok(), "{:?}", found.err());
    }
}
