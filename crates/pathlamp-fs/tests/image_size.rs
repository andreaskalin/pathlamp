//! The size of an image from its header. The files of `tests/images` were
//! written by Pillow 12.1, and the sizes here are what it decodes them to,
//! their EXIF turn applied.

use std::io::{self, Cursor, Read, Seek, SeekFrom};

use pathlamp_fs::{HEADER_BYTES, ImageShape, image_shape_in, image_size, image_size_in};
use proptest::prelude::*;
use proptest::sample::Index;

#[test]
fn the_size_of_each_kind_of_file_is_the_decoder_s() {
    let files: [(&str, &[u8]); 6] = [
        ("png", include_bytes!("images/plain.png")),
        ("jpg", include_bytes!("images/plain.jpg")),
        ("gif", include_bytes!("images/plain.gif")),
        ("VP8", include_bytes!("images/lossy.webp")),
        ("VP8L", include_bytes!("images/lossless.webp")),
        ("VP8X", include_bytes!("images/alpha.webp")),
    ];
    for (kind, bytes) in files {
        assert_eq!(image_size(bytes), Some((5, 3)), "{kind}");
    }
}

#[test]
fn a_photograph_that_exif_turns_has_its_sides_as_it_is_shown() {
    let files: [(&str, &[u8], (u32, u32)); 5] = [
        ("turned.png, 6", include_bytes!("images/turned.png"), (3, 5)),
        ("turned.jpg, 8", include_bytes!("images/turned.jpg"), (3, 5)),
        (
            "progressive.jpg, 5",
            include_bytes!("images/progressive.jpg"),
            (3, 5),
        ),
        (
            "turned.webp, 7",
            include_bytes!("images/turned.webp"),
            (3, 5),
        ),
        (
            "turned-lossless.webp, 3",
            include_bytes!("images/turned-lossless.webp"),
            (5, 3),
        ),
    ];
    for (file, bytes, size) in files {
        assert_eq!(image_size(bytes), Some(size), "{file}");
    }
}

/// A file's name, its bytes, its size as shown and its turn.
type Turned = (&'static str, &'static [u8], (u32, u32), u8);

/// The turn is what a decoder is given with the bytes of the file.
#[test]
fn the_shape_of_a_photograph_has_its_turn_beside_its_size() {
    let files: [Turned; 7] = [
        ("plain.png", include_bytes!("images/plain.png"), (5, 3), 1),
        ("plain.gif", include_bytes!("images/plain.gif"), (5, 3), 1),
        ("turned.png", include_bytes!("images/turned.png"), (3, 5), 6),
        ("turned.jpg", include_bytes!("images/turned.jpg"), (3, 5), 8),
        (
            "progressive.jpg",
            include_bytes!("images/progressive.jpg"),
            (3, 5),
            5,
        ),
        (
            "turned.webp",
            include_bytes!("images/turned.webp"),
            (3, 5),
            7,
        ),
        (
            "turned-lossless.webp",
            include_bytes!("images/turned-lossless.webp"),
            (5, 3),
            3,
        ),
    ];
    for (file, bytes, size, turn) in files {
        let shape = image_shape_in(&mut Cursor::new(bytes)).unwrap();
        assert_eq!(shape, Some(ImageShape { size, turn }), "{file}");
    }
}

/// How a file of a built image is put together.
#[derive(Debug, Clone, Copy)]
enum Format {
    Png,
    Jpeg,
    Lossy,
    Lossless,
}

/// A TIFF block whose first directory has the turn `turn` after another
/// entry, in the byte order `big`.
fn exif(big: bool, turn: u16) -> Vec<u8> {
    let short = |v: u16| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let long = |v: u32| {
        if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        }
    };
    let mut block = if big { b"MM" } else { b"II" }.to_vec();
    block.extend(short(42));
    block.extend(long(8));
    block.extend(short(2));
    for (tag, value) in [(0x0100, 77), (0x0112, turn)] {
        block.extend(short(tag));
        block.extend(short(3));
        block.extend(long(1));
        block.extend(short(value));
        block.extend([0, 0]);
    }
    block.extend(long(0));
    block
}

fn riff_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out.resize(out.len() + data.len() % 2, 0);
}

/// A file of `format` and `w` × `h` with the EXIF block `block`, its
/// picture of `picture` bytes.
fn file(format: Format, w: u16, h: u16, block: &[u8], picture: usize) -> Vec<u8> {
    match format {
        Format::Png => {
            let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
            let mut chunk = |kind: &[u8; 4], data: &[u8]| {
                png.extend((data.len() as u32).to_be_bytes());
                png.extend(kind);
                png.extend(data);
                png.extend([0; 4]);
            };
            let mut header = u32::from(w).to_be_bytes().to_vec();
            header.extend(u32::from(h).to_be_bytes());
            header.extend([8, 2, 0, 0, 0]);
            chunk(b"IHDR", &header);
            chunk(b"gAMA", &[0; 4]);
            chunk(b"eXIf", block);
            chunk(b"IDAT", &vec![0; picture]);
            png
        }
        Format::Jpeg => {
            let mut jpeg = vec![0xFF, 0xD8];
            let mut segment = |marker: u8, data: &[u8]| {
                jpeg.extend([0xFF, marker]);
                jpeg.extend((data.len() as u16 + 2).to_be_bytes());
                jpeg.extend(data);
            };
            // XMP is an APP1 too.
            segment(0xE1, b"http://ns.adobe.com/xap/1.0/\0<x/>");
            segment(0xE1, &[b"Exif\0\0", block].concat());
            let mut frame = vec![8];
            frame.extend(h.to_be_bytes());
            frame.extend(w.to_be_bytes());
            frame.extend([3; 10]);
            segment(0xC0, &frame);
            jpeg
        }
        Format::Lossy | Format::Lossless => {
            let mut chunks = b"WEBP".to_vec();
            let mut canvas = vec![0x08, 0, 0, 0];
            canvas.extend(&(u32::from(w) - 1).to_le_bytes()[..3]);
            canvas.extend(&(u32::from(h) - 1).to_le_bytes()[..3]);
            riff_chunk(&mut chunks, b"VP8X", &canvas);
            let kind = match format {
                Format::Lossy => b"VP8 ",
                _ => b"VP8L",
            };
            riff_chunk(&mut chunks, kind, &vec![0; picture]);
            riff_chunk(&mut chunks, b"EXIF", block);
            let mut webp = b"RIFF".to_vec();
            webp.extend((chunks.len() as u32).to_le_bytes());
            webp.extend(chunks);
            webp
        }
    }
}

fn format() -> impl Strategy<Value = Format> {
    prop_oneof![
        Just(Format::Png),
        Just(Format::Jpeg),
        Just(Format::Lossy),
        Just(Format::Lossless),
    ]
}

/// The size `w` × `h` as it is shown after the turn `turn`: the last four
/// of the eight lay the picture on its side.
fn shown(w: u16, h: u16, turn: u16) -> (u32, u32) {
    match turn {
        5..=8 => (h.into(), w.into()),
        _ => (w.into(), h.into()),
    }
}

proptest! {
    #[test]
    fn every_turn_in_either_byte_order_gives_the_size_as_shown(
        format in format(),
        (w, h) in (1..=u16::MAX, 1..=u16::MAX),
        turn in 0..=9u16,
        big in any::<bool>(),
        prefixed in any::<bool>(),
        picture in 0..100usize,
    ) {
        let mut block = exif(big, turn);
        // Some put the mark of a JPEG before the block everywhere.
        if prefixed && !matches!(format, Format::Jpeg) {
            block.splice(0..0, *b"Exif\0\0");
        }
        let bytes = file(format, w, h, &block, picture);
        prop_assert_eq!(image_size(&bytes), Some(shown(w, h, turn)));
        let found = image_shape_in(&mut Cursor::new(&bytes)).unwrap().map(|shape| shape.turn);
        // Any other number turns nothing.
        let right = if (1..=8).contains(&turn) { turn as u8 } else { 1 };
        prop_assert_eq!(found, Some(right));
    }
}

/// A source that counts what is read of it.
struct Counting {
    source: Cursor<Vec<u8>>,
    read: usize,
}

impl Read for Counting {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.source.read(buffer)?;
        self.read += read;
        Ok(read)
    }
}

impl Seek for Counting {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        self.source.seek(to)
    }
}

/// The turn of a WebP stands after its picture, however large that is.
#[test]
fn the_turn_after_a_large_picture_is_found_with_no_more_read() {
    for format in [Format::Lossy, Format::Lossless] {
        for picture in [1_000, HEADER_BYTES - 40, HEADER_BYTES, 1_000_001] {
            // An EXIF block that is itself longer than all that is read.
            let mut block = exif(false, 6);
            block.resize(3 * HEADER_BYTES, 0);
            let mut source = Counting {
                source: Cursor::new(file(format, 40, 30, &block, picture)),
                read: 0,
            };
            let size = image_size_in(&mut source).unwrap();
            assert_eq!(size, Some((30, 40)), "{format:?} {picture}");
            assert!(source.read <= HEADER_BYTES, "{}", source.read);
        }
    }
}

proptest! {
    /// A file that is cut gives no size, or the size of the whole file. A
    /// PNG that ends before its EXIF chunk begins may give the size it has
    /// unturned: nothing says that a turn was to come.
    #[test]
    fn a_cut_file_gives_no_wrong_size(
        format in format(),
        (w, h) in (1..=u16::MAX, 1..=u16::MAX),
        turn in 1..=8u16,
        big in any::<bool>(),
        picture in 0..100usize,
        cut in any::<Index>(),
    ) {
        let bytes = file(format, w, h, &exif(big, turn), picture);
        let cut = &bytes[..cut.index(bytes.len())];
        let size = image_size(cut);
        let exif_begins = |kind: &[u8]| cut.windows(4).any(|four| four == kind);
        let unturned = matches!(format, Format::Png) && !exif_begins(b"eXIf");
        prop_assert!(
            size.is_none()
                || size == Some(shown(w, h, turn))
                || unturned && size == Some((w.into(), h.into())),
            "{size:?} of {} bytes", cut.len()
        );
    }

    #[test]
    fn a_changed_file_gives_a_size_or_none_within_what_may_be_read(
        format in format(),
        picture in 0..100usize,
        changes in proptest::collection::vec((any::<Index>(), any::<u8>()), 1..12),
    ) {
        let mut bytes = file(format, 640, 480, &exif(false, 6), picture);
        for (at, byte) in changes {
            let at = at.index(bytes.len());
            bytes[at] = byte;
        }
        let mut source = Counting {
            source: Cursor::new(bytes),
            read: 0,
        };
        let size = image_size_in(&mut source).unwrap();
        prop_assert!(size.is_none_or(|(w, h)| w > 0 && h > 0));
        prop_assert!(source.read <= HEADER_BYTES);
    }

    #[test]
    fn a_damaged_signature_gives_none(format in format(), at in 0..4usize, bits in 1..=u8::MAX) {
        let mut bytes = file(format, 640, 480, &exif(false, 1), 10);
        // A JPEG has two bytes of signature.
        let at = if matches!(format, Format::Jpeg) { at % 2 } else { at };
        bytes[at] ^= bits;
        prop_assert_eq!(image_size(&bytes), None);
    }
}

#[test]
fn a_real_file_that_is_cut_gives_no_wrong_size() {
    let files: [(&[u8], (u32, u32)); 6] = [
        (include_bytes!("images/turned.jpg"), (3, 5)),
        (include_bytes!("images/progressive.jpg"), (3, 5)),
        (include_bytes!("images/plain.gif"), (5, 3)),
        (include_bytes!("images/lossless.webp"), (5, 3)),
        (include_bytes!("images/turned.webp"), (3, 5)),
        (include_bytes!("images/turned-lossless.webp"), (5, 3)),
    ];
    for (bytes, whole) in files {
        for length in 0..bytes.len() {
            let size = image_size(&bytes[..length]);
            assert!(size.is_none() || size == Some(whole), "{length}: {size:?}");
        }
    }
}

/// A PNG of 40 × 30 with `parts` chunks of picture, `between` bytes each,
/// and the turn 6 after them.
fn png_turned_late(parts: usize, between: usize) -> Vec<u8> {
    let mut png = file(Format::Png, 40, 30, &exif(false, 6), 0);
    // Without its `eXIf` and `IDAT`: the signature, `IHDR` and `gAMA`.
    png.truncate(8 + 25 + 16);
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        png.extend((data.len() as u32).to_be_bytes());
        png.extend(kind);
        png.extend(data);
        png.extend([0; 4]);
    };
    for _ in 0..parts {
        chunk(b"IDAT", &vec![0; between]);
    }
    chunk(b"eXIf", &exif(false, 6));
    chunk(b"IEND", &[]);
    png
}

fn counted(bytes: Vec<u8>) -> (Option<(u32, u32)>, usize) {
    let mut source = Counting {
        source: Cursor::new(bytes),
        read: 0,
    };
    let size = image_size_in(&mut source).unwrap();
    (size, source.read)
}

#[test]
fn a_png_is_turned_by_what_comes_after_its_picture_or_far_into_it() {
    for (parts, between) in [(1, 10), (3, HEADER_BYTES), (1_000, 100)] {
        let (size, read) = counted(png_turned_late(parts, between));
        assert_eq!(size, Some((30, 40)), "{parts} × {between}");
        assert!(read <= HEADER_BYTES, "{read}");
    }
    // A large profile before the turn, too.
    let mut png = file(Format::Png, 40, 30, &exif(false, 6), 0);
    let mut profile = (3 * HEADER_BYTES as u32).to_be_bytes().to_vec();
    profile.extend(b"iCCP");
    profile.resize(profile.len() + 3 * HEADER_BYTES + 4, 0);
    png.splice(33..33, profile);
    let (size, read) = counted(png);
    assert_eq!(size, Some((30, 40)));
    assert!(read <= HEADER_BYTES, "{read}");
}

/// However many parts it has, no more is read, and the turn is given up.
#[test]
fn a_png_of_endless_parts_has_its_size_unturned() {
    let (size, read) = counted(png_turned_late(100_000, 0));
    assert_eq!(size, Some((40, 30)));
    assert!(read <= HEADER_BYTES, "{read}");
}

#[test]
fn a_jpeg_has_its_size_after_large_blocks() {
    let jpeg = file(Format::Jpeg, 40, 30, &exif(false, 6), 0);
    // Two blocks of a profile, and one of XMP, before and after the EXIF.
    for at in [2, jpeg.len() - 19] {
        let mut large = jpeg.clone();
        for marker in [0xE2, 0xE2, 0xE1] {
            let mut segment = vec![0xFF, marker, 0xFF, 0xFF];
            segment.resize(2 + 0xFFFF, 0);
            large.splice(at..at, segment);
        }
        let (size, read) = counted(large.clone());
        assert_eq!(size, Some((30, 40)), "{at}");
        assert_eq!(image_size(&large), Some((30, 40)), "{at}");
        assert!(read <= HEADER_BYTES, "{read}");
    }
}

/// Fill bytes and empty segments without end.
#[test]
fn a_jpeg_of_no_frame_is_not_read_past_the_limit() {
    for filler in [&[0xFF_u8][..], &[0], &[0xFF, 0xE2, 0, 2]] {
        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend(filler.iter().cycle().take(4 * HEADER_BYTES));
        let (size, read) = counted(jpeg);
        assert_eq!(size, None, "{filler:?}");
        assert!(read <= HEADER_BYTES, "{read}");
    }
}

#[test]
fn a_webp_that_promises_exif_and_has_none_has_its_size() {
    for format in [Format::Lossy, Format::Lossless] {
        let mut webp = file(format, 40, 30, &exif(false, 6), 100);
        let at = webp.windows(4).position(|four| four == b"EXIF").unwrap();
        webp.truncate(at);
        let whole = webp.len() as u32 - 8;
        webp[4..8].copy_from_slice(&whole.to_le_bytes());
        assert_eq!(image_size(&webp), Some((40, 30)), "{format:?}");
        // One that is shorter than it says is cut, and may have had one.
        assert_eq!(image_size(&webp[..webp.len() - 1]), None, "{format:?}");
    }
}

/// XMP and a second EXIF block say nothing of the turn.
#[test]
fn the_first_exif_block_of_a_jpeg_decides() {
    let mut jpeg = file(Format::Jpeg, 40, 30, &exif(false, 6), 0);
    let second = [b"Exif\0\0".as_slice(), &exif(false, 1)].concat();
    let mut segment = vec![0xFF, 0xE1];
    segment.extend((second.len() as u16 + 2).to_be_bytes());
    segment.extend(second);
    let at = jpeg.len() - 19;
    jpeg.splice(at..at, segment);
    assert_eq!(image_size(&jpeg), Some((30, 40)));
}

#[test]
fn the_turn_of_a_webp_is_looked_for_over_so_many_chunks() {
    // The chunk of the picture is one of those gone over.
    for (frames, size) in [(510, (30, 40)), (512, (40, 30))] {
        let mut webp = file(Format::Lossy, 40, 30, &exif(false, 6), 10);
        let at = webp.windows(4).position(|four| four == b"EXIF").unwrap();
        let mut chunks = Vec::new();
        for _ in 0..frames {
            riff_chunk(&mut chunks, b"ANMF", &[]);
        }
        webp.splice(at..at, chunks);
        let whole = webp.len() as u32 - 8;
        webp[4..8].copy_from_slice(&whole.to_le_bytes());
        assert_eq!(image_size(&webp), Some(size), "{frames}");
    }
}
