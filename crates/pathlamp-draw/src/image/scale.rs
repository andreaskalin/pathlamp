//! An image made smaller: each pixel the average of the area it covers.

use super::source::Source;
use super::turn::Turn;
use crate::fit::{fitted, padded};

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

/// The pixels of `source`, turned and made to fit `room`, with clear ones right
/// of them and below up to whole cells of `cell`; and the size of it all.
pub(super) fn turned(
    source: &Source,
    turn: Turn,
    room: (u32, u32),
    cell: (u32, u32),
) -> (Vec<u8>, u32, u32) {
    let shown = fitted(turn.sides((source.width, source.height)), room, cell);
    let (width, height) = padded(shown, cell);
    // The size in the direction the file is stored in.
    let stored = turn.sides(shown);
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
