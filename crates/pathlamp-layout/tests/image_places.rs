//! The position map where there are images: the alt text is at its own
//! bytes, and what is added round it, `[image: ` and `]`, is no source, as
//! the marks of a list are none.

mod common;

use common::doc;
use pathlamp_layout::{Cell, Glyphs, Layout, LayoutOptions, layout};
use pathlamp_text::{graphemes, width_of};
use proptest::prelude::*;

fn lay_at(md: &str, columns: usize) -> Layout {
    layout(
        &doc(md),
        columns,
        &LayoutOptions::default(),
        Glyphs::Unicode,
    )
}

/// Whether a run shows an image: its class is `image`, or that under a
/// heading's.
fn of_an_image(class: &str) -> bool {
    class == "image" || class.ends_with(".image")
}

/// Each grapheme of an image that is no blank, in the order of the
/// lines, with its first cell.
fn image_cells(l: &Layout) -> Vec<(String, Cell)> {
    let mut out = Vec::new();
    for (line, shown) in l.lines.iter().enumerate() {
        let mut col = 0;
        for run in &shown.runs {
            for g in graphemes(&run.text) {
                if of_an_image(&run.class) && !g.trim().is_empty() {
                    out.push((g.to_string(), Cell { line, col }));
                }
                col += width_of(g, Default::default());
            }
        }
    }
    out
}

/// A grapheme shown, and the offset it is from: `None` for an added one.
type Shown = (String, Option<usize>);

fn added(text: &str) -> impl Iterator<Item = Shown> + '_ {
    graphemes(text)
        .filter(|g| !g.trim().is_empty())
        .map(|g| (g.to_string(), None))
}

fn mapped(l: &Layout) -> Vec<Shown> {
    image_cells(l)
        .into_iter()
        .map(|(g, cell)| (g, l.map.to_source(cell)))
        .collect()
}

/// The laws of the map for `md`, whose images are to show `want`.
fn maps_as(md: &str, columns: usize, want: &[Shown]) -> Result<(), TestCaseError> {
    let l = lay_at(md, columns);
    prop_assert_eq!(mapped(&l), want, "{:?} at {}", md, columns);
    // Every cell of a wide grapheme is from the same place.
    for (g, cell) in image_cells(&l) {
        for past in 0..width_of(&g, Default::default()) {
            let at = Cell {
                col: cell.col + past,
                ..cell
            };
            prop_assert_eq!(l.map.to_source(at), l.map.to_source(cell));
        }
    }
    // The alt text's offsets lead to it.
    let cells: Vec<Cell> = image_cells(&l).into_iter().map(|(_, c)| c).collect();
    for (at, (_, offset)) in want.iter().enumerate() {
        if let Some(offset) = offset {
            prop_assert_eq!(l.map.to_cell(*offset), Some(cells[at]), "offset {}", offset);
        }
    }
    // No offset leads to what is added.
    let added: Vec<Cell> = cells
        .iter()
        .zip(want)
        .filter(|(_, (_, offset))| offset.is_none())
        .map(|(cell, _)| *cell)
        .collect();
    for offset in (0..=md.len()).filter(|&o| md.is_char_boundary(o)) {
        let cell = l.map.to_cell(offset);
        prop_assert!(cell.is_some(), "offset {} of {:?}", offset, md);
        prop_assert!(
            !added.contains(&cell.unwrap()),
            "offset {} of {:?} at {} leads to an added cell {:?}",
            offset,
            md,
            columns,
            cell
        );
    }
    // The lines are in the order of the source.
    let starts: Vec<usize> = l
        .lines
        .iter()
        .map(|line| line.source.start.offset)
        .collect();
    prop_assert!(starts.is_sorted(), "{:?} at {}: {:?}", md, columns, starts);
    Ok(())
}

#[test]
fn the_cells_of_an_image_in_a_sentence() {
    let md = "x ![ab](i.png) y";
    let l = lay_at(md, 80);
    let got: Vec<Option<usize>> = (0..16)
        .map(|col| l.map.to_source(Cell { line: 0, col }))
        .collect();
    let mut want = vec![Some(0), Some(1)];
    want.extend([None; 8]);
    want.extend([Some(4), Some(5), None, Some(14), Some(15), None]);
    assert_eq!(got, want);
}

#[test]
fn the_offsets_of_the_markup_lead_to_what_follows_it() {
    let md = "x ![ab](i.png) y";
    let l = lay_at(md, 80);
    let cell = |offset| l.map.to_cell(offset).unwrap().col;
    // `![`, then the two letters.
    assert_eq!([cell(2), cell(3), cell(4), cell(5)], [10, 10, 10, 11]);
    // `](i.png)`, then the blank after the image.
    for offset in 6..=14 {
        assert_eq!(cell(offset), 13, "offset {offset}");
    }
}

#[test]
fn an_empty_alt_text_has_no_source() {
    let md = "x ![](i.png) y";
    let l = lay_at(md, 80);
    let got: Vec<Option<usize>> = (2..9)
        .map(|col| l.map.to_source(Cell { line: 0, col }))
        .collect();
    assert_eq!(got, [None; 7]);
    // Its offsets lead to what follows.
    for offset in 2..=12 {
        assert_eq!(l.map.to_cell(offset), Some(Cell { line: 0, col: 9 }));
    }
}

#[test]
fn an_empty_alt_text_alone_is_a_line_without_source() {
    let l = lay_at("![](i.png)", 80);
    assert_eq!(common::texts(&l), ["[image]"]);
    for col in 0..=7 {
        assert_eq!(l.map.to_source(Cell { line: 0, col }), None);
    }
}

#[test]
fn every_cell_of_an_image_has_its_link_also_the_added_ones() {
    for md in ["![a b](i.png)", "![](i.png)", "x\n\n![a](i.png)"] {
        for columns in [1, 4, 80] {
            let l = lay_at(md, columns);
            for run in l.lines.iter().flat_map(|line| &line.runs) {
                assert_eq!(
                    run.link.is_some(),
                    run.class == "image",
                    "{md:?} at {columns}: {run:?}"
                );
            }
            assert!(!image_cells(&l).is_empty(), "{md:?}");
        }
    }
}

/// A part of an alt text: as written, and the graphemes shown with where in
/// what is written each is from.
type Part = (&'static str, &'static [(&'static str, usize)]);

const PARTS: &[Part] = &[
    ("a", &[("a", 0)]),
    ("bc", &[("b", 0), ("c", 1)]),
    ("日本", &[("日", 0), ("本", 3)]),
    ("*d*", &[("d", 1)]),
    ("**e**", &[("e", 2)]),
    ("`f g`", &[("f", 1), ("g", 3)]),
    ("&copy;", &[("©", 0)]),
    ("\\*", &[("*", 1)]),
    ("e\u{301}", &[("e\u{301}", 0)]),
];

#[derive(Debug, Clone)]
struct Image {
    alt: Vec<usize>,
    linked: bool,
}

/// Where the images of a document stand.
const CONTEXTS: &[(&str, &str)] = &[
    ("", ""),
    ("# ", ""),
    ("- ", ""),
    ("1. ", ""),
    ("> ", ""),
    ("| h |\n|---|\n| ", " |"),
    ("x[^n]\n\n[^n]: ", ""),
];

fn images() -> impl Strategy<Value = Vec<Image>> {
    let image = (prop::collection::vec(0..PARTS.len(), 0..4), any::<bool>())
        .prop_map(|(alt, linked)| Image { alt, linked });
    prop::collection::vec(image, 1..4)
}

/// The document of `images` in `context`, between words, and what they are to
/// show.
fn written(context: (&str, &str), images: &[Image]) -> (String, Vec<Shown>) {
    let mut md = format!("{}w", context.0);
    let mut want = Vec::new();
    for image in images {
        md.push(' ');
        if image.linked {
            md.push('[');
        }
        md.push_str("![");
        let empty = image.alt.is_empty();
        want.extend(added(if empty { "[image" } else { "[image:" }));
        for (i, &part) in image.alt.iter().enumerate() {
            if i > 0 {
                md.push(' ');
            }
            let (source, shown) = PARTS[part];
            let at = md.len();
            want.extend(shown.iter().map(|&(g, o)| (g.to_string(), Some(at + o))));
            md.push_str(source);
        }
        want.extend(added("]"));
        md.push_str("](i.png)");
        if image.linked {
            md.push_str("](u.md)");
        }
        md.push_str(" w");
    }
    md.push_str(context.1);
    (md, want)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_map_of_documents_with_images(
        context in 0..CONTEXTS.len(),
        images in images(),
        columns in prop_oneof![1usize..24, Just(80)],
    ) {
        let (md, want) = written(CONTEXTS[context], &images);
        maps_as(&md, columns, &want)?;
    }
}
