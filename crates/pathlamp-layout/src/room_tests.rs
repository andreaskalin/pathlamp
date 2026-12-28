//! The room of the pictures in a paragraph is found with no layout of its text
//! (markdown 6, long-paragraph-few-layouts), which can be a megabyte. That it
//! is the right one is `tests/paragraph_room_width.rs`'s to say.

use pathlamp_markdown::parse;
use pathlamp_text::TextStore;

use crate::paragraph::LAID_OUT;
use crate::{BlockId, Glyphs, LayoutOptions, code_rooms, layout};

/// The paragraph by itself, and at some depth in containers; with the id it has.
const TEXTS: [(&str, &str); 7] = [
    ("a\n$$x$$\nb\n", "b1"),
    ("> a\n> $$x$$\n> b\n", "b1.1"),
    ("> [!NOTE]\n> a\n> $$x$$\n> b\n", "b1.1"),
    ("- a\n  $$x$$\n  b\n", "b1.1.1"),
    ("- [ ] a\n  $$x$$\n  b\n", "b1.1.1"),
    ("> 1. > a\n>    > $$x$$\n>    > b\n", "b1.1.1.1.1"),
    ("- [x]\n  $$x$$\n  b\n", "b1.1.1"),
];

/// How often text of a paragraph is laid out in `f`.
fn laid_out<T>(f: impl FnOnce() -> T) -> (usize, T) {
    LAID_OUT.set(0);
    let made = f();
    (LAID_OUT.get(), made)
}

#[test]
fn no_text_of_a_paragraph_is_laid_out_for_the_width_of_its_room() {
    let options = LayoutOptions::default();
    for (text, id) in TEXTS {
        let document = parse("t.md", TextStore::from_bytes(text.as_bytes()));
        let whole = || layout(&document, 40, &options, Glyphs::Unicode);
        assert!(laid_out(whole).0 > 0, "the premise: {text:?}");
        let ids: [BlockId; 1] = [id.into()];
        let rooms = || code_rooms(&document, &ids, 40, &options, Glyphs::Unicode);
        let (times, rooms) = laid_out(rooms);
        assert_eq!(rooms.keys().collect::<Vec<_>>(), [id], "{text:?}");
        assert_eq!(times, 0, "{text:?}");
    }
}
