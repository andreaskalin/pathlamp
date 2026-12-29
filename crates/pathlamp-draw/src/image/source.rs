//! The pixels a decoder gives, in the form it gives them.

/// What the bytes of a pixel are.
pub(super) enum Form {
    Grey,
    GreyAlpha,
    Rgb,
    Rgba,
    /// One byte, a place in these colours.
    Indexed(Box<[[u8; 4]; 256]>),
}

impl Form {
    pub(super) fn bytes(&self) -> usize {
        match self {
            Form::Grey | Form::Indexed(_) => 1,
            Form::GreyAlpha => 2,
            Form::Rgb => 3,
            Form::Rgba => 4,
        }
    }
}

/// A part of a picture: its first column and row, and how many of each.
#[derive(Clone, Copy)]
pub(super) struct Part {
    pub(super) left: u32,
    pub(super) top: u32,
    pub(super) width: u32,
    pub(super) height: u32,
}

impl Part {
    /// All of a picture of `width` by `height`.
    pub(super) fn whole(width: u32, height: u32) -> Part {
        Part {
            left: 0,
            top: 0,
            width,
            height,
        }
    }

    fn holds(&self, x: u32, y: u32) -> bool {
        x >= self.left && x - self.left < self.width && y >= self.top && y - self.top < self.height
    }
}

/// A picture of `width` by `height` pixels.
pub(super) struct Source {
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) form: Form,
    /// What of the picture has pixels; the rest is clear.
    pub(super) shown: Part,
    /// The pixels of `held`, row by row from its top left corner.
    pub(super) data: Vec<u8>,
    pub(super) held: Part,
}

impl Source {
    /// A picture whose pixels are all there.
    pub(super) fn whole(width: u32, height: u32, form: Form, data: Vec<u8>) -> Source {
        let all = Part::whole(width, height);
        Source {
            width,
            height,
            form,
            shown: all,
            data,
            held: all,
        }
    }

    /// Red, green, blue and alpha of the pixel at (`x`, `y`), which is within
    /// the picture.
    pub(super) fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if !self.shown.holds(x, y) || !self.held.holds(x, y) {
            return [0; 4];
        }
        let row = (y - self.held.top) as usize * self.held.width as usize;
        let at = (row + (x - self.held.left) as usize) * self.form.bytes();
        let data = &self.data[at..];
        match &self.form {
            Form::Grey => [data[0], data[0], data[0], 255],
            Form::GreyAlpha => [data[0], data[0], data[0], data[1]],
            Form::Rgb => [data[0], data[1], data[2], 255],
            Form::Rgba => [data[0], data[1], data[2], data[3]],
            Form::Indexed(colours) => colours[usize::from(data[0])],
        }
    }
}
