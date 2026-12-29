//! An image made smaller: each pixel the average of the area it covers.

use super::source::Source;
use super::turn::Turn;
use crate::MAX_BITMAP_SIDE;

/// The size of what is `width` by `height` in `room`: never larger than
/// either, with its proportions to a pixel and a pixel at least each way.
pub(super) fn fitted((width, height): (u32, u32), room: (u32, u32)) -> (u32, u32) {
    let (most_wide, most_high) = (
        room.0.clamp(1, MAX_BITMAP_SIDE),
        room.1.clamp(1, MAX_BITMAP_SIDE),
    );
    if width <= most_wide && height <= most_high {
        return (width, height);
    }
    // `side` when the other side, `long`, is made `most`; to the nearest.
    let part = |side: u32, most: u32, long: u32| {
        let made = (u64::from(side) * u64::from(most) + u64::from(long) / 2) / u64::from(long);
        (made as u32).max(1)
    };
    if u64::from(most_wide) * u64::from(height) <= u64::from(most_high) * u64::from(width) {
        (most_wide, part(height, most_wide, width))
    } else {
        (part(width, most_high, height), most_high)
    }
}

/// The pixels of the source, of `from` on a side, that pixel `at` of `to`
/// covers, each with how much of it, in `to`ths.
fn covered(at: u32, from: u32, to: u32) -> impl Iterator<Item = (u32, u64)> + Clone {
    let (from, to) = (u64::from(from), u64::from(to));
    let (start, end) = (u64::from(at) * from, (u64::from(at) + 1) * from);
    (start / to..end.div_ceil(to)).map(move |pixel| {
        let weight = ((pixel + 1) * to).min(end) - (pixel * to).max(start);
        (pixel as u32, weight)
    })
}

/// The average of `source` over the area of the pixel (`x`, `y`) of `to`. The
/// colours are weighed by their alpha, so that what is clear gives none.
fn average(source: &Source, (x, y): (u32, u32), to: (u32, u32)) -> [u8; 4] {
    let across = covered(x, source.width, to.0);
    let mut colours = [0u64; 3];
    let mut alphas = 0;
    for (row, high) in covered(y, source.height, to.1) {
        for (column, wide) in across.clone() {
            let [red, green, blue, alpha] = source.pixel(column, row);
            let weight = u64::from(alpha) * wide * high;
            alphas += weight;
            for (sum, colour) in colours.iter_mut().zip([red, green, blue]) {
                *sum += u64::from(colour) * weight;
            }
        }
    }
    // The weights of an area add up to the pixels of the source.
    let area = u64::from(source.width) * u64::from(source.height);
    let nearest = |sum: u64, of: u64| ((sum + of / 2) / of.max(1)) as u8;
    let [red, green, blue] = colours.map(|sum| nearest(sum, alphas));
    [red, green, blue, nearest(alphas, area)]
}

/// The pixels of `source`, turned and made to fit `room`, with their size.
pub(super) fn turned(source: &Source, turn: Turn, room: (u32, u32)) -> (Vec<u8>, u32, u32) {
    let (width, height) = fitted(turn.sides((source.width, source.height)), room);
    // The size in the direction the file is stored in.
    let stored = turn.sides((width, height));
    let mut pixels = vec![0; width as usize * height as usize * 4];
    for y in 0..stored.1 {
        for x in 0..stored.0 {
            let (across, down) = turn.shown((x, y), stored);
            let at = (down as usize * width as usize + across as usize) * 4;
            pixels[at..at + 4].copy_from_slice(&average(source, (x, y), stored));
        }
    }
    (pixels, width, height)
}
