//! Image kinds and pixel dimensions, read from a file's header only. No
//! image is decoded: PNG `IHDR`, a JPEG start-of-frame marker, the GIF
//! logical screen descriptor and the first chunk of a WebP hold the size.

use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::Path;

use pathlamp_platform::regular;

/// How many bytes of an image file are read to find its size.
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

/// The pixel width and height of the image whose first bytes are
/// `header`: PNG, JPEG, GIF or WebP. `None` when the format is another one or
/// the header is not (or not fully) there.
pub fn image_size(header: &[u8]) -> Option<(u32, u32)> {
    if header.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(header)
    } else if header.starts_with(b"GIF87a") || header.starts_with(b"GIF89a") {
        gif(header)
    } else if header.starts_with(&[0xFF, 0xD8]) {
        jpeg(header)
    } else if is_webp(header) {
        // Reading from the bytes themselves does not fail.
        webp(header, &mut Cursor::new(header)).ok().flatten()
    } else {
        None
    }
}

/// The [`image_size`] of the image that `source` has from its start, of
/// which at most [`HEADER_BYTES`] are read.
pub fn image_size_in<R: Read + Seek>(source: &mut R) -> io::Result<Option<(u32, u32)>> {
    let mut header = Vec::with_capacity(HEADER_BYTES);
    source.take(WEBP_HEADER).read_to_end(&mut header)?;
    // The rest of a WebP is gone through from chunk to chunk.
    if is_webp(&header) {
        return webp(&header, source);
    }
    source
        .take(HEADER_BYTES as u64 - WEBP_HEADER)
        .read_to_end(&mut header)?;
    Ok(image_size(&header))
}

/// [`image_size_in`] of the regular file at `path`.
pub fn image_size_of(path: &Path) -> io::Result<Option<(u32, u32)>> {
    image_size_in(&mut regular::open(path)?)
}

fn be32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Width and height are the first two fields of the `IHDR` chunk, which
/// must come first: signature (8), length (4), `IHDR` (4), then the data
/// (13) and a sum (4). An `eXIf` chunk before the picture may turn it.
fn png(header: &[u8]) -> Option<(u32, u32)> {
    if header.len() < 24 || &header[12..16] != b"IHDR" {
        return None;
    }
    let size = dimensions(be32(&header[16..20]), be32(&header[20..24]))?;
    let mut at: usize = 33;
    while let Some(chunk) = header.get(at..at.saturating_add(8)) {
        let length = usize::try_from(be32(chunk)).unwrap_or(usize::MAX);
        match &chunk[4..] {
            b"IDAT" | b"IEND" => break,
            b"eXIf" => {
                let exif = header.get(at + 8..)?.get(..length.min(EXIF_READ))?;
                return Some(turned(size, exif));
            }
            _ => at = at.saturating_add(length).saturating_add(12),
        }
    }
    Some(size)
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

/// Walks the marker segments up to the first start-of-frame (`SOF0` to
/// `SOF15`, except `DHT` 0xC4, `JPG` 0xC8 and `DAC` 0xCC), which holds the
/// height and then the width after a precision byte.
fn jpeg(header: &[u8]) -> Option<(u32, u32)> {
    let mut i = 2;
    let mut exif: &[u8] = &[];
    loop {
        // Fill bytes: any number of 0xFF may precede a marker code.
        while *header.get(i)? != 0xFF {
            i += 1;
        }
        while *header.get(i)? == 0xFF {
            i += 1;
        }
        let marker = *header.get(i)?;
        i += 1;
        match marker {
            // Stuffed zero, TEM, RSTn, SOI: no length.
            0x00 | 0x01 | 0xD0..=0xD8 => continue,
            // End of image, or the scan: no frame header came first.
            0xD9 | 0xDA => return None,
            _ => {}
        }
        let length = usize::from(u16::from_be_bytes([*header.get(i)?, *header.get(i + 1)?]));
        if matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            let frame = header.get(i + 2..i + 7)?;
            let height = u16::from_be_bytes([frame[1], frame[2]]);
            let width = u16::from_be_bytes([frame[3], frame[4]]);
            let size = dimensions(width.into(), height.into())?;
            return Some(turned(size, exif));
        }
        if length < 2 {
            return None;
        }
        // The first `APP1` of EXIF; XMP has the same marker.
        if marker == 0xE1 && exif.is_empty() {
            let data = header.get(i + 2..(i + length).min(header.len()))?;
            if data.starts_with(EXIF_MARK) {
                exif = data;
            }
        }
        i += length;
    }
}

/// The bytes of a WebP that hold its size, in whichever kind.
const WEBP_HEADER: u64 = 30;

/// How many chunks of a WebP, the frames of an animation among them, are
/// gone through to find its EXIF block.
const CHUNKS_AT_MOST: usize = 512;

/// How much of an EXIF block is read: the first directory comes first.
const EXIF_READ: usize = 4096;

fn is_webp(header: &[u8]) -> bool {
    header.starts_with(b"RIFF") && header.get(8..12) == Some(b"WEBP")
}

/// The first chunk of a RIFF file of the kind `WEBP` says which of the
/// three it is: a lossy picture, a lossless one, or the extended format,
/// which has the size of its canvas. `header` is the start of the file
/// that `source` has.
fn webp<R: Read + Seek>(header: &[u8], source: &mut R) -> io::Result<Option<(u32, u32)>> {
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
                Some(size) if canvas[0] & 0x08 != 0 => webp_turned(size, source)?,
                size => size,
            }
        }
        _ => None,
    })
}

/// `size` as the extended WebP that `source` has is shown, which says it
/// has an EXIF chunk; `None` when the chunk it promises is not there. It
/// comes after the picture, so only the name and length of each chunk on
/// the way are read.
fn webp_turned<R: Read + Seek>(size: (u32, u32), source: &mut R) -> io::Result<Option<(u32, u32)>> {
    // The first chunk after `VP8X`, which is ten bytes long.
    let mut at = WEBP_HEADER;
    for _ in 0..CHUNKS_AT_MOST {
        source.seek(SeekFrom::Start(at))?;
        let mut chunk = [0; 8];
        match source.read_exact(&mut chunk) {
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
            read => read?,
        }
        let length = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]);
        if &chunk[..4] == b"EXIF" {
            let wanted = usize::try_from(length).map_or(EXIF_READ, |l| l.min(EXIF_READ));
            let mut exif = Vec::with_capacity(wanted);
            source.take(wanted as u64).read_to_end(&mut exif)?;
            return Ok((exif.len() == wanted).then(|| turned(size, &exif)));
        }
        // A chunk of an odd length has a byte after it.
        at += 8 + u64::from(length) + u64::from(length % 2);
    }
    // So many frames are those of an animation, which nothing turns.
    Ok(Some(size))
}

/// What a JPEG writes before its EXIF block, and some others do too.
const EXIF_MARK: &[u8] = b"Exif\0\0";

/// `size` as the picture is shown with the EXIF block `exif`: the turns 5
/// to 8 lay it on its side.
fn turned((width, height): (u32, u32), exif: &[u8]) -> (u32, u32) {
    match turn(exif) {
        Some(5..=8) => (height, width),
        _ => (width, height),
    }
}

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
