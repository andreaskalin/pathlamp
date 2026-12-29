//! The chunks of a WebP, read where the library does not say what they hold.

use super::source::Part;
use super::within;
use crate::{MAX_LOSSLESS_BYTES, NotDrawn};

/// The flag of `VP8X` for an animation.
const ANIMATION: u8 = 0x02;

/// The chunks that `bytes` are, one after another from their start: the name of each and what it holds, or as much of it as is there.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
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

/// Whether what the library reads of `bytes` as lossless streams is short
/// enough: what it keeps of their codes grows with their bytes, and it has no
/// limit of its own. It reads no further than a chunk says it is, takes the
/// first chunk of a name, without `VP8X` the first chunk alone, and of an
/// animation the first chunk of the first frame.
pub(super) fn lossless_within(bytes: &[u8]) -> Result<(), NotDrawn> {
    let all = after_header(bytes);
    let Some(first) = chunks(all).next() else {
        return Ok(());
    };
    if first.0 != b"VP8X" {
        return short(first);
    }
    // The flags are where they are, whatever length the header says.
    if bytes.get(20).is_some_and(|flags| flags & ANIMATION != 0) {
        // A frame has 16 bytes of its own before its chunks.
        let frame = find(all, b"ANMF").and_then(|frame| frame.get(16..));
        let inner = frame.and_then(|frame| chunks(frame).next());
        return inner.map_or(Ok(()), short);
    }
    // Both, though one may be left alone: the library does not look past the
    // length of the file that its header says, and this does.
    let each = [b"VP8L", b"ALPH"].map(|name| Some((&name[..], find(all, name)?)));
    each.into_iter().flatten().try_for_each(short)
}

/// Whether a chunk, if it is a lossless stream, is short enough. The first
/// byte of `ALPH` says whether it is one.
fn short((name, data): (&[u8], &[u8])) -> Result<(), NotDrawn> {
    let lossless = match name {
        b"VP8L" => true,
        b"ALPH" => data.first().is_some_and(|how| how & 3 == 1),
        _ => false,
    };
    if lossless && data.len() > MAX_LOSSLESS_BYTES {
        return Err(NotDrawn::TooLarge);
    }
    Ok(())
}

/// Where the first frame of an animation is on the screen.
pub(super) fn first_frame(bytes: &[u8]) -> Option<Part> {
    let frame = find(after_header(bytes), b"ANMF")?;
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

/// Whether every lossy picture in `bytes` may be decoded. It says its size
/// itself, apart from the screen it is on, and the library takes the memory
/// for that before it compares the two. So all that looks like the start of
/// one is asked, wherever it is.
pub(super) fn lossy_within(bytes: &[u8]) -> Result<(), NotDrawn> {
    // The name of the chunk, its length, a tag of 3 bytes, a start code, and
    // 14 bits of each side.
    for start in bytes.windows(18) {
        if start.starts_with(b"VP8 ") && start[11..14] == [0x9D, 0x01, 0x2A] {
            let side = |at| u32::from(u16::from_le_bytes([start[at], start[at + 1]]) & 0x3FFF);
            within(side(14), side(16))?;
        }
    }
    Ok(())
}
