// Writes PNG files for the tests of images in a document (markdown 6,
// images-in-the-terminal), so that no picture is kept in git. No crate has this
// file as part of it: a test takes it in with `#[path]`.
//
// Nothing in them is compressed, so a file is as large as its pixels.

#![allow(dead_code)]

/// A PNG whose pixels are what `colour` says of their column and row.
pub fn png(width: u32, height: u32, mut colour: impl FnMut(u32, u32) -> [u8; 3]) -> Vec<u8> {
    let mut rows = Vec::new();
    for y in 0..height {
        rows.push(0);
        for x in 0..width {
            rows.extend(colour(x, y));
        }
    }
    // Not compressed: each part of a stored block has its length.
    let mut data = vec![0x78, 0x01];
    let parts = rows.chunks(65_535).count();
    for (n, part) in rows.chunks(65_535).enumerate() {
        data.push(u8::from(n + 1 == parts));
        let length = u16::try_from(part.len()).unwrap();
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(part);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for part in rows.chunks(5000) {
        for byte in part {
            a += u32::from(*byte);
            b += a;
        }
        (a, b) = (a % 65_521, b % 65_521);
    }
    data.extend((b << 16 | a).to_be_bytes());
    written(width, height, &data)
}

/// A file whose header is right and whose pixels are not there.
pub fn damaged(width: u32, height: u32) -> Vec<u8> {
    written(width, height, b"no pixels")
}

fn written(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let table: Vec<u32> = (0..256)
        .map(|n| {
            (0..8).fold(n, |crc: u32, _| {
                (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
            })
        })
        .collect();
    let crc = |bytes: &[u8]| {
        !bytes.iter().fold(!0u32, |crc, byte| {
            table[usize::from(crc as u8 ^ byte)] ^ (crc >> 8)
        })
    };
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    // Red, green and blue, 8 bits each.
    header.extend([8, 2, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &header[..]), (b"IDAT", data), (b"IEND", &[])] {
        png.extend(u32::try_from(data.len()).unwrap().to_be_bytes());
        let from = png.len();
        png.extend(kind);
        png.extend(data);
        let sum = crc(&png[from..]);
        png.extend(sum.to_be_bytes());
    }
    png
}
