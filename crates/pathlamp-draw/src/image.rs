//! An image file as a bitmap: its kind, the first of its pictures, and that
//! as a PNG.

mod codec;
mod scale;
mod source;
mod turn;
mod webp;

use turn::Turn;

use crate::{ImageBitmap, NotDrawn, net};

/// See [`image_bitmap`](crate::image_bitmap).
pub(crate) fn bitmap(bytes: &[u8], turn: u8, room: (u32, u32)) -> Result<ImageBitmap, NotDrawn> {
    let made = net::caught(|| {
        let source = decoded(bytes)?;
        let (pixels, width, height) = scale::turned(&source, Turn::new(turn), room);
        let png = codec::write(&pixels, width, height)?;
        Ok(ImageBitmap { png, width, height })
    });
    made.unwrap_or(Err(NotDrawn::Invalid))
}

/// The picture of `bytes`, whose first bytes say what kind they are.
fn decoded(bytes: &[u8]) -> Result<source::Source, NotDrawn> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        codec::png(bytes)
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        codec::gif(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        codec::jpeg(bytes)
    } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        codec::webp(bytes)
    } else {
        Err(NotDrawn::Unsupported)
    }
}
