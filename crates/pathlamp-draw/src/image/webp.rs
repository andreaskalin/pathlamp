//! The chunks of a WebP, read where the library does not say what they hold.

use super::source::Part;
use super::within;
use crate::NotDrawn;

/// The chunks of `bytes`, what follows the twelve bytes a WebP begins with:
/// the name of each and what it holds, or as much of it as is there.
fn chunks(bytes: &[u8]) -> impl Iterator<Item = (&[u8], &[u8])> {
    let mut rest = bytes.get(12..).unwrap_or_default();
    std::iter::from_fn(move || {
        let (head, after) = rest.split_at_checked(8)?;
        let length = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        // A chunk of an odd length has a byte after it.
        rest = after.get(length + length % 2..).unwrap_or_default();
        Some((&head[..4], &after[..length.min(after.len())]))
    })
}

/// Where the first frame of an animation is on the screen.
pub(super) fn first_frame(bytes: &[u8]) -> Option<Part> {
    let (_, frame) = chunks(bytes).find(|(name, _)| *name == b"ANMF")?;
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
