//! An alt text of blanks alone shows nothing, so it counts as an empty one.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, LayoutOptions, layout};

#[test]
fn an_alt_text_of_spaces_alone_is_an_empty_one() {
    for md in ["![ ](i.png)", "![   ](i.png)", "![` `](i.png)"] {
        let l = layout(&doc(md), 80, &LayoutOptions::default(), Glyphs::Unicode);
        assert_eq!(texts(&l), ["[image]"], "{md:?}");
    }
}
