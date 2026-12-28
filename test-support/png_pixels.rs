// The pixels of a PNG, for the tests of formulas as pictures (markdown 6,
// formula-bitmaps). No crate has this file as part of it: a test takes it in
// with `#[path]`.
//
// It reads what a picture with a colour and a transparency for each pixel is
// written as: 8 bits a channel, RGBA, not interlaced, in any of the filters
// and any form of deflate. Checksums are not looked at; all else that is wrong
// is an error. It knows nothing of the program that wrote the PNG.

#![allow(dead_code)]

/// A picture, each pixel as red, green, blue and how opaque it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    /// From the top left corner, row by row.
    pub pixels: Vec<[u8; 4]>,
}

/// The first and last column, and row, of some pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Extent {
    pub left: usize,
    pub top: usize,
    pub right: usize,
    pub bottom: usize,
}

impl Extent {
    pub fn width(&self) -> usize {
        self.right + 1 - self.left
    }

    pub fn height(&self) -> usize {
        self.bottom + 1 - self.top
    }
}

impl Pixels {
    pub fn at(&self, x: usize, y: usize) -> [u8; 4] {
        assert!(x < self.width);
        self.pixels[y * self.width + x]
    }

    /// Where the pixels are that `is` holds of; `None` if of none.
    pub fn extent(&self, is: impl Fn([u8; 4]) -> bool) -> Option<Extent> {
        let mut found: Option<Extent> = None;
        for (at, pixel) in self.pixels.iter().enumerate() {
            if is(*pixel) {
                let (x, y) = (at % self.width, at / self.width);
                let e = found.get_or_insert(Extent {
                    left: x,
                    top: y,
                    right: x,
                    bottom: y,
                });
                e.left = e.left.min(x);
                e.right = e.right.max(x);
                e.bottom = y;
            }
        }
        found
    }

    /// Where there is ink that covers half of its pixel or more: where an edge
    /// is, to half a pixel.
    pub fn ink(&self) -> Option<Extent> {
        self.extent(|[.., opaque]| opaque >= 128)
    }
}

const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

struct Parts {
    width: usize,
    height: usize,
    form: [u8; 5],
    data: Vec<u8>,
}

fn parts(png: &[u8]) -> Result<Parts, String> {
    let mut rest = png.strip_prefix(SIGNATURE).ok_or("no PNG")?;
    let mut parts = Parts {
        width: 0,
        height: 0,
        form: [0; 5],
        data: Vec::new(),
    };
    let number = |bytes: &[u8]| u32::from_be_bytes(bytes.try_into().unwrap()) as usize;
    loop {
        if rest.len() < 12 {
            return Err("cut off".into());
        }
        let length = number(&rest[..4]);
        let kind = &rest[4..8];
        let content = rest.get(8..8 + length).ok_or("cut off")?;
        match kind {
            b"IHDR" if length == 13 => {
                (parts.width, parts.height) = (number(&content[..4]), number(&content[4..8]));
                parts.form = content[8..].try_into().unwrap();
            }
            b"IDAT" => parts.data.extend(content),
            b"IEND" => break,
            _ => {}
        }
        rest = rest.get(12 + length..).ok_or("cut off")?;
    }
    if rest.len() != 12 {
        return Err("something after the end".into());
    }
    if parts.width == 0 || parts.height == 0 {
        return Err("no size".into());
    }
    Ok(parts)
}

/// The width and height in pixels of `png`, without a look at its pixels.
pub fn size(png: &[u8]) -> Result<(usize, usize), String> {
    parts(png).map(|parts| (parts.width, parts.height))
}

pub fn read(png: &[u8]) -> Result<Pixels, String> {
    let parts = parts(png)?;
    if parts.form != [8, 6, 0, 0, 0] {
        return Err(format!("not 8 bit RGBA in rows: {:?}", parts.form));
    }
    let (width, height) = (parts.width, parts.height);
    let bytes = inflate(parts.data.get(2..).ok_or("no data")?)?;
    let long = width * 4;
    if bytes.len() != (long + 1) * height {
        return Err(format!("{} bytes for {width} by {height}", bytes.len()));
    }
    let mut above = vec![0u8; long];
    let mut pixels = Vec::with_capacity(width * height);
    for row in bytes.chunks(long + 1) {
        let mut line = row[1..].to_vec();
        for i in 0..long {
            let (up, left) = (above[i], if i < 4 { 0 } else { line[i - 4] });
            let corner = if i < 4 { 0 } else { above[i - 4] };
            let guess = match row[0] {
                0 => 0,
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => paeth(left, up, corner),
                filter => return Err(format!("filter {filter}")),
            };
            line[i] = line[i].wrapping_add(guess);
        }
        pixels.extend(line.chunks(4).map(|p| <[u8; 4]>::try_from(p).unwrap()));
        above = line;
    }
    Ok(Pixels {
        width,
        height,
        pixels,
    })
}

fn paeth(left: u8, up: u8, corner: u8) -> u8 {
    let guess = i16::from(left) + i16::from(up) - i16::from(corner);
    let off = |of: u8| (guess - i16::from(of)).abs();
    if off(left) <= off(up) && off(left) <= off(corner) {
        left
    } else if off(up) <= off(corner) {
        up
    } else {
        corner
    }
}

// ---- Deflate (RFC 1951) ----

struct Bits<'a> {
    bytes: &'a [u8],
    /// In bits.
    at: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Result<usize, String> {
        let byte = self.bytes.get(self.at / 8).ok_or("the data is cut off")?;
        let bit = byte >> (self.at % 8) & 1;
        self.at += 1;
        Ok(bit.into())
    }

    /// A number of `count` bits, the lowest first.
    fn number(&mut self, count: usize) -> Result<usize, String> {
        (0..count).try_fold(0, |number, at| Ok(number | self.bit()? << at))
    }
}

/// A Huffman code: how many codes there are of each length, and what they
/// stand for, in order.
struct Code {
    counts: [usize; 16],
    symbols: Vec<usize>,
}

impl Code {
    fn of(lengths: &[usize]) -> Code {
        let mut counts = [0; 16];
        for length in lengths {
            counts[*length] += 1;
        }
        counts[0] = 0;
        let mut symbols: Vec<_> = (0..lengths.len()).filter(|s| lengths[*s] > 0).collect();
        symbols.sort_by_key(|symbol| lengths[*symbol]);
        Code { counts, symbols }
    }

    fn next(&self, bits: &mut Bits) -> Result<usize, String> {
        let (mut code, mut first, mut index) = (0, 0, 0);
        for count in &self.counts[1..] {
            code |= bits.bit()?;
            if code < first + count {
                return Ok(self.symbols[index + code - first]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("no such code".into())
    }
}

fn inflate(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut bits = Bits { bytes, at: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()? == 1;
        match bits.number(2)? {
            0 => {
                let start = bits.at.div_ceil(8);
                let head = bytes.get(start..start + 4).ok_or("cut off")?;
                let length = usize::from(u16::from_le_bytes([head[0], head[1]]));
                let stored = bytes.get(start + 4..start + 4 + length);
                out.extend(stored.ok_or("cut off")?);
                bits.at = (start + 4 + length) * 8;
            }
            1 => {
                let mut lengths = [8; 288];
                lengths[144..256].fill(9);
                lengths[256..280].fill(7);
                block(
                    &mut bits,
                    &mut out,
                    &Code::of(&lengths),
                    &Code::of(&[5; 30]),
                )?;
            }
            2 => {
                let (letters, distances) = codes(&mut bits)?;
                block(&mut bits, &mut out, &letters, &distances)?;
            }
            _ => return Err("no such block".into()),
        }
        if last {
            return Ok(out);
        }
    }
}

/// The codes that a block brings with it.
fn codes(bits: &mut Bits) -> Result<(Code, Code), String> {
    const ORDER: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let letters = bits.number(5)? + 257;
    let distances = bits.number(5)? + 1;
    let count = bits.number(4)? + 4;
    let mut lengths = [0; 19];
    for at in &ORDER[..count] {
        lengths[*at] = bits.number(3)?;
    }
    let code = Code::of(&lengths);
    let mut lengths = Vec::new();
    while lengths.len() < letters + distances {
        let (length, times) = match code.next(bits)? {
            16 => {
                let before = *lengths.last().ok_or("nothing to repeat")?;
                (before, 3 + bits.number(2)?)
            }
            17 => (0, 3 + bits.number(3)?),
            18 => (0, 11 + bits.number(7)?),
            length => (length, 1),
        };
        lengths.extend(std::iter::repeat_n(length, times));
    }
    if lengths.len() > letters + distances {
        return Err("too many lengths".into());
    }
    let (letters, distances) = lengths.split_at(letters);
    Ok((Code::of(letters), Code::of(distances)))
}

fn block(
    bits: &mut Bits,
    out: &mut Vec<u8>,
    letters: &Code,
    distances: &Code,
) -> Result<(), String> {
    loop {
        let symbol = letters.next(bits)?;
        match symbol {
            0..256 => out.push(symbol as u8),
            256 => return Ok(()),
            _ => {
                let length = match symbol - 257 {
                    n @ 0..8 => n + 3,
                    n @ 8..28 => {
                        let extra = n / 4 - 1;
                        ((4 + n % 4) << extra) + 3 + bits.number(extra)?
                    }
                    28 => 258,
                    _ => return Err("no such length".into()),
                };
                let far = match distances.next(bits)? {
                    n @ 0..4 => n + 1,
                    n @ 4..30 => {
                        let extra = n / 2 - 1;
                        ((2 + n % 2) << extra) + 1 + bits.number(extra)?
                    }
                    _ => return Err("no such distance".into()),
                };
                let from = out.len().checked_sub(far).ok_or("before the start")?;
                for at in from..from + length {
                    out.push(out[at]);
                }
            }
        }
    }
}
