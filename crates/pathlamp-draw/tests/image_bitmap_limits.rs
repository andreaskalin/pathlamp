//! What a hostile image file may take, in a process of its own: its allocator
//! counts the memory of each test's thread and gives no more than [`CEILING`].
//!
//! Counts only, no times. The files are built here.

#![cfg(feature = "pictures")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use pathlamp_draw::{
    MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE, MAX_LOSSLESS_BYTES, NotDrawn, image_bitmap,
    panic_on,
};

/// The most memory a decoding may have at once, the file not counted.
const MOST_MEMORY: isize = 896 << 20;

/// Far more than a file takes that is refused by its header.
const LITTLE: isize = 2 << 20;

/// The most memory a thread gets; over it the process ends.
const CEILING: isize = 2 << 30;

struct Counting;

thread_local! {
    static NOW: Cell<isize> = const { Cell::new(0) };
    static MOST: Cell<isize> = const { Cell::new(0) };
}

/// Counts `bytes` more, or says no.
fn count(bytes: isize) -> bool {
    let counted = NOW.try_with(|now| {
        if bytes > 0 && now.get() + bytes > CEILING {
            return false;
        }
        now.set(now.get() + bytes);
        let _ = MOST.try_with(|most| most.set(most.get().max(now.get())));
        true
    });
    counted.unwrap_or(true)
}

// SAFETY: every call is passed to `System` unchanged, or answered with null,
// which says there is no memory; the counters are const-initialised thread
// locals without a destructor, which neither allocate nor panic (`try_with`).
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if !count(layout.size() as isize) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if !count(layout.size() as isize) {
            return std::ptr::null_mut();
        }
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if !count(new_size as isize - layout.size() as isize) {
            return std::ptr::null_mut();
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// What `bytes` give in a room of a screen, and the most memory that took,
/// the file itself not counted.
fn decoded(bytes: &[u8]) -> (Result<(u32, u32), NotDrawn>, isize) {
    let before = NOW.get();
    MOST.set(before);
    let given = image_bitmap(bytes, 1, (1_700, 850), (1, 1)).map(|made| (made.width, made.height));
    (given, MOST.get() - before)
}

#[track_caller]
fn refused(what: &str, bytes: &[u8]) {
    let (given, most) = decoded(bytes);
    assert_eq!(given, Err(NotDrawn::TooLarge), "{what}");
    assert!(most < LITTLE, "{most} bytes: {what}");
}

fn crc(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg());
        }
    }
    !crc
}

fn png_chunk(png: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    png.extend((data.len() as u32).to_be_bytes());
    let from = png.len();
    png.extend(kind);
    png.extend(data);
    let sum = crc(&png[from..]);
    png.extend(sum.to_be_bytes());
}

/// A PNG of grey pixels of 8 bits that says it is `width` by `height`, with
/// the chunk `extra` before its data `data`.
fn png(width: u32, height: u32, extra: Option<(&[u8; 4], &[u8])>, data: &[u8]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    header.extend([8, 0, 0, 0, 0]);
    png_chunk(&mut png, b"IHDR", &header);
    if let Some((kind, data)) = extra {
        png_chunk(&mut png, kind, data);
    }
    png_chunk(&mut png, b"IDAT", data);
    png_chunk(&mut png, b"IEND", &[]);
    png
}

/// Deflated, with the header of zlib: 1 GiB of zeros in 7 MB, and no end.
fn a_gigabyte_of_zeros() -> Vec<u8> {
    let mut data = vec![0x78, 0x9C];
    let (mut held, mut count) = (0u32, 0);
    let mut put = |bits: &[u8]| {
        for &bit in bits {
            held |= u32::from(bit) << count;
            count += 1;
            if count == 8 {
                data.push(held as u8);
                (held, count) = (0, 0);
            }
        }
    };
    // A block of the fixed codes, and the literal zero.
    put(&[0, 1, 0, 0, 0, 1, 1, 0, 0, 0, 0]);
    // Then copies of the byte before: a length of 258 and a distance of 1.
    for _ in 0..(1u32 << 30) / 258 {
        put(&[1, 1, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 0]);
    }
    data
}

fn webp(chunks: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut body = b"WEBP".to_vec();
    for (kind, data) in chunks {
        riff_chunk(&mut body, kind, data);
    }
    let mut webp = b"RIFF".to_vec();
    webp.extend((body.len() as u32).to_le_bytes());
    webp.extend(body);
    webp
}

fn riff_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend(kind);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    out.resize(out.len() + data.len() % 2, 0);
}

fn u24(value: u32) -> [u8; 3] {
    let [a, b, c, _] = value.to_le_bytes();
    [a, b, c]
}

fn vp8x(flags: u8, width: u32, height: u32) -> Vec<u8> {
    [&[flags, 0, 0, 0][..], &u24(width - 1), &u24(height - 1)].concat()
}

/// The start of a lossy picture of `width` by `height`.
fn vp8(width: u16, height: u16) -> Vec<u8> {
    let mut data = vec![0x10, 0, 0, 0x9D, 0x01, 0x2A];
    data.extend(width.to_le_bytes());
    data.extend(height.to_le_bytes());
    data.extend([0; 16]);
    data
}

/// The start of a lossless picture.
fn vp8l(width: u32, height: u32) -> Vec<u8> {
    let mut data = vec![0x2F];
    data.extend(((width - 1) | (height - 1) << 14).to_le_bytes());
    data.extend([0; 8]);
    data
}

fn gif(screen: (u16, u16), frame: (u16, u16)) -> Vec<u8> {
    let mut gif = b"GIF89a".to_vec();
    gif.extend(screen.0.to_le_bytes());
    gif.extend(screen.1.to_le_bytes());
    // A palette of two colours.
    gif.extend([0x80, 0, 0, 0, 0, 0, 255, 255, 255, 0x2C, 0, 0, 0, 0]);
    gif.extend(frame.0.to_le_bytes());
    gif.extend(frame.1.to_le_bytes());
    gif.extend([0, 2, 2, 0x4C, 0x01, 0, 0x3B]);
    gif
}

fn segment(jpeg: &mut Vec<u8>, marker: u8, data: &[u8]) {
    jpeg.extend([0xFF, marker]);
    jpeg.extend((data.len() as u16 + 2).to_be_bytes());
    jpeg.extend(data);
}

/// A progressive JPEG of inks, `width` by `height`, whose one scan gives
/// every block a zero: a decoder keeps the coefficients of all of them.
fn progressive_jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut jpeg = vec![0xFF, 0xD8];
    let mut table = vec![0];
    table.extend([1; 64]);
    segment(&mut jpeg, 0xDB, &table);
    let mut frame = vec![8];
    frame.extend(height.to_be_bytes());
    frame.extend(width.to_be_bytes());
    frame.extend([4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0]);
    segment(&mut jpeg, 0xC2, &frame);
    // One code of one bit, for a difference of no bits.
    let mut codes = vec![0, 1];
    codes.extend([0; 15]);
    codes.push(0);
    segment(&mut jpeg, 0xC4, &codes);
    segment(&mut jpeg, 0xDA, &[4, 1, 0, 2, 0, 3, 0, 4, 0, 0, 0, 0]);
    let blocks = usize::from(width).div_ceil(8) * usize::from(height).div_ceil(8);
    jpeg.resize(jpeg.len() + (4 * blocks).div_ceil(8), 0);
    jpeg.extend([0xFF, 0xD9]);
    jpeg
}

/// A sequential JPEG of inks with one scan for each ink: the coefficients of
/// all are kept until the last is read.
fn jpeg_of_four_scans(width: u16, height: u16) -> Vec<u8> {
    let mut jpeg = vec![0xFF, 0xD8];
    let mut table = vec![0];
    table.extend([1; 64]);
    segment(&mut jpeg, 0xDB, &table);
    let mut frame = vec![8];
    frame.extend(height.to_be_bytes());
    frame.extend(width.to_be_bytes());
    frame.extend([4, 1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0, 4, 0x11, 0]);
    segment(&mut jpeg, 0xC0, &frame);
    // One code of one bit in each table: no difference, and the end.
    for class in [0x00, 0x10] {
        let mut codes = vec![class, 1];
        codes.extend([0; 15]);
        codes.push(0);
        segment(&mut jpeg, 0xC4, &codes);
    }
    let blocks = usize::from(width).div_ceil(8) * usize::from(height).div_ceil(8);
    for ink in 1..=4 {
        segment(&mut jpeg, 0xDA, &[1, ink, 0, 0, 63, 0]);
        jpeg.resize(jpeg.len() + (2 * blocks).div_ceil(8), 0);
    }
    jpeg.extend([0xFF, 0xD9]);
    jpeg
}

/// The bits of a lossless picture, the lowest of each byte first.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    count: usize,
}

impl Bits {
    fn put(&mut self, value: u32, bits: usize) {
        for bit in 0..bits {
            if self.count.is_multiple_of(8) {
                self.bytes.push(0);
            }
            let last = self.bytes.len() - 1;
            self.bytes[last] |= ((value >> bit & 1) as u8) << (self.count % 8);
            self.count += 1;
        }
    }

    /// A tree of one symbol, which takes no bits to read.
    fn single(&mut self, symbol: u8) {
        self.put(0b101, 3);
        self.put(u32::from(symbol), 8);
    }

    /// The five trees of a picture that is all of one value, after no cache of
    /// colours.
    fn flat(&mut self) {
        self.put(0, 1);
        for _ in 0..5 {
            self.single(0);
        }
    }

    /// The start of a tree that is given by the lengths of its codes, which
    /// have the lengths `of` in a tree of their own.
    fn lengths(&mut self, of: &[(u8, u32)], symbols: u32) {
        // The order in which the format names them.
        const ORDER: [u8; 19] = [
            17, 18, 0, 1, 2, 3, 4, 5, 16, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15,
        ];
        let named = ORDER
            .iter()
            .rposition(|name| of.iter().any(|(s, _)| s == name));
        let named = named.map_or(4, |at| (at + 1).max(4));
        self.put(0, 1);
        self.put(named as u32 - 4, 4);
        for name in &ORDER[..named] {
            let length = of.iter().find(|(s, _)| s == name).map_or(0, |&(_, l)| l);
            self.put(length, 3);
        }
        // So many symbols are given; the rest have no code.
        self.put(1, 1);
        // In as few bits as hold it, which leaves room for more codes.
        let (kind, bits) = if symbols < 18 { (1, 4) } else { (5, 12) };
        self.put(kind, 3);
        self.put(symbols - 2, bits);
    }

    /// A Huffman code, its first bit first.
    fn code(&mut self, code: u32, bits: usize) {
        for bit in (0..bits).rev() {
            self.put(code >> bit & 1, 1);
        }
    }

    /// Five trees with the largest tables for their bits: the first of the
    /// 2,328 symbols that a cache of 2,048 colours makes, 2,048 codes of 11
    /// bits, for 6 KiB of tables; the others of the lengths 1, 2, … 10, 10,
    /// for 2 KiB each.
    fn costly_group(&mut self) {
        self.lengths(&[(11, 1)], 2_048);
        let of: [(u8, u32); 10] =
            std::array::from_fn(|at| (at as u8 + 1, if at < 6 { 3 } else { 4 }));
        for _ in 0..4 {
            self.lengths(&of, 11);
            for length in (1..=10).chain([10]) {
                let at = length - 1;
                if at < 6 {
                    self.code(at, 3);
                } else {
                    self.code(12 + at - 6, 4);
                }
            }
        }
    }
}

/// The costliest lossless picture known, of `side` by `side` without alpha, in
/// a chunk of at most `most` bytes: a predictor and a colour transform in
/// blocks of 4, and as many groups of codes as there is room for, up to the
/// 65,536 there may be. The last, which all its pixels use, is of single codes.
fn costly_lossless(side: u32, most: usize) -> Vec<u8> {
    let mut group = Bits::default();
    group.costly_group();
    let groups = ((most - 200) * 8 / group.count).min(65_536) as u32;
    let mut bits = Bits::default();
    bits.put(0x2F, 8);
    bits.put(side - 1, 14);
    bits.put(side - 1, 14);
    // No alpha, version 0.
    bits.put(0, 4);
    for transform in [0, 1] {
        bits.put(1, 1);
        bits.put(transform, 2);
        bits.put(0, 3);
        bits.flat();
    }
    bits.put(0, 1);
    // A cache of 2^11 colours.
    bits.put(1, 1);
    bits.put(11, 4);
    // Groups by blocks of 4, all of which name the last.
    bits.put(1, 1);
    bits.put(0, 3);
    bits.put(0, 1);
    let [low, high] = ((groups - 1) as u16).to_le_bytes();
    for symbol in [low, high, 0, 0, 0] {
        bits.single(symbol);
    }
    for _ in 1..groups {
        for at in 0..group.count {
            bits.put(u32::from(group.bytes[at / 8] >> (at % 8) & 1), 1);
        }
    }
    for _ in 0..5 {
        bits.single(0);
    }
    assert!(bits.bytes.len() <= most);
    bits.bytes
}

/// The same as the data of a compressed `ALPH`, which has no size of its own.
fn costly_alpha(side: u32, most: usize) -> Vec<u8> {
    let lossless = costly_lossless(side, most - 1);
    // Signature, sides and version are the first five bytes.
    [&[1], &lossless[5..]].concat()
}

/// A lossy picture of `width` by `height` whose partitions are all zeros,
/// which a decoder reads as a whole picture.
fn flat_lossy(width: u16, height: u16) -> Vec<u8> {
    let first: u32 = 500_000;
    let [a, b, c, _] = (0x10 | first << 5).to_le_bytes();
    let mut data = vec![a, b, c, 0x9D, 0x01, 0x2A];
    data.extend(width.to_le_bytes());
    data.extend(height.to_le_bytes());
    data.resize(data.len() + 3 * first as usize, 0);
    data
}

/// The data of an `ANMF` that holds `chunks` as a frame of all the screen.
fn frame(side: u32, chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut data = [u24(0), u24(0), u24(side - 1), u24(side - 1), u24(0)].concat();
    data.push(0);
    for (kind, chunk) in chunks {
        riff_chunk(&mut data, kind, chunk);
    }
    data
}

const ALPHA: u8 = 0x10;
const ANIMATION: u8 = 0x02;

/// A WebP of `side` by `side` with `flags`, then `chunks`.
fn extended(flags: u8, side: u32, chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut all = vec![(b"VP8X", vp8x(flags, side, side))];
    all.extend(chunks.iter().map(|&(kind, data)| (kind, data.to_vec())));
    webp(&all)
}

/// Each place where a library decodes a lossless stream, with one of `side`
/// by `side` in a chunk of `most` bytes.
fn lossless_places(side: u32, most: usize) -> [(&'static str, Vec<u8>); 6] {
    let lossless = costly_lossless(side, most);
    let alpha = costly_alpha(side, most);
    let lossy = flat_lossy(side as u16, side as u16);
    let moving = |chunks: &[(&[u8; 4], &[u8])], flags| {
        let frame = frame(side, chunks);
        extended(
            ANIMATION | flags,
            side,
            &[(b"ANIM", &[0; 6]), (b"ANMF", &frame)],
        )
    };
    [
        ("alone", webp(&[(b"VP8L", lossless.clone())])),
        ("extended", extended(0, side, &[(b"VP8L", &lossless)])),
        (
            "alpha",
            extended(ALPHA, side, &[(b"ALPH", &alpha), (b"VP8 ", &lossy)]),
        ),
        ("frame", moving(&[(b"VP8L", &lossless)], 0)),
        (
            "frame with alpha flag",
            moving(&[(b"VP8L", &lossless)], ALPHA),
        ),
        (
            "alpha of a frame",
            moving(&[(b"ALPH", &alpha), (b"VP8 ", &lossy)], ALPHA),
        ),
    ]
}

#[test]
fn a_lossless_chunk_over_the_limit_is_too_large_wherever_it_is_decoded() {
    assert_eq!(MAX_LOSSLESS_BYTES, 3 << 19);
    for (place, bytes) in lossless_places(16, MAX_LOSSLESS_BYTES + 1_000) {
        // The chunk is some hundred bytes over what it may be at most.
        refused(place, &bytes);
    }
}

#[test]
fn the_costliest_lossless_picture_at_the_limit_stays_within_the_memory() {
    // The place that takes the most: a lossy picture is held beside it.
    let places = lossless_places(6_320, MAX_LOSSLESS_BYTES);
    let [_, _, (place, bytes), ..] = places;
    let (given, most) = decoded(&bytes);
    eprintln!("{place}: {given:?}, {} MiB", most >> 20);
    assert_eq!(given, Ok((850, 850)), "{place}");
    assert!(most < MOST_MEMORY, "{most} bytes: {place}");
}

#[test]
fn an_odd_chunk_before_a_long_lossless_one_does_not_hide_it() {
    let long = costly_lossless(16, MAX_LOSSLESS_BYTES + 1_000);
    let bytes = extended(0, 16, &[(b"ABCD", &[0; 3]), (b"VP8L", &long)]);
    refused("after an odd chunk", &bytes);
}

/// An animation of `side` by `side` whose one frame holds `chunks`.
fn moving(side: u32, chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let frame = frame(side, chunks);
    let all: [(&[u8; 4], &[u8]); 2] = [(b"ANIM", &[0; 6]), (b"ANMF", &frame)];
    extended(ANIMATION | ALPHA, side, &all)
}

/// The chunks are read before the library sees them, and only a WebP of a
/// known form is given to it: what it might find elsewhere is never judged.
#[test]
fn a_webp_of_another_form_is_invalid() {
    let long = costly_lossless(16, MAX_LOSSLESS_BYTES + 1_000);
    let long_alpha = costly_alpha(16, MAX_LOSSLESS_BYTES + 1_000);
    let small = costly_lossless(16, 1_000);
    let raw = [0; 1 + 16 * 16];
    let lossy = flat_lossy(16, 16);
    let large = flat_lossy(4_000, 4_000);
    let framed_alpha = frame(16, &[(b"ALPH", &long_alpha)]);
    let framed_lossless = frame(16, &[(b"VP8L", &long)]);
    let cases = [
        (
            "alpha in a frame of a still picture",
            extended(ALPHA, 16, &[(b"VP8 ", &lossy), (b"ANMF", &framed_alpha)]),
        ),
        (
            "lossless in a frame of a still picture",
            extended(0, 16, &[(b"VP8 ", &lossy), (b"ANMF", &framed_lossless)]),
        ),
        (
            "lossy under another name after an alpha",
            moving(16, &[(b"ALPH", &raw), (b"XXXX", &large)]),
        ),
        (
            "lossy of another size than its frame",
            moving(16, &[(b"VP8 ", &large)]),
        ),
        (
            "a chunk before the picture of a frame",
            moving(16, &[(b"ABCD", &[0; 2]), (b"VP8L", &small)]),
        ),
        (
            "alpha and a lossless picture in a frame",
            moving(16, &[(b"ALPH", &raw), (b"VP8L", &small)]),
        ),
        (
            "a picture beside the frames",
            extended(ANIMATION, 16, &[(b"VP8L", &small)]),
        ),
        (
            "two lossless pictures",
            extended(0, 16, &[(b"VP8L", &small), (b"VP8L", &small)]),
        ),
        (
            "lossy and lossless",
            extended(0, 16, &[(b"VP8 ", &lossy), (b"VP8L", &small)]),
        ),
        (
            "alpha and lossless",
            extended(ALPHA, 16, &[(b"ALPH", &raw), (b"VP8L", &small)]),
        ),
        (
            "two alphas",
            extended(
                ALPHA,
                16,
                &[(b"ALPH", &raw), (b"ALPH", &raw), (b"VP8 ", &lossy)],
            ),
        ),
        (
            "lossless after a lossy picture alone",
            webp(&[(b"VP8 ", lossy.clone()), (b"VP8L", long.clone())]),
        ),
        (
            "a first chunk of another name",
            webp(&[(b"ABCD", vec![0; 2]), (b"VP8L", small.clone())]),
        ),
        (
            "a header longer than it is",
            webp(&[
                (b"VP8X", [vp8x(0, 16, 16), vec![0; 2]].concat()),
                (b"VP8L", small.clone()),
            ]),
        ),
    ];
    for (what, bytes) in cases {
        let (given, most) = decoded(&bytes);
        assert_eq!(given, Err(NotDrawn::Invalid), "{what}");
        assert!(most < LITTLE, "{most} bytes: {what}");
    }
}

/// A library reads the flags and the size of the screen where they are,
/// whatever length `VP8X` says it has, and goes on after that length.
#[test]
fn a_header_of_no_length_is_invalid() {
    let mut bytes = b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0".to_vec();
    // Read as a chunk: a name of zeros and a length of 256.
    bytes.extend(vp8x(0, 257, 257));
    bytes.resize(20 + 8 + 256, 0);
    let lossless = costly_lossless(257, MAX_LOSSLESS_BYTES + 1_000);
    riff_chunk(&mut bytes, b"VP8L", &lossless);
    let length = (bytes.len() - 8) as u32;
    bytes[4..8].copy_from_slice(&length.to_le_bytes());
    let (given, most) = decoded(&bytes);
    assert_eq!(given, Err(NotDrawn::Invalid));
    assert!(most < LITTLE, "{most} bytes");
}

/// Where the library passes a chunk over, it does no harm.
#[test]
fn chunks_of_other_names_are_let_through() {
    let small = costly_lossless(16, 1_000);
    let other: (&[u8; 4], &[u8]) = (b"ABCD", &[0; 3]);
    let alone = webp(&[(b"VP8L", small.clone()), (b"ABCD", vec![0; 3])]);
    let still = extended(0, 16, &[other, (b"VP8L", &small), other]);
    let after = moving(16, &[(b"VP8L", &small), other]);
    for (what, bytes) in [("alone", alone), ("still", still), ("after", after)] {
        assert_eq!(decoded(&bytes).0, Ok((16, 16)), "{what}");
    }
}

/// What is beyond the length of a chunk is not read.
#[test]
fn a_chunk_that_says_less_than_there_is_is_read_no_further() {
    let mut bytes = webp(&[(b"VP8L", costly_lossless(16, MAX_LOSSLESS_BYTES + 1_000))]);
    bytes[16..20].copy_from_slice(&100u32.to_le_bytes());
    let (given, most) = decoded(&bytes);
    assert_eq!(given, Err(NotDrawn::Invalid));
    assert!(most < LITTLE, "{most} bytes");
}

#[test]
fn an_alpha_that_is_not_compressed_may_be_longer() {
    let side = 1_600;
    let alpha = vec![0; 1 + 1_600 * 1_600];
    assert!(alpha.len() > MAX_LOSSLESS_BYTES);
    let lossy = flat_lossy(side as u16, side as u16);
    let bytes = extended(ALPHA, side, &[(b"ALPH", &alpha), (b"VP8 ", &lossy)]);
    assert_eq!(decoded(&bytes).0, Ok((850, 850)));
}

#[test]
fn a_file_over_64_mb_is_too_large() {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.resize(MAX_IMAGE_BYTES + 1, 0);
    refused("a byte over", &bytes);
    bytes.pop();
    assert_eq!(decoded(&bytes).0, Err(NotDrawn::Invalid));
}

#[test]
fn a_picture_over_the_sides_or_the_pixels_is_too_large_before_it_takes_memory() {
    let long = MAX_IMAGE_SIDE + 1;
    // 40,000,000 and 6,400 more.
    let (wide, high) = (6_400, 6_251);
    assert!(u64::from(wide * high) > MAX_IMAGE_PIXELS);
    for (width, height) in [
        (long, 1),
        (1, long),
        (wide, high),
        (2_000_000_000, 2_000_000_000),
    ] {
        refused(
            &format!("png {width} {height}"),
            &png(width, height, None, &[]),
        );
    }
    for (width, height) in [
        (long as u16, 1),
        (wide as u16, high as u16),
        (u16::MAX, u16::MAX),
    ] {
        refused(
            &format!("gif screen {width}"),
            &gif((width, height), (1, 1)),
        );
        refused(&format!("gif frame {width}"), &gif((1, 1), (width, height)));
        let jpeg = progressive_jpeg(width, height.min(8_000));
        refused(&format!("jpeg {width}"), &jpeg[..jpeg.len().min(400)]);
    }
    for (width, height) in [(16_384, 16_384), (wide, high), (1 << 24, 200)] {
        let bytes = webp(&[(b"VP8X", vp8x(0, width, height)), (b"VP8L", vp8l(1, 1))]);
        refused(&format!("webp {width} {height}"), &bytes);
    }
    refused("lossless", &webp(&[(b"VP8L", vp8l(16_384, 16_384))]));
    refused("lossy", &webp(&[(b"VP8 ", vp8(16_383, 16_383))]));
    // What is within both is read, and is found to be cut.
    let (given, _) = decoded(&png(MAX_IMAGE_SIDE, 2_441, None, &[]));
    assert_eq!(given, Err(NotDrawn::Invalid));
}

/// A lossy picture has a size of its own, which the library takes memory for
/// before it compares the two.
#[test]
fn a_lossy_picture_larger_than_its_screen_takes_no_memory() {
    let large = vp8(16_383, 16_383);
    let still = webp(&[(b"VP8X", vp8x(0, 1, 1)), (b"VP8 ", large.clone())]);
    refused("still", &still);
    let mut frame = [u24(0), u24(0), u24(0), u24(0), u24(0)].concat();
    frame.push(0);
    riff_chunk(&mut frame, b"VP8 ", &large);
    let animation = vec![0; 6];
    let moving = webp(&[
        (b"VP8X", vp8x(0x02, 1, 1)),
        (b"ANIM", animation),
        (b"ANMF", frame),
    ]);
    refused("animated", &moving);
}

#[test]
fn a_progressive_jpeg_at_the_limit_stays_within_the_memory() {
    let (given, most) = decoded(&progressive_jpeg(6_320, 6_320));
    assert_eq!(given, Ok((850, 850)));
    eprintln!("progressive jpeg of inks: {most} bytes");
    assert!(most < MOST_MEMORY, "{most} bytes");
}

#[test]
fn a_sequential_jpeg_of_many_scans_at_the_limit_stays_within_the_memory() {
    let (given, most) = decoded(&jpeg_of_four_scans(6_320, 6_320));
    assert_eq!(given, Ok((850, 850)));
    eprintln!("sequential jpeg of inks: {most} bytes");
    assert!(most < MOST_MEMORY, "{most} bytes");
}

/// A JPEG of `scans` scans, each of all the first differences.
fn progressive_jpeg_of_scans(scans: usize) -> Vec<u8> {
    let one = progressive_jpeg(64, 64);
    let start = one.windows(2).position(|at| at == [0xFF, 0xDA]).unwrap();
    let scan = &one[start..one.len() - 2];
    [&one[..start], &scan.repeat(scans), &[0xFF, 0xD9]].concat()
}

/// A sequential JPEG of `scans` scans: all but the last three of the first
/// ink, since none is read once every ink has had one.
fn sequential_jpeg_of_scans(scans: usize) -> Vec<u8> {
    let four = jpeg_of_four_scans(64, 64);
    let start = four.windows(2).position(|at| at == [0xFF, 0xDA]).unwrap();
    let all = &four[start..four.len() - 2];
    let each = all.len() / 4;
    let (first, others) = all.split_at(each);
    let first = first.repeat(scans - 3);
    [&four[..start], &first, others, &[0xFF, 0xD9]].concat()
}

/// Each scan goes through the whole picture, so their number is its time.
#[test]
fn a_jpeg_of_more_than_30_scans_is_invalid() {
    for of in [progressive_jpeg_of_scans, sequential_jpeg_of_scans] {
        assert_eq!(decoded(&of(30)).0, Ok((64, 64)));
        assert_eq!(decoded(&of(31)).0, Err(NotDrawn::Invalid));
    }
}

/// Nothing decoded of a file is kept beyond what its picture needs.
#[test]
fn a_small_file_that_unpacks_to_a_gigabyte_stays_within_the_memory() {
    let zeros = a_gigabyte_of_zeros();
    let profile = [b"name\0\0".as_slice(), &zeros].concat();
    let text = [b"key\0\0".as_slice(), &zeros].concat();
    let files = [
        ("data", png(1, 1, None, &zeros)),
        (
            "profile",
            png(1, 1, Some((b"iCCP", &profile)), &zeros[..64]),
        ),
        ("text", png(1, 1, Some((b"zTXt", &text)), &zeros[..64])),
    ];
    for (what, bytes) in files {
        let (given, most) = decoded(&bytes);
        eprintln!("{what}: {given:?}, {most} bytes");
        // Text and a colour profile are not unpacked at all.
        let limit = if what == "data" { MOST_MEMORY } else { LITTLE };
        assert!(most < limit, "{most} bytes: {what}");
    }
}

#[test]
fn a_panic_of_a_decoder_is_a_reason() {
    panic_on("an image that panics");
    // One pixel of black, stored.
    let black = [0x78, 0x01, 1, 2, 0, 0xFD, 0xFF, 0, 0, 0, 2, 0, 1];
    let mut bytes = png(1, 1, None, &black);
    assert_eq!(decoded(&bytes).0, Ok((1, 1)));
    bytes.extend(b"an image that panics");
    assert_eq!(decoded(&bytes).0, Err(NotDrawn::Invalid));
    assert!(!pathlamp_draw::is_drawing());
}
