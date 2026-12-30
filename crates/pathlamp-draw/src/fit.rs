//! The size of an image in a room, and in the cells of the terminal.

use crate::MAX_BITMAP_SIDE;

/// The size in pixels that the picture of an image of `width` by `height`, as
/// it is shown, has in the bitmap that [`image_bitmap`](crate::image_bitmap)
/// makes for `room` and `cell`: never larger than the image, than the room or
/// than the whole cells within [`MAX_BITMAP_SIDE`], with its proportions to a
/// pixel and a pixel at least each way.
pub fn fitted((width, height): (u32, u32), room: (u32, u32), cell: (u32, u32)) -> (u32, u32) {
    let most = |room: u32, cell: u32| {
        let cell = cell.max(1);
        room.min(MAX_BITMAP_SIDE / cell * cell).max(1)
    };
    let (most_wide, most_high) = (most(room.0, cell.0), most(room.1, cell.1));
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

/// The smallest number of whole cells that hold `size`, in pixels.
#[cfg(feature = "pictures")]
pub(crate) fn padded(size: (u32, u32), cell: (u32, u32)) -> (u32, u32) {
    let whole = |side: u32, cell: u32| side.next_multiple_of(cell.max(1));
    (whole(size.0, cell.0), whole(size.1, cell.1))
}
