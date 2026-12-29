//! The pixels a decoder gives, in the form it gives them.

/// What the bytes of a pixel are.
pub(super) enum Form {
    Grey,
    GreyAlpha,
    Rgb,
    Rgba,
}

impl Form {
    pub(super) fn bytes(&self) -> usize {
        match self {
            Form::Grey => 1,
            Form::GreyAlpha => 2,
            Form::Rgb => 3,
            Form::Rgba => 4,
        }
    }
}

/// A picture of `width` by `height` pixels.
pub(super) struct Source {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) form: Form,
    /// Row by row from the top left corner.
    pub(super) data: Vec<u8>,
}

impl Source {
    /// Red, green, blue and alpha of the pixel at (`x`, `y`), which is within
    /// the picture.
    pub(super) fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let at = (y as usize * self.width as usize + x as usize) * self.form.bytes();
        let data = &self.data[at..];
        match self.form {
            Form::Grey => [data[0], data[0], data[0], 255],
            Form::GreyAlpha => [data[0], data[0], data[0], data[1]],
            Form::Rgb => [data[0], data[1], data[2], 255],
            Form::Rgba => [data[0], data[1], data[2], data[3]],
        }
    }
}
