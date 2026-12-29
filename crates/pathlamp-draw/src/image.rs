//! An image file as a bitmap within limits.

use crate::{ImageBitmap, NotDrawn};

/// See [`image_bitmap`](crate::image_bitmap).
pub(crate) fn bitmap(_bytes: &[u8], _turn: u8, _room: (u32, u32)) -> Result<ImageBitmap, NotDrawn> {
    Err(NotDrawn::Unsupported)
}
