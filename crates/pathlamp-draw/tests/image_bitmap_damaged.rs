//! Files of each kind, cut and changed: an answer or a reason, never a panic,
//! and never a picture larger than its room or than the image.

#![cfg(feature = "pictures")]

use std::cell::Cell;
use std::sync::Once;

use pathlamp_draw::{MAX_BITMAP_SIDE, image_bitmap};
use proptest::prelude::*;
use proptest::sample::Index;

const FILES: &[&[u8]] = &[
    include_bytes!("images/rgb.png"),
    include_bytes!("images/interlaced.png"),
    include_bytes!("images/palette.png"),
    include_bytes!("images/sixteen.png"),
    include_bytes!("images/grey-clear.png"),
    include_bytes!("images/offset.gif"),
    include_bytes!("images/interlaced.gif"),
    include_bytes!("images/colour.jpg"),
    include_bytes!("images/subsampled.jpg"),
    include_bytes!("images/progressive.jpg"),
    include_bytes!("images/grey.jpg"),
    include_bytes!("images/cmyk-progressive.jpg"),
    include_bytes!("images/ycck.jpg"),
    include_bytes!("images/lossless-alpha.webp"),
    include_bytes!("images/lossy.webp"),
    include_bytes!("images/lossy-alpha.webp"),
    include_bytes!("images/offset.webp"),
    include_bytes!("images/about-lossy.webp"),
    include_bytes!("images/about-lossless.webp"),
    include_bytes!("images/about-moving-lossy.webp"),
    include_bytes!("images/about-moving-lossless.webp"),
];

thread_local! {
    static PANICKED: Cell<bool> = const { Cell::new(false) };
}

/// A panic of a decoder is caught, so it is seen here or nowhere.
fn note_panics() {
    static HOOKED: Once = Once::new();
    HOOKED.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |panic| {
            PANICKED.set(true);
            before(panic);
        }));
    });
}

/// `file` with the bytes of `changes` put at their places, and cut at `cut`.
fn damaged(file: &[u8], changes: &[(Index, u8)], cut: Option<Index>) -> Vec<u8> {
    let mut bytes = file.to_vec();
    for (at, byte) in changes {
        let at = at.index(bytes.len());
        bytes[at] = *byte;
    }
    if let Some(cut) = cut {
        bytes.truncate(cut.index(bytes.len() + 1));
    }
    bytes
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(4_000))]

    #[test]
    fn a_damaged_file_gives_an_answer_or_a_reason(
        file in proptest::sample::select(FILES),
        changes in proptest::collection::vec((any::<Index>(), any::<u8>()), 0..6),
        cut in proptest::option::weighted(0.3, any::<Index>()),
        room in (0u32..20, 0u32..20),
    ) {
        note_panics();
        PANICKED.set(false);
        let bytes = damaged(file, &changes, cut);
        let whole = image_bitmap(&bytes, 1, (u32::MAX, u32::MAX), (1, 1));
        let made = image_bitmap(&bytes, 1, room, (1, 1));
        prop_assert!(!PANICKED.get(), "a panic");
        if let Ok(made) = made {
            let whole = whole.expect("the same file in a larger room");
            prop_assert!(made.width <= room.0.max(1) && made.height <= room.1.max(1));
            prop_assert!(made.width <= whole.width && made.height <= whole.height);
            prop_assert!(whole.width.max(whole.height) <= MAX_BITMAP_SIDE);
        }
    }
}
