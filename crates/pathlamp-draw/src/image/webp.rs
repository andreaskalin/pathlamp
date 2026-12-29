//! The chunks of a WebP, read where the library does not say what they hold.

use super::source::Part;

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
