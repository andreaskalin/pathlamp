//! The size of an image in a room.

use crate::MAX_BITMAP_SIDE;

/// The size in pixels that [`image_bitmap`](crate::image_bitmap) gives an
/// image of `width` by `height`, as it is shown, in `room`: never larger than
/// either nor than [`MAX_BITMAP_SIDE`], with its proportions to a pixel and a
/// pixel at least each way.
pub fn fitted((width, height): (u32, u32), room: (u32, u32)) -> (u32, u32) {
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
