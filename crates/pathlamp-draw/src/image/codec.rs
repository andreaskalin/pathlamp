//! The files of images: each kind read by its library, and the PNG written.
//!
//! The only module that names `png`.

use std::io::Cursor;

use super::source::{Form, Source};
use crate::NotDrawn;

/// The picture of a PNG, 16 bits a channel made 8.
pub(super) fn png(bytes: &[u8]) -> Result<Source, NotDrawn> {
    let mut decoder = png::Decoder::new(Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|_| NotDrawn::Invalid)?;
    let size = reader.output_buffer_size().ok_or(NotDrawn::TooLarge)?;
    let mut data = vec![0; size];
    let frame = reader
        .next_frame(&mut data)
        .map_err(|_| NotDrawn::Invalid)?;
    let form = match frame.color_type {
        png::ColorType::Grayscale => Form::Grey,
        png::ColorType::GrayscaleAlpha => Form::GreyAlpha,
        png::ColorType::Rgb => Form::Rgb,
        png::ColorType::Rgba => Form::Rgba,
        // `EXPAND` makes the palette colours.
        png::ColorType::Indexed => return Err(NotDrawn::Invalid),
    };
    Ok(Source {
        width: frame.width,
        height: frame.height,
        form,
        data,
    })
}

/// The PNG of `pixels`, four bytes each, `width` by `height`.
pub(super) fn write(pixels: &[u8], width: u32, height: u32) -> Result<Vec<u8>, NotDrawn> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|_| NotDrawn::Invalid)?;
    writer
        .write_image_data(pixels)
        .map_err(|_| NotDrawn::Invalid)?;
    writer.finish().map_err(|_| NotDrawn::Invalid)?;
    Ok(file)
}
