//! Image kinds and pixel dimensions, read from a file's header only. No
//! image is decoded: PNG `IHDR`, a JPEG start-of-frame marker, the GIF
//! logical screen descriptor and the first chunk of a WebP hold the size.
//! What turns it may come after the picture; then the parts on the way are
//! gone over by their lengths. [`HEADER_BYTES`] is all that is read.

use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use pathlamp_platform::regular;

/// How many bytes of an image file are read, at most, to find its size.
pub const HEADER_BYTES: usize = 64 * 1024;

/// Extensions (lower case) that mean an image.
const IMAGE_EXTENSIONS: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "ico", "webp", "tif", "tiff", "avif", "heic",
];

/// Whether the extension of `path` says it is an image.
pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| IMAGE_EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

/// What the header of an image says of how it is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageShape {
    /// Width and height in pixels, as it is shown.
    pub size: (u32, u32),
    /// The orientation of its EXIF block, 1 to 8; 1 when it has none. The
    /// pixels of the file are turned so to be shown.
    pub turn: u8,
}

/// The [`ImageShape`] of the image that `source` has from its start, of
/// which at most [`HEADER_BYTES`] are read.
pub fn image_shape_in<R: Read + Seek>(source: &mut R) -> io::Result<Option<ImageShape>> {
    let mut image = Image {
        source,
        left: HEADER_BYTES,
        turn: 1,
    };
    // As much as any of the kinds has its size in.
    let header = image.read(0, PNG_HEADER)?;
    let size = if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(&header, &mut image)?
    } else if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        gif(&header)
    } else if header.starts_with(&[0xFF, 0xD8]) {
        jpeg(&mut image)?
    } else if is_webp(&header) {
        webp(&header, &mut image)?
    } else {
        None
    };
    let turn = image.turn;
    Ok(size.map(|size| ImageShape { size, turn }))
}

/// The pixel width and height of the image that `bytes` begin: PNG, JPEG,
/// GIF or WebP, as it is shown. `None` when the format is another one or
/// the size is not (or not fully) there.
pub fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    // Reading from the bytes themselves does not fail.
    image_size_in(&mut Cursor::new(bytes)).ok().flatten()
}

/// The [`image_size`] of the image that `source` has from its start, of
/// which at most [`HEADER_BYTES`] are read.
pub fn image_size_in<R: Read + Seek>(source: &mut R) -> io::Result<Option<(u32, u32)>> {
    Ok(image_shape_in(source)?.map(|shape| shape.size))
}

/// An image file of which only so much is read.
struct Image<'a, R> {
    source: &'a mut R,
    left: usize,
    /// The turn of its EXIF block, once that is read.
    turn: u8,
}

impl<R: Read + Seek> Image<'_, R> {
    /// The `length` bytes at `at`; fewer where the file ends, or where no
    /// more may be read.
    fn read(&mut self, at: u64, length: usize) -> io::Result<Vec<u8>> {
        let length = length.min(self.left);
        self.source.seek(SeekFrom::Start(at))?;
        let mut bytes = Vec::with_capacity(length);
        (&mut *self.source)
            .take(length as u64)
            .read_to_end(&mut bytes)?;
        self.left -= bytes.len();
        Ok(bytes)
    }

    /// `size` as the picture is shown with the EXIF block `exif`, whose turn
    /// is kept: the turns 5 to 8 lay it on its side.
    fn turned(&mut self, (width, height): (u32, u32), exif: &[u8]) -> (u32, u32) {
        if let Some(turn @ 1..=8) = turn(exif) {
            self.turn = turn as u8;
        }
        match self.turn {
            5..=8 => (height, width),
            _ => (width, height),
        }
    }
}

/// [`image_size_in`] of the regular file at `path`.
pub fn image_size_of(path: &Path) -> io::Result<Option<(u32, u32)>> {
    image_size_in(&mut regular::open(path)?)
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// The signature of a PNG, and its first chunk.
const PNG_HEADER: usize = 33;

/// How many chunks of a PNG, the parts of its picture among them, are gone
/// over to find its EXIF block.
const PNG_CHUNKS_AT_MOST: usize = 4096;

/// Width and height are the first two fields of the `IHDR` chunk, which
/// must come first: signature (8), length (4), `IHDR` (4), then the data
/// (13) and a sum (4). An `eXIf` chunk, before or after the picture, may
/// turn it.
fn png<R: Read + Seek>(header: &[u8], image: &mut Image<R>) -> io::Result<Option<(u32, u32)>> {
    if header.len() < 24 || &header[12..16] != b"IHDR" {
        return Ok(None);
    }
    let Some(size) = dimensions(be32(&header[16..20]), be32(&header[20..24])) else {
        return Ok(None);
    };
    let mut at = PNG_HEADER as u64;
    for _ in 0..PNG_CHUNKS_AT_MOST {
        let chunk = image.read(at, 8)?;
        if chunk.len() < 8 {
            break;
        }
        let length = be32(&chunk);
        match &chunk[4..] {
            b"IEND" => break,
            b"eXIf" => {
                let wanted = exif_read(length);
                let exif = image.read(at + 8, wanted)?;
                return Ok((exif.len() == wanted).then(|| image.turned(size, &exif)));
            }
            // The length, the name and a sum are not counted in it.
            _ => at += u64::from(length) + 12,
        }
    }
    Ok(Some(size))
}

/// The logical screen descriptor follows the six-byte signature; its
/// width and height are little-endian 16-bit.
fn gif(header: &[u8]) -> Option<(u32, u32)> {
    if header.len() < 10 {
        return None;
    }
    let width = u16::from_le_bytes([header[6], header[7]]);
    let height = u16::from_le_bytes([header[8], header[9]]);
    dimensions(width.into(), height.into())
}

/// How many bytes of a JPEG are read at once where its segments begin.
const JPEG_BLOCK: usize = 32;

/// The bytes of a JPEG one by one, read a block at a time.
struct Bytes<'a, 'b, R> {
    image: &'a mut Image<'b, R>,
    block: Vec<u8>,
    start: u64,
}

impl<R: Read + Seek> Bytes<'_, '_, R> {
    fn at(&mut self, at: u64) -> io::Result<Option<u8>> {
        let in_block = |block: &[u8], start: u64| {
            let offset = usize::try_from(at.checked_sub(start)?).ok()?;
            block.get(offset).copied()
        };
        if let Some(byte) = in_block(&self.block, self.start) {
            return Ok(Some(byte));
        }
        self.block = self.image.read(at, JPEG_BLOCK)?;
        self.start = at;
        Ok(self.block.first().copied())
    }
}

/// Walks the marker segments up to the first start-of-frame (`SOF0` to
/// `SOF15`, except `DHT` 0xC4, `JPG` 0xC8 and `DAC` 0xCC), which holds the
/// height and then the width after a precision byte.
fn jpeg<R: Read + Seek>(image: &mut Image<R>) -> io::Result<Option<(u32, u32)>> {
    let mut bytes = Bytes {
        image,
        block: Vec::new(),
        start: 0,
    };
    let mut at = 2;
    let mut exif = Vec::new();
    /// The byte at `$at`, or no size.
    macro_rules! byte {
        ($at:expr) => {
            match bytes.at($at)? {
                Some(byte) => byte,
                None => return Ok(None),
            }
        };
    }
    loop {
        // Fill bytes: any number of 0xFF may precede a marker code.
        while byte!(at) != 0xFF {
            at += 1;
        }
        while byte!(at) == 0xFF {
            at += 1;
        }
        let marker = byte!(at);
        at += 1;
        match marker {
            // Stuffed zero, TEM, RSTn, SOI: no length.
            0x00 | 0x01 | 0xD0..=0xD8 => continue,
            // End of image, or the scan: no frame header came first.
            0xD9 | 0xDA => return Ok(None),
            _ => {}
        }
        let length = u16::from_be_bytes([byte!(at), byte!(at + 1)]);
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let height = u16::from_be_bytes([byte!(at + 3), byte!(at + 4)]);
            let width = u16::from_be_bytes([byte!(at + 5), byte!(at + 6)]);
            let size = dimensions(width.into(), height.into());
            return Ok(size.map(|size| bytes.image.turned(size, &exif)));
        }
        if length < 2 {
            return Ok(None);
        }
        // The first `APP1` of EXIF; XMP has the same marker.
        if marker == 0xE1 && exif.is_empty() {
            let wanted = exif_read(u32::from(length) - 2);
            let mark = bytes.image.read(at + 2, EXIF_MARK.len().min(wanted))?;
            if mark == EXIF_MARK {
                exif = bytes.image.read(at + 2, wanted)?;
            }
        }
        at += u64::from(length);
    }
}

/// Where the second chunk of an extended WebP begins.
const WEBP_HEADER: u64 = 30;

/// How many chunks of a WebP, the frames of an animation among them, are
/// gone through to find its EXIF block.
const CHUNKS_AT_MOST: usize = 512;

/// How much of an EXIF block is read: the first directory comes first.
const EXIF_READ: usize = 4096;

/// How much of an EXIF block of `length` bytes is read.
fn exif_read(length: u32) -> usize {
    usize::try_from(length).map_or(EXIF_READ, |length| length.min(EXIF_READ))
}

fn is_webp(header: &[u8]) -> bool {
    header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP")
}

/// The first chunk of a RIFF file of the kind `WEBP` says which of the
/// three it is: a lossy picture, a lossless one, or the extended format,
/// which has the size of its canvas. `header` is the start of `image`.
fn webp<R: Read + Seek>(header: &[u8], image: &mut Image<R>) -> io::Result<Option<(u32, u32)>> {
    let Some(data) = header.get(20..) else {
        return Ok(None);
    };
    Ok(match header.get(12..16) {
        // A key frame: three bytes of tag, a start code, and 14 bits each.
        Some(b"VP8 ") => data.get(..10).and_then(|frame| {
            if frame[0] & 1 != 0 || frame[3..6] != [0x9D, 0x01, 0x2A] {
                return None;
            }
            let side = |at| u16::from_le_bytes([frame[at], frame[at + 1]]) & 0x3FFF;
            dimensions(side(6).into(), side(8).into())
        }),
        // A signature, then 14 bits each of a side less one, a bit for
        // alpha and a version that is 0.
        Some(b"VP8L") => data.get(..5).and_then(|start| {
            let bits = u32::from_le_bytes([start[1], start[2], start[3], start[4]]);
            if start[0] != 0x2F || bits >> 29 != 0 {
                return None;
            }
            dimensions((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1)
        }),
        // Flags, three bytes, and 24 bits each of a side less one.
        Some(b"VP8X") => {
            let Some(canvas) = data.get(..10) else {
                return Ok(None);
            };
            let side = |at| u32::from_le_bytes([canvas[at], canvas[at + 1], canvas[at + 2], 0]) + 1;
            match dimensions(side(4), side(7)) {
                Some(size) if canvas[0] & 0x08 != 0 => {
                    // What the file says it has after its first eight bytes.
                    let length = [header[4], header[5], header[6], header[7]];
                    let end = 8 + u64::from(u32::from_le_bytes(length));
                    webp_turned(size, end, image)?
                }
                size => size,
            }
        }
        _ => None,
    })
}

/// `size` as the extended WebP `image` of `end` bytes is shown, which says
/// it has an EXIF chunk. It comes after the picture, so only the name and
/// length of each chunk on the way are read. One that has no such chunk is
/// not turned; `None` for one that is cut before its end.
fn webp_turned<R: Read + Seek>(
    size: (u32, u32),
    end: u64,
    image: &mut Image<R>,
) -> io::Result<Option<(u32, u32)>> {
    // The first chunk after `VP8X`, which is ten bytes long.
    let mut at = WEBP_HEADER;
    for _ in 0..CHUNKS_AT_MOST {
        if at + 8 > end {
            // All of the file is there when its last byte is.
            let last = image.read(end.saturating_sub(1), 1)?;
            return Ok((!last.is_empty()).then_some(size));
        }
        let chunk = image.read(at, 8)?;
        if chunk.len() < 8 {
            return Ok(None);
        }
        let length = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if &chunk[..4] == b"EXIF" {
            let wanted = exif_read(length);
            let exif = image.read(at + 8, wanted)?;
            return Ok((exif.len() == wanted).then(|| image.turned(size, &exif)));
        }
        // A chunk of an odd length has a byte after it.
        at += 8 + u64::from(length) + u64::from(length % 2);
    }
    // So many frames are those of an animation, which nothing turns.
    Ok(Some(size))
}

/// What a JPEG writes before its EXIF block, and some others do too.
const EXIF_MARK: &[u8] = b"Exif\0\0";

/// The orientation that an EXIF block, a TIFF file of its own, has in its
/// first directory; `None` when it has none, or is cut before it.
fn turn(exif: &[u8]) -> Option<u16> {
    let tiff = exif.strip_prefix(EXIF_MARK).unwrap_or(exif);
    let big = match tiff.get(..2)? {
        b"MM" => true,
        b"II" => false,
        _ => return None,
    };
    let short = |at: usize| {
        let bytes = tiff.get(at..at.checked_add(2)?)?.try_into().ok()?;
        Some(match big {
            true => u16::from_be_bytes(bytes),
            false => u16::from_le_bytes(bytes),
        })
    };
    let long = |at: usize| {
        let (first, second) = (short(at)?, short(at.checked_add(2)?)?);
        let (high, low) = if big {
            (first, second)
        } else {
            (second, first)
        };
        usize::try_from(u32::from(high) << 16 | u32::from(low)).ok()
    };
    if short(2)? != 42 {
        return None;
    }
    let directory = long(4)?;
    // An entry is a tag, a type, a count and the value.
    let entry = (0..usize::from(short(directory)?))
        .map(|n| directory.saturating_add(2 + 12 * n))
        .find(|&entry| short(entry) == Some(0x0112))?;
    short(entry.saturating_add(8))
}

/// A size with a zero side is not a size.
fn dimensions(width: u32, height: u32) -> Option<(u32, u32)> {
    (width > 0 && height > 0).then_some((width, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn png_bytes(w: u32, h: u32) -> Vec<u8> {
        let mut v = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
        v.extend(w.to_be_bytes());
        v.extend(h.to_be_bytes());
        v.extend([8, 6, 0, 0, 0]);
        v
    }

    fn jpeg_bytes(sof: u8, w: u16, h: u16) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8];
        // APP0 segment of length 16 and a DHT-like segment to be skipped.
        v.extend([0xFF, 0xE0, 0, 16]);
        v.extend([0; 14]);
        v.extend([0xFF, 0xC4, 0, 4, 0, 0]);
        v.extend([0xFF, sof, 0, 17, 8]);
        v.extend(h.to_be_bytes());
        v.extend(w.to_be_bytes());
        v.extend([3; 10]);
        v
    }

    #[test]
    fn png_header_gives_its_size() {
        assert_eq!(image_size(&png_bytes(640, 480)), Some((640, 480)));
    }

    #[test]
    fn gif_header_gives_its_size() {
        let mut v = b"GIF89a".to_vec();
        v.extend(300u16.to_le_bytes());
        v.extend(200u16.to_le_bytes());
        assert_eq!(image_size(&v), Some((300, 200)));
    }

    #[test]
    fn jpeg_skips_segments_to_the_frame_header() {
        assert_eq!(image_size(&jpeg_bytes(0xC0, 800, 600)), Some((800, 600)));
        assert_eq!(image_size(&jpeg_bytes(0xC2, 1024, 768)), Some((1024, 768)));
    }

    #[test]
    fn jpeg_dht_jpg_and_dac_are_not_frame_headers() {
        for marker in [0xC4, 0xC8, 0xCC] {
            assert_eq!(image_size(&jpeg_bytes(marker, 800, 600)), None);
        }
    }

    #[test]
    fn truncated_or_unknown_headers_give_nothing() {
        assert_eq!(image_size(&png_bytes(1, 1)[..20]), None);
        assert_eq!(image_size(&jpeg_bytes(0xC0, 8, 8)[..30]), None);
        assert_eq!(image_size(b"GIF89a\x01"), None);
        assert_eq!(image_size(b"RIFF....WEBP"), None);
        assert_eq!(image_size(&[]), None);
        assert_eq!(image_size(&png_bytes(0, 5)), None);
    }

    #[test]
    fn extensions_say_what_is_an_image() {
        assert!(is_image(Path::new("a/b.PNG")));
        assert!(is_image(Path::new("c.jpeg")));
        assert!(!is_image(Path::new("c.pdf")));
        assert!(!is_image(Path::new("png")));
    }

    #[test]
    fn only_a_bounded_prefix_is_read() {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-image-")
            .tempdir()
            .unwrap();
        let path = dir.path().join("big.png");
        let mut bytes = png_bytes(7, 9);
        bytes.resize(HEADER_BYTES * 4, 0);
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(image_size_of(&path).unwrap(), Some((7, 9)));
    }

    proptest! {
        #[test]
        fn never_panics_on_arbitrary_bytes(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = image_size(&bytes);
        }

        #[test]
        fn never_panics_after_a_valid_signature(
            tail in proptest::collection::vec(any::<u8>(), 0..512),
            sig in prop_oneof![
                Just(b"\x89PNG\r\n\x1a\n".to_vec()),
                Just(b"GIF89a".to_vec()),
                Just(vec![0xFF, 0xD8]),
            ],
        ) {
            let mut bytes = sig;
            bytes.extend(tail);
            let _ = image_size(&bytes);
        }
    }
}
