//! The reader of PNGs that the tests of a formula's bitmap look with
//! (`test-support/png_pixels.rs`): three files with the same pixels, which
//! another program wrote (Python's zlib), one for each form of deflate, with
//! every filter in each.

#[path = "../../../test-support/png_pixels.rs"]
mod png_pixels;

use png_pixels::{Extent, read, size};

const FILES: [(&str, &[u8]); 3] = [
    ("stored", include_bytes!("png_pixels/stored.png")),
    ("fixed", include_bytes!("png_pixels/fixed.png")),
    ("dynamic", include_bytes!("png_pixels/dynamic.png")),
];

/// What the files were made from.
fn pixel(x: usize, y: usize) -> [u8; 4] {
    let opaque = match (x / 5 + y / 2) % 2 {
        1 => 255,
        _ if x.is_multiple_of(3) => 128,
        _ => 0,
    };
    [(x * 6) as u8, (y * 25) as u8, (x * y) as u8, opaque]
}

#[test]
fn every_pixel_is_read_in_every_form() {
    for (name, png) in FILES {
        assert_eq!(size(png), Ok((40, 10)), "{name}");
        let read = read(png).unwrap_or_else(|wrong| panic!("{name}: {wrong}"));
        assert_eq!((read.width, read.height), (40, 10), "{name}");
        for y in 0..10 {
            for x in 0..40 {
                assert_eq!(read.at(x, y), pixel(x, y), "{name} ({x}, {y})");
            }
        }
    }
}

#[test]
fn an_extent_holds_the_pixels_asked_for() {
    let read = read(FILES[0].1).unwrap();
    let only = |of: [u8; 4]| read.extent(|pixel| pixel == of);
    let one = Extent {
        left: 7,
        top: 3,
        right: 7,
        bottom: 3,
    };
    assert_eq!(only(pixel(7, 3)), Some(one));
    assert_eq!((one.width(), one.height()), (1, 1));
    assert_eq!(only([1, 2, 3, 4]), None);
    let all = read.extent(|_| true).unwrap();
    assert_eq!((all.width(), all.height()), (40, 10));
}

#[test]
fn a_file_that_is_cut_off_or_no_png_is_an_error() {
    let (_, png) = FILES[2];
    for end in 0..png.len() {
        assert!(read(&png[..end]).is_err(), "{end}");
    }
    assert!(read(&[png, b"x"].concat()).is_err());
    assert!(read(b"GIF89a").is_err());
}
