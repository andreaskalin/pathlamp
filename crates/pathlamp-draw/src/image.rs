//! An image file as a bitmap: its kind, the first of its pictures, and that
//! as a PNG.

mod codec;
mod scale;
mod source;
mod turn;
mod webp;

use turn::Turn;

use crate::{
    ImageBitmap, MAX_BITMAP_SIDE, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE, NotDrawn,
    forced, net,
};

/// See [`image_bitmap`](crate::image_bitmap).
pub(crate) fn bitmap(
    bytes: &[u8],
    turn: u8,
    room: (u32, u32),
    cell: (u32, u32),
) -> Result<ImageBitmap, NotDrawn> {
    if bytes.len() > MAX_IMAGE_BYTES || cell.0.max(cell.1) > MAX_BITMAP_SIDE {
        return Err(NotDrawn::TooLarge);
    }
    let made = net::caught(|| {
        forced::check_file(bytes);
        let source = decoded(bytes)?;
        let (pixels, width, height) = scale::turned(&source, Turn::new(turn), room, cell);
        let png = codec::write(&pixels, width, height)?;
        let png = png.into();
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

/// Whether a picture of `width` by `height` may be decoded, which each decoder
/// is asked of before there is memory for its pixels.
fn within(width: u32, height: u32) -> Result<(), NotDrawn> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 {
        return Err(NotDrawn::Invalid);
    }
    if width.max(height) > MAX_IMAGE_SIDE || pixels > MAX_IMAGE_PIXELS {
        return Err(NotDrawn::TooLarge);
    }
    Ok(())
}
