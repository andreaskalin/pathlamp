//! An image that may have a picture is something to draw, as a formula on lines
//! of its own is (markdown 6, images-in-the-terminal): what copies, selects and
//! searches asks for it by these. One that may have none is not.

use pathlamp_core::{Document, Session, drawable, drawables, is_within_a_line};
use pathlamp_layout::{DrawnId, images_in};
use pathlamp_model::Block;
use serde_json::json;

fn opened(text: &str) -> (Document, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.md");
    std::fs::write(&path, text).unwrap();
    let mut session = Session::new();
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    (session.current_plain().unwrap().clone(), dir)
}

fn images(blocks: &[Block]) -> Vec<DrawnId> {
    let of = |block: &Block| {
        let mut found: Vec<_> = images_in(block).map(|image| image.id).collect();
        found.extend(images(&block.children));
        found
    };
    blocks.iter().flat_map(of).collect()
}

/// The source of all there is to draw in `text`.
fn sources(text: &str) -> Vec<String> {
    let (document, _dir) = opened(text);
    let found = drawables(&document, 0..text.len()).into_iter();
    found.map(|(_, source)| text[source].to_owned()).collect()
}

const ALL: &str = "\
above
![a](a.png)
$$x$$
[![b](b.png)](u.md)

- ![c](c.png \"t\")
  so $y$

> ![d](d.png)

```mermaid
flowchart TD
    a --> b
```

e[^1]

[^1]: ![f](f.png)
";

#[test]
fn images_are_among_what_is_drawn_each_with_its_source_in_order() {
    assert_eq!(
        sources(ALL),
        [
            "![a](a.png)",
            "$$x$$",
            "[![b](b.png)](u.md)",
            "![c](c.png \"t\")",
            "$y$",
            "![d](d.png)",
            "```mermaid\nflowchart TD\n    a --> b\n```",
            "![f](f.png)",
        ]
    );
}

#[test]
fn an_image_is_something_to_draw_and_not_within_a_line() {
    let (document, _dir) = opened(ALL);
    let images = images(&document.blocks);
    assert_eq!(images.len(), 5, "the premise");
    let known = drawables(&document, 0..ALL.len());
    for id in images {
        assert!(drawable(&document, id.clone()).is_some(), "{id:?}");
        assert!(!is_within_a_line(&document, &id), "{id:?}");
        assert!(known.iter().any(|(known, _)| *known == id), "{id:?}");
    }
}

/// The part that is asked for need only touch it.
#[test]
fn only_those_with_a_byte_in_the_part_that_is_asked_for() {
    let text = "![a](a.png)\nso\n![b](b.png)\n\n![c](c.png)\n";
    let (document, _dir) = opened(text);
    let within = |range| -> Vec<usize> {
        let found = drawables(&document, range).into_iter();
        found.map(|(_, source)| source.start).collect()
    };
    assert_eq!(within(0..1), [0]);
    assert_eq!(within(10..16), [0, 15]);
    assert!(within(11..15).is_empty());
    assert_eq!(within(25..28), [15]);
    assert_eq!(within(26..text.len()), [28]);
}

#[test]
fn an_image_that_is_text_is_nothing_to_draw() {
    for text in [
        "so ![a](a.png)\n",
        "# ![a](a.png)\n",
        "| ![a](a.png) |\n|---|\n",
        "![a](a.png) ![b](b.png)\n",
        "<img src=\"a.png\">\n",
        "[a](a.png)\n",
    ] {
        assert_eq!(sources(text), [] as [&str; 0], "{text:?}");
    }
}
