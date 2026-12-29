//! The chunks of a WebP, which say what the library may decode of it.

use super::source::Part;
use super::within;
use crate::{MAX_LOSSLESS_BYTES, NotDrawn};

/// The flag of `VP8X` for an animation.
const ANIMATION: u8 = 0x02;

/// The name of a chunk and what it holds.
type Chunk<'a> = (&'a [u8], &'a [u8]);

/// The chunks that `bytes` are, one after another from their start: the name of each and what it holds, or as much of it as is there.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = Chunk<'_>> {
    let mut rest = bytes;
    std::iter::from_fn(move || {
        let (head, after) = rest.split_at_checked(8)?;
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        // A chunk of an odd length has a byte after it.
        rest = after.get(length + length % 2..).unwrap_or_default();
        Some((&head[..4], &after[..length.min(after.len())]))
    })
}

/// What follows the twelve bytes a WebP begins with.
fn after_header(bytes: &[u8]) -> &[u8] {
    bytes.get(12..).unwrap_or_default()
}

/// What the first chunk of the name `name` in `bytes` holds.
fn find<'a>(bytes: &'a [u8], name: &[u8]) -> Option<&'a [u8]> {
    let found = chunks(bytes).find(|&(found, _)| found == name);
    found.map(|(_, data)| data)
}

/// Judges `bytes` before the library sees them. A WebP of one of these forms
/// is given to it, and no other, with every picture it could decode judged
/// where it stands:
///
/// - `VP8 ` or `VP8L` first, and no other chunk of a picture after it;
/// - `VP8X` first and, without the flag of an animation, one `VP8 ` with at
///   most one `ALPH`, or one `VP8L`, and no `ANMF`;
/// - with the flag, `ANMF` frames and no picture beside them, each of which
///   begins with `VP8L`, or with `VP8 ` or `ALPH` and `VP8 `.
///
/// Chunks of other names are passed over by the library, as are those after
/// the picture of a frame. The walk goes to the end of the file, whatever
/// length its header says, as the library's may.
pub(super) fn judge(bytes: &[u8]) -> Result<(), NotDrawn> {
    let mut rest = chunks(after_header(bytes));
    match rest.next() {
        Some((b"VP8 ", data)) => {
            lossy(data)?;
            no_picture(rest)
        }
        Some((b"VP8L", data)) => {
            lossless(data)?;
            no_picture(rest)
        }
        // Of another length, the library would read its 10 bytes all the
        // same, and go on elsewhere.
        Some((b"VP8X", header @ &[flags, ..])) if header.len() == 10 => {
            if flags & ANIMATION == 0 {
                still(rest)
            } else {
                moving(rest)
            }
        }
        _ => Err(NotDrawn::Invalid),
    }
}

/// Whether a chunk of this name holds a picture, or a part of one.
fn is_picture(name: &[u8]) -> bool {
    matches!(name, b"VP8 " | b"VP8L" | b"ALPH" | b"ANMF")
}

fn no_picture<'a>(mut rest: impl Iterator<Item = Chunk<'a>>) -> Result<(), NotDrawn> {
    if rest.any(|(name, _)| is_picture(name)) {
        return Err(NotDrawn::Invalid);
    }
    Ok(())
}

/// The chunks after `VP8X` of a picture that does not move.
fn still<'a>(rest: impl Iterator<Item = Chunk<'a>>) -> Result<(), NotDrawn> {
    let [mut alphas, mut lossies, mut losslesses] = [0; 3];
    for (name, data) in rest {
        match name {
            b"ALPH" => {
                alpha(data)?;
                alphas += 1;
            }
            b"VP8 " => {
                lossy(data)?;
                lossies += 1;
            }
            b"VP8L" => {
                lossless(data)?;
                losslesses += 1;
            }
            b"ANMF" => return Err(NotDrawn::Invalid),
            _ => {}
        }
    }
    match (alphas, lossies, losslesses) {
        (0 | 1, 1, 0) | (0, 0, 1) => Ok(()),
        _ => Err(NotDrawn::Invalid),
    }
}

/// The chunks after `VP8X` of an animation.
fn moving<'a>(rest: impl Iterator<Item = Chunk<'a>>) -> Result<(), NotDrawn> {
    for (name, data) in rest {
        match name {
            b"ANMF" => frame(data)?,
            _ if is_picture(name) => return Err(NotDrawn::Invalid),
            _ => {}
        }
    }
    Ok(())
}

/// What an `ANMF` holds: where the frame is, and its picture.
fn frame(data: &[u8]) -> Result<(), NotDrawn> {
    let size = part(data).map(|part| (part.width, part.height));
    let mut rest = chunks(data.get(16..).unwrap_or_default());
    match rest.next() {
        Some((b"VP8L", data)) => lossless(data),
        Some((b"VP8 ", data)) => lossy_of(data, size),
        Some((b"ALPH", data)) => {
            alpha(data)?;
            // The library takes the chunk after it for the colours, whatever
            // its name.
            match rest.next() {
                Some((b"VP8 ", data)) => lossy_of(data, size),
                _ => Err(NotDrawn::Invalid),
            }
        }
        _ => Err(NotDrawn::Invalid),
    }
}

/// A lossy picture says its size itself, apart from the screen or the frame
/// it is on, and the library takes the memory for that before it compares
/// the two.
fn lossy(data: &[u8]) -> Result<(u32, u32), NotDrawn> {
    // A tag of 3 bytes, whose lowest bit is 0 for a key frame, a start code,
    // and 14 bits of each side.
    let &[tag, _, _, 0x9D, 0x01, 0x2A, a, b, c, d, ..] = data else {
        return Err(NotDrawn::Invalid);
    };
    if tag & 1 != 0 {
        return Err(NotDrawn::Invalid);
    }
    let side = |low, high| u32::from(u16::from_le_bytes([low, high]) & 0x3FFF);
    let (width, height) = (side(a, b), side(c, d));
    within(width, height)?;
    Ok((width, height))
}

/// A lossy picture of a frame, which is of the size of the frame.
fn lossy_of(data: &[u8], frame: Option<(u32, u32)>) -> Result<(), NotDrawn> {
    if Some(lossy(data)?) != frame {
        return Err(NotDrawn::Invalid);
    }
    Ok(())
}

/// What the library keeps of the codes of a lossless stream grows with its
/// bytes, and it has no limit of its own.
fn lossless(data: &[u8]) -> Result<(), NotDrawn> {
    short(data)?;
    // A signature, and 14 bits of each side less one.
    let &[0x2F, a, b, c, d, ..] = data else {
        return Err(NotDrawn::Invalid);
    };
    let sides = u32::from_le_bytes([a, b, c, d]);
    within((sides & 0x3FFF) + 1, (sides >> 14 & 0x3FFF) + 1)
}

/// The first byte of `ALPH` says whether what follows is a lossless stream.
fn alpha(data: &[u8]) -> Result<(), NotDrawn> {
    if data.first().is_some_and(|how| how & 3 == 1) {
        short(data)?;
    }
    Ok(())
}

fn short(lossless: &[u8]) -> Result<(), NotDrawn> {
    if lossless.len() > MAX_LOSSLESS_BYTES {
        return Err(NotDrawn::TooLarge);
    }
    Ok(())
}

/// Where the first frame of an animation is on the screen.
pub(super) fn first_frame(bytes: &[u8]) -> Option<Part> {
    part(find(after_header(bytes), b"ANMF")?)
}

/// Where the frame that an `ANMF` holds is on the screen.
fn part(frame: &[u8]) -> Option<Part> {
    let number = |at: usize| {
        let bytes = frame.get(at..at + 3)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], 0]))
    };
    // Half the column and row, and each side less one.
    Some(Part {
        left: number(0)? * 2,
        top: number(3)? * 2,
        width: number(6)? + 1,
        height: number(9)? + 1,
    })
}
