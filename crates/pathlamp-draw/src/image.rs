//! An image file as a bitmap: its kind, the first of its pictures, and that
//! as a PNG.

mod codec;
mod source;

use crate::{ImageBitmap, NotDrawn, net};

/// See [`image_bitmap`](crate::image_bitmap).
pub(crate) fn bitmap(bytes: &[u8], _turn: u8, _room: (u32, u32)) -> Result<ImageBitmap, NotDrawn> {
    let made = net::caught(|| {
        let source = decoded(bytes)?;
        let (width, height) = (source.width, source.height);
        let mut pixels = Vec::new();
        for y in 0..height {
            for x in 0..width {
                pixels.extend(source.pixel(x, y));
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
