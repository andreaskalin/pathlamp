//! The files of images: each kind read by its library, and the PNG written.
//!
//! The only module that names `gif`, `image_webp`, `png` and `zune_jpeg`.

use std::io::Cursor;
use std::num::NonZeroU64;

use image_webp::WebPDecoder;
use zune_jpeg::JpegDecoder;
use zune_jpeg::zune_core::bytestream::ZCursor;
use zune_jpeg::zune_core::colorspace::ColorSpace;
use zune_jpeg::zune_core::options::DecoderOptions;

use super::source::{Form, Part, Source};
use super::within;
use crate::{MAX_IMAGE_PIXELS, NotDrawn};

/// What the PNG decoder may take beside the pixels: its rows, and the chunks
/// that are not text or a profile, which it leaves.
const PNG_CHUNK_BYTES: usize = 16 << 20;

/// The most scans of a JPEG: each goes through the whole picture. What
/// programs write has some 10.
const MAX_JPEG_SCANS: usize = 30;

/// The picture of a PNG, 16 bits a channel made 8.
pub(super) fn png(bytes: &[u8]) -> Result<Source, NotDrawn> {
    let limits = png::Limits {
        bytes: PNG_CHUNK_BYTES,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    let header = decoder.read_header_info().map_err(|_| NotDrawn::Invalid)?;
    within(header.width, header.height)?;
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
    Ok(Source::whole(frame.width, frame.height, form, data))
}

/// The first frame of a GIF, at its place on the screen of the file. It is
/// read as places in its palette, a byte a pixel.
pub(super) fn gif(bytes: &[u8]) -> Result<Source, NotDrawn> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::Indexed);
    // For the frame, and for what an extension of the file holds.
    let most = NonZeroU64::new(MAX_IMAGE_PIXELS).ok_or(NotDrawn::TooLarge)?;
    options.set_memory_limit(gif::MemoryLimit::Bytes(most));
    let mut decoder = options.read_info(bytes).map_err(|_| NotDrawn::Invalid)?;
    let (width, height) = (decoder.width().into(), decoder.height().into());
    within(width, height)?;
    let frame = decoder.next_frame_info().map_err(|_| NotDrawn::Invalid)?;
    let frame = frame.ok_or(NotDrawn::Invalid)?;
    let held = Part {
        left: frame.left.into(),
        top: frame.top.into(),
        width: frame.width.into(),
        height: frame.height.into(),
    };
    within(held.width, held.height)?;
    let clear = frame.transparent.map(usize::from);
    let palette = decoder.palette().map_err(|_| NotDrawn::Invalid)?;
    let mut colours = Box::new([[0; 4]; 256]);
    for (colour, rgb) in colours.iter_mut().zip(palette.as_chunks::<3>().0) {
        *colour = [rgb[0], rgb[1], rgb[2], 255];
    }
    if let Some(clear) = clear {
        colours[clear] = [0; 4];
    }
    let mut data = vec![0; decoder.buffer_size()];
    decoder
        .read_into_buffer(&mut data)
        .map_err(|_| NotDrawn::Invalid)?;
    Ok(Source {
        width,
        height,
        form: Form::Indexed(colours),
        shown: held,
        data,
        held,
    })
}

/// The picture of a JPEG: grey as it is, and all else, inks too, as colours.
pub(super) fn jpeg(bytes: &[u8]) -> Result<Source, NotDrawn> {
    // Its own limits on the sides say no less than that the file is wrong.
    let options = DecoderOptions::default()
        .set_max_width(u16::MAX.into())
        .set_max_height(u16::MAX.into())
        .jpeg_set_max_scans(MAX_JPEG_SCANS);
    let mut decoder = JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(|_| NotDrawn::Invalid)?;
    let info = decoder.info().ok_or(NotDrawn::Invalid)?;
    let (width, height) = (info.width.into(), info.height.into());
    within(width, height)?;
    let (form, colours) = match decoder.input_colorspace() {
        Some(ColorSpace::Luma) => (Form::Grey, ColorSpace::Luma),
        _ => (Form::Rgb, ColorSpace::RGB),
    };
    decoder.set_options(decoder.options().jpeg_set_out_colorspace(colours));
    let size = decoder.output_buffer_size().ok_or(NotDrawn::TooLarge)?;
    let mut data = vec![0; size];
    decoder
        .decode_into(&mut data)
        .map_err(|_| NotDrawn::Invalid)?;
    Ok(Source::whole(width, height, form, data))
}

/// The picture of a WebP; of an animation the first frame, on a clear screen.
pub(super) fn webp(bytes: &[u8]) -> Result<Source, NotDrawn> {
    super::webp::judge(bytes)?;
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|_| NotDrawn::Invalid)?;
    let (width, height) = decoder.dimensions();
    within(width, height)?;
    let size = decoder.output_buffer_size().ok_or(NotDrawn::TooLarge)?;
    let mut data = vec![0; size];
    decoder
        .read_image(&mut data)
        .map_err(|_| NotDrawn::Invalid)?;
    let form = if decoder.has_alpha() {
        Form::Rgba
    } else {
        Form::Rgb
    };
    let mut source = Source::whole(width, height, form, data);
    if decoder.is_animated() {
        // The library leaves the screen black round a frame without alpha.
        source.shown = super::webp::first_frame(bytes).ok_or(NotDrawn::Invalid)?;
    }
    Ok(source)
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
