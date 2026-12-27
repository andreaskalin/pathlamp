//! What held of the look of markdown shown as it is written before it had
//! the colours of the rendered view, and still does (markdown 6,
//! markdown-source-colours): its links are coloured, other text is plain,
//! and on a terminal without colours nothing is painted.

mod source_colours_common;

use pathlamp_term::{ColorDepth, detect};
use pathlamp_theme::{Style, Underline};
use serde_json::json;
use source_colours_common::*;

#[test]
fn a_file_with_nothing_in_it_that_has_a_colour_is_plain() {
    let text = "Just words,\nand more.\n\n- an item\n\n> a quote\n\nend\n";
    let mut v = written(text, TALL);
    v.settle();
    assert_painted(&mut v, "dark", text, &[]);
}

#[test]
fn all_that_is_written_of_a_link_is_coloured() {
    assert_colours(
        "a [link](a.md \"its title\") here, a [text][ref], a [short] and [so][],\n\
         <https://example.org/x>, https://example.org/bare and [not one].\n\n\
         [ref]: b.md\n[short]: c.md\n[so]: d.md\n\nend\n",
        &[
            ("[link](a.md \"its title\")", "link+link"),
            ("[text][ref]", "link+link"),
            ("[short] ", "link+link"),
            (" and [so]", "plain"),
            ("[so][]", "link+link"),
            ("<https://example.org/x>", "link+link"),
            ("https://example.org/bare", "link+link"),
        ],
    );
}

const TEXT: &str = "\
---
title: T
---

# Head

some *slanted*, **strong**, ~~struck~~ and `code`, **a [link](a.md)**

```rust
fn main() {}
```

<div>
***

end
";

/// Without colours a link is underlined and the cursor's row bold, and that
/// is all, whatever attributes the terminal has. Nothing asks for tokens.
#[test]
fn without_colours_nothing_is_asked_for_and_nothing_painted() {
    let none = caps(ColorDepth::None);
    let refused = {
        let names = |name: &str| (name == "NO_COLOR").then(|| "1".to_owned());
        let color = detect(&names, &Default::default()).caps.color;
        assert_eq!(color, ColorDepth::None);
        caps(color)
    };
    assert!(none.italic && none.strikethrough, "the premise");
    for caps in [none, refused] {
        let mut v = viewer_prepared(&[("doc.md", TEXT)], caps, TALL, |_| {});
        v.write_out();
        for reloads in [false, true] {
            let text = if reloads {
                let text = TEXT.replace("# Head", "## Another head");
                v.save(&text);
                v.ok("doc.reload", json!({}));
                text
            } else {
                TEXT.to_owned()
            };
            for theme in THEMES {
                v.theme(theme);
                assert_bare(&mut v, &text);
            }
            v.settle();
            assert_bare(&mut v, &text);
            assert_eq!(v.colourings(), 0, "a job was started");
        }
        v.render();
        v.write_out();
        assert_eq!(v.colourings(), 0, "a job was started");
        assert!(
            v.events()
                .iter()
                .all(|event| event.name != "doc.progressed")
        );
    }
}

#[track_caller]
fn assert_bare(v: &mut Viewer, text: &str) {
    let link = place_of(text, "[link](a.md)");
    let cells = v.cells();
    assert!(cells.len() > 100, "{}", cells.len());
    for drawn in cells {
        let expected = Style {
            bold: drawn.on_cursor,
            underline: if link.contains(&drawn.at) {
                Underline::Single
            } else {
                Underline::None
            },
            ..Style::default()
        };
        assert_eq!(drawn.style, expected, "{:?} at {}", drawn.text, drawn.at);
    }
}
