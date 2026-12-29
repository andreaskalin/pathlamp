//! An image file as a bitmap: its kind, the first of its pictures, and that
//! as a PNG.

mod codec;
mod source;
mod turn;

use turn::Turn;

use crate::{ImageBitmap, NotDrawn, net};

/// See [`image_bitmap`](crate::image_bitmap).
pub(crate) fn bitmap(bytes: &[u8], turn: u8, _room: (u32, u32)) -> Result<ImageBitmap, NotDrawn> {
    let made = net::caught(|| {
        let source = decoded(bytes)?;
        let turn = Turn::new(turn);
        let stored = (source.width, source.height);
        let (width, height) = turn.sides(stored);
        let mut pixels = vec![0; width as usize * height as usize * 4];
        for y in 0..stored.1 {
            for x in 0..stored.0 {
                let (across, down) = turn.shown((x, y), stored);
                let at = (down as usize * width as usize + across as usize) * 4;
                pixels[at..at + 4].copy_from_slice(&source.pixel(x, y));
            }
        }
        let png = codec::write(&pixels, width, height)?;
        Ok(ImageBitmap { png, width, height })
    });
    made.unwrap_or(Err(NotDrawn::Invalid))
}

/// The picture of `bytes`, whose first bytes say what kind they are.
fn decoded(bytes: &[u8]) -> Result<source::Source, NotDrawn> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        codec::png(bytes)
    } else {
        Err(NotDrawn::Unsupported)
    }
}
