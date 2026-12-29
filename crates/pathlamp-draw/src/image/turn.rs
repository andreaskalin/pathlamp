//! The turns of EXIF: where a pixel of the file is in the picture shown.

/// An orientation of EXIF, 1 to 8.
#[derive(Clone, Copy)]
pub(super) struct Turn(u8);

impl Turn {
    /// Any other number turns nothing.
    pub(super) fn new(exif: u8) -> Turn {
        Turn(if (2..=8).contains(&exif) { exif } else { 1 })
    }

    /// Width and height as shown, of a picture stored as `width` by `height`;
    /// and the other way round.
    pub(super) fn sides(self, (width, height): (u32, u32)) -> (u32, u32) {
        match self.0 {
            5..=8 => (height, width),
            _ => (width, height),
        }
    }

    /// Where the pixel stored at (`x`, `y`) of `width` by `height` is shown.
    pub(super) fn shown(self, (x, y): (u32, u32), (width, height): (u32, u32)) -> (u32, u32) {
        let (mirrored, upside_down) = (width - 1 - x, height - 1 - y);
        match self.0 {
            2 => (mirrored, y),
            3 => (mirrored, upside_down),
            4 => (x, upside_down),
            5 => (y, x),
            6 => (upside_down, x),
            7 => (upside_down, mirrored),
            8 => (y, mirrored),
            _ => (x, y),
        }
    }
}
