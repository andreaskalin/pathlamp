//! What a hostile image file may take, in a process of its own: its allocator
//! counts the memory of each test's thread and gives no more than [`CEILING`].
//!
//! Counts only, no times. The files are built here.

#![cfg(feature = "pictures")]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use pathlamp_draw::{
    MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE, NotDrawn, image_bitmap, panic_on,
};

/// The most memory a decoding may have at once, the file not counted. The
/// worst measured is a sequential JPEG of inks in four scans, 724 MiB. A
/// lossless WebP is the exception: the library has no limit on the codes it
/// keeps, and one of 23 MB was measured to take 1,169 MiB.
const MOST_MEMORY: isize = 768 << 20;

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
    let given = image_bitmap(bytes, 1, (1_700, 850)).map(|made| (made.width, made.height));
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
        assert!(most < MOST_MEMORY, "{most} bytes: {what}");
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
