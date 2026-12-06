//! A wrapped directory document (tui 12, dir-wrap-depth): each entry's
//! name wraps at the room its own row has, the width less the columns
//! the client draws before an entry's indent
//! ([`LayoutOptions::entry_lead`], the pane's marker and fold glyph)
//! and less the entry's own indent, two columns a level. A deep entry
//! no longer makes a shallow name wrap early, and every row of an entry
//! maps to that entry's source line only.

use codeless_layout::{Cell, Glyphs, Layout, LayoutOptions, Line, layout};
use codeless_model::{
    Block, DirEntry, Document, DocumentKind, EntryRole, INITIAL_REVISION, Link, LinkKind, Span,
    SpanKind,
};
use codeless_text::{Range, TextStore, WidthOptions, width_of};

/// The pane's listing in the screen tests: 31 columns.
const WIDTH: usize = 31;

/// The marker column and the two of the fold glyph.
const LEAD: usize = 3;

/// An entry of the fixture: its depth, its name as listed (a folder's
/// with its `/`) and whether it is a folder.
type Entry = (usize, &'static str, bool);

/// A name of `width` columns with no break opportunity in it, so that
/// the only place to wrap it is where the room ends.
fn name(width: usize, letter: char) -> &'static str {
    let mut out = String::new();
    for i in 0..width {
        out.push(if i % 5 == 4 {
            char::from(b'0' + u8::try_from(i % 10).unwrap())
        } else {
            letter
        });
    }
    Box::leak(out.into_boxed_str())
}

/// The directory document of `entries` in line order, built as
/// `codeless-nav`'s `tree_document` builds one: a line per entry, two
/// spaces of indent a level, a `line` block per entry with an indent
/// span (plain) and a `link` span over the name, an expanded folder's
/// children nested in its block. Each entry's byte range in the text.
fn directory(entries: &[Entry]) -> (Document, Vec<std::ops::Range<usize>>) {
    let lines: Vec<String> = entries
        .iter()
        .map(|(depth, name, _)| format!("{}{name}", "  ".repeat(*depth)))
        .collect();
    let text = TextStore::from_bytes(lines.join("\n").as_bytes());
    let mut flat = Document::from_text("/root", text.clone()).blocks;
    flat.truncate(entries.len());
    let mut ranges = Vec::new();
    let mut with_depth = Vec::new();
    for (&(depth, name, folder), mut block) in entries.iter().zip(flat) {
        let start = block.source.start.offset;
        let indent = 2 * depth;
        let range = |from: usize, to: usize| Range {
            start: text.offset_to_pos(from).unwrap(),
            end: text.offset_to_pos(to).unwrap(),
        };
        if indent > 0 {
            block.spans.push(Span::new(
                SpanKind::Text,
                range(start, start + indent),
                "  ".repeat(depth),
            ));
        }
        let end = start + indent + name.len();
        block.spans.push(
            Span::new(SpanKind::Link, range(start + indent, end), name)
                .with_link(Link::new(format!("/root/{name}"), LinkKind::Explicit)),
        );
        block.entry = Some(DirEntry {
            role: if folder {
                EntryRole::Directory
            } else {
                EntryRole::File
            },
            depth,
            expanded: folder,
            hidden: false,
            error: None,
        });
        ranges.push(start..end);
        with_depth.push((depth, block));
    }
    let blocks = nest(&mut with_depth.into_iter().peekable(), 0);
    let document = Document::new(
        "/root",
        DocumentKind::Directory,
        "/root",
        INITIAL_REVISION,
        text,
        blocks,
    );
    (document, ranges)
}

fn nest(
    rest: &mut std::iter::Peekable<std::vec::IntoIter<(usize, Block)>>,
    depth: usize,
) -> Vec<Block> {
    let mut out = Vec::new();
    while rest.peek().is_some_and(|(d, _)| *d >= depth) {
        let (_, mut block) = rest.next().expect("peeked");
        block.children = nest(rest, depth + 1);
        out.push(block);
    }
    out
}

/// The blocks of `document` in line order, depth first.
fn blocks(document: &Document) -> Vec<&Block> {
    fn walk<'a>(blocks: &'a [Block], out: &mut Vec<&'a Block>) {
        for block in blocks {
            out.push(block);
            walk(&block.children, out);
        }
    }
    let mut out = Vec::new();
    walk(&document.blocks, &mut out);
    out
}

fn wrapped(lead: usize) -> LayoutOptions {
    LayoutOptions {
        entry_lead: lead,
        ..LayoutOptions::default()
    }
}

/// The name's text on `line`: its link runs.
fn named(line: &Line) -> String {
    line.runs
        .iter()
        .filter(|run| run.link.is_some())
        .map(|run| run.text.as_str())
        .collect()
}

fn width(text: &str) -> usize {
    width_of(text, WidthOptions::default())
}

/// The indexes of the layout lines of the `index`th entry.
fn rows_of(laid: &Layout, document: &Document, index: usize) -> Vec<usize> {
    let id = &blocks(document)[index].id;
    laid.lines
        .iter()
        .enumerate()
        .filter(|(_, line)| &line.block == id)
        .map(|(at, _)| at)
        .collect()
}

/// The pieces of the `index`th entry's name, one to a row.
fn pieces(laid: &Layout, document: &Document, index: usize) -> Vec<String> {
    rows_of(laid, document, index)
        .into_iter()
        .map(|at| named(&laid.lines[at]))
        .collect()
}

/// A folder four levels deep, open: `one/two/three/` and in it `deep`,
/// with `top` at the top level and `mid` a level down.
fn fixture(top: &'static str, mid: &'static str, deep: &'static str) -> Vec<Entry> {
    vec![
        (0, "one/", true),
        (1, "two/", true),
        (2, "three/", true),
        (3, deep, false),
        (1, mid, false),
        (0, top, false),
    ]
}

const TOP: usize = 5;
const MID: usize = 4;
const DEEP: usize = 3;

// ----- AC1: each name wraps at the room of its own row

#[test]
fn a_top_level_name_that_fits_its_row_is_one_row_beside_a_deep_entry() {
    let top = name(WIDTH - LEAD, 't');
    let mid = name(WIDTH - LEAD - 2, 'm');
    let (document, _) = directory(&fixture(top, mid, name(40, 'd')));

    let laid = layout(&document, WIDTH, &wrapped(LEAD), Glyphs::Unicode);

    assert_eq!(pieces(&laid, &document, TOP), [top], "{:#?}", laid.lines);
    assert_eq!(pieces(&laid, &document, MID), [mid], "{:#?}", laid.lines);
}

#[test]
fn a_top_level_name_one_column_too_wide_for_its_row_wraps() {
    let top = name(WIDTH - LEAD + 1, 't');
    let (document, _) = directory(&fixture(top, "m", "d"));

    let laid = layout(&document, WIDTH, &wrapped(LEAD), Glyphs::Unicode);

    let shown = pieces(&laid, &document, TOP);
    assert!(shown.len() >= 2, "{shown:?}");
    assert!(
        shown.iter().all(|piece| width(piece) <= WIDTH - LEAD),
        "{shown:?}"
    );
    assert_eq!(shown.concat(), top);
}

#[test]
fn a_deep_name_wraps_at_the_width_less_the_lead_and_its_indent() {
    let deep = name(40, 'd');
    let (document, _) = directory(&fixture("t", "m", deep));
    let room = WIDTH - LEAD - 2 * 3;

    let laid = layout(&document, WIDTH, &wrapped(LEAD), Glyphs::Unicode);

    let shown = pieces(&laid, &document, DEEP);
    assert_eq!(
        shown.iter().map(|piece| width(piece)).collect::<Vec<_>>(),
        [room, 40 - room],
        "each row but the last full, none wider than the room: {shown:?}"
    );
    assert_eq!(shown.concat(), deep, "nothing clipped");
}

#[test]
fn a_deep_name_as_wide_as_its_room_is_one_row() {
    let deep = name(WIDTH - LEAD - 2 * 3, 'd');
    let (document, _) = directory(&fixture("t", "m", deep));

    let laid = layout(&document, WIDTH, &wrapped(LEAD), Glyphs::Unicode);

    assert_eq!(pieces(&laid, &document, DEEP), [deep]);
}

#[test]
fn with_no_lead_a_name_wraps_at_the_width_less_its_indent() {
    let deep = name(40, 'd');
    let mid = name(WIDTH - 2, 'm');
    let (document, _) = directory(&fixture("t", mid, deep));

    let laid = layout(&document, WIDTH, &wrapped(0), Glyphs::Unicode);

    let shown = pieces(&laid, &document, DEEP);
    assert_eq!(
        shown.iter().map(|piece| width(piece)).collect::<Vec<_>>(),
        [WIDTH - 6, 40 - (WIDTH - 6)],
        "{shown:?}"
    );
    assert_eq!(pieces(&laid, &document, MID), [mid]);
}

#[test]
fn every_row_of_a_wrapped_entry_maps_to_its_own_source_line_only() {
    let top = name(WIDTH, 't');
    let mid = name(WIDTH, 'm');
    let deep = name(60, 'd');
    let entries = fixture(top, mid, deep);
    let (document, ranges) = directory(&entries);

    let laid = layout(&document, WIDTH, &wrapped(LEAD), Glyphs::Unicode);

    for (index, range) in ranges.iter().enumerate() {
        let rows = rows_of(&laid, &document, index);
        assert!(!rows.is_empty(), "entry {index} has rows");
        let mut mapped = 0;
        for at in rows {
            let line = &laid.lines[at];
            let row = width(
                &line
                    .runs
                    .iter()
                    .map(|run| run.text.as_str())
                    .collect::<String>(),
            );
            for col in 0..row {
                if let Some(offset) = laid.map.to_source(Cell { line: at, col }) {
                    assert!(
                        range.start - 2 * entries[index].0 <= offset && offset <= range.end,
                        "row {at} col {col} of entry {index} maps to {offset}, \
                         outside its line {range:?}"
                    );
                    mapped += 1;
                }
            }
        }
        assert!(
            mapped >= entries[index].1.len(),
            "every cell of entry {index}'s name maps to its source ({mapped} mapped)"
        );
        for offset in range.clone() {
            let cell = laid.map.to_cell(offset).expect("a name's byte has a cell");
            assert_eq!(
                laid.lines[cell.line].block,
                blocks(&document)[index].id,
                "byte {offset} of entry {index} is on a row of its own entry"
            );
        }
    }
}
