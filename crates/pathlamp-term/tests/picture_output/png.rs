//! Files that are PNGs as far as their blocks go: enough for the model to
//! know a whole one from one cut off.

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

fn block(png: &mut Vec<u8>, kind: &[u8; 4], content: &[u8]) {
    png.extend((content.len() as u32).to_be_bytes());
    png.extend(kind);
    png.extend(content);
    png.extend([0; 4]);
}

/// `width` by `height` pixels, with `data` for the pixels.
pub fn with_data(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut png = SIGNATURE.to_vec();
    let mut header = [width.to_be_bytes(), height.to_be_bytes()].concat();
    header.extend([8, 2, 0, 0, 0]);
    block(&mut png, b"IHDR", &header);
    block(&mut png, b"IDAT", data);
    block(&mut png, b"IEND", b"");
    png
}

/// `width` by `height` pixels, with `length` bytes of noise, the same for
/// the same `seed`.
pub fn noise(width: u32, height: u32, length: usize, seed: u64) -> Vec<u8> {
    let mut state = seed + 1;
    let mut data = Vec::with_capacity(length + 8);
    while data.len() < length {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        data.extend((state ^ (state >> 29)).to_le_bytes());
    }
    data.truncate(length);
    with_data(width, height, &data)
}

/// The width and height `png` says it has, when it is whole.
pub fn size_of_whole(png: &[u8]) -> Option<(u32, u32)> {
    let number = |at: usize| {
        let bytes = png.get(at..at + 4)?;
        Some(u32::from_be_bytes(bytes.try_into().ok()?))
    };
    if !png.starts_with(SIGNATURE) || png.get(12..16)? != b"IHDR" {
        return None;
    }
    let mut at = SIGNATURE.len();
    loop {
        let length = number(at)? as usize;
        let kind = png.get(at + 4..at + 8)?;
        at += 12 + length;
        if kind == b"IEND" {
            return (at == png.len()).then_some((number(16)?, number(20)?));
        }
    }
}
