//! With ambiguous characters drawn two cells wide the bullet `•` is two
//! cells, and a list item's rows hang by the cells of its marker: they
//! start at one column, also those of the code, quotes, tables, alerts
//! and lists inside it.

mod common;

use common::{doc, texts};
use pathlamp_layout::{Glyphs, Layout, LayoutOptions, Line, layout, line_width};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::{AmbiguousWidth, width_of};
use proptest::prelude::*;
use std::collections::HashMap;

fn options(wide: bool) -> LayoutOptions {
    let mut o = LayoutOptions::default();
    if wide {
        o.width.ambiguous = AmbiguousWidth::Wide;
    }
    o
}

fn shown(l: &Layout, o: &LayoutOptions) -> Vec<(usize, String)> {
    let widths = l.lines.iter().map(|x| line_width(x, o));
    widths.zip(texts(l)).collect()
}

/// Whether a run of `class` is in front of a line's content: a marker, an
/// indent, a checkbox or a bar.
fn leads(class: &str) -> bool {
    matches!(class, "list.marker" | "prefix" | "quote.bar")
        || class.starts_with("list.task.")
        || (class.starts_with("alert.") && !class.ends_with(".title"))
}

fn lead_runs(line: &Line) -> usize {
    line.runs.iter().take_while(|r| leads(&r.class)).count()
}

/// The column the line's content starts at; `None` for a line of nothing
/// but its lead (a blank line).
fn start(line: &Line, o: &LayoutOptions) -> Option<usize> {
    let n = lead_runs(line);
    (n < line.runs.len()).then(|| {
        line.runs
            .iter()
            .take(n)
            .map(|r| width_of(&r.text, o.width))
            .sum()
    })
}

/// Each block's containers, outermost first: the list items, quotes and
/// alerts it is in (each put a run in front of its lines), with the
/// item's id, or none for a quote or an alert.
fn containers(blocks: &[Block], outer: &[Option<String>], out: &mut Chains) {
    for block in blocks {
        let mut inner = outer.to_vec();
        match block.kind {
            BlockKind::Item { .. } => inner.push(Some(block.id.clone())),
            BlockKind::Quote | BlockKind::Alert { .. } => inner.push(None),
            _ => {}
        }
        containers(&block.children, &inner, out);
        out.insert(block.id.clone(), inner);
    }
}

type Chains = HashMap<String, Vec<Option<String>>>;

/// The rows of one block start at one column; every line of an item,
/// its first aside, is indented by the cells of its marker, if all of the
/// containers are drawn (`all`); and the lines of a code block are equally wide.
fn hangs(md: &str, l: &Layout, o: &LayoutOptions, all: bool) -> Result<(), TestCaseError> {
    let d = doc(md);
    let mut chains = Chains::new();
    containers(&d.blocks, &[], &mut chains);
    let mut starts: HashMap<&str, usize> = HashMap::new();
    let mut frames: HashMap<&str, usize> = HashMap::new();
    let mut markers: HashMap<String, usize> = HashMap::new();
    for line in &l.lines {
        let lead = lead_runs(line);
        let chain = &chains[&line.block];
        for (run, item) in line.runs.iter().take(lead).zip(chain) {
            let Some(item) = item.as_ref().filter(|_| all) else {
                continue;
            };
            let cells = width_of(&run.text, o.width);
            if run.class == "list.marker" {
                markers.insert(item.clone(), cells);
            } else {
                prop_assert_eq!(
                    Some(&cells),
                    markers.get(item),
                    "the indent {:?} of {:?} in {:?}",
                    run.text,
                    item,
                    shown(l, o)
                );
            }
        }
        if let Some(at) = start(line, o) {
            let first = *starts.entry(&line.block).or_insert(at);
            prop_assert_eq!(at, first, "block {} in {:?}", line.block, shown(l, o));
        }
        if line.runs.iter().any(|r| r.class == "code.frame") {
            let width = line_width(line, o);
            let first = *frames.entry(&line.block).or_insert(width);
            prop_assert_eq!(width, first, "frame {} in {:?}", line.block, shown(l, o));
        }
    }
    Ok(())
}

fn check(md: &str, w: usize, wide: bool, glyphs: Glyphs, all: bool) -> Result<(), TestCaseError> {
    let o = options(wide);
    let l = layout(&doc(md), w, &o, glyphs);
    hangs(md, &l, &o, all)
}

fn assert_hangs(md: &str, w: usize) {
    check(md, w, true, Glyphs::Unicode, true).unwrap_or_else(|e| panic!("{e}"));
}

#[derive(Debug, Clone, Copy)]
enum Marker {
    Bullet,
    Number(u64),
    Task(bool),
    NumberedTask(u64),
}

impl Marker {
    /// The marker as written, and the columns the item's other lines are
    /// indented by in the source.
    fn source(self) -> (String, usize) {
        match self {
            Marker::Bullet => ("- ".to_string(), 2),
            Marker::Number(n) => (format!("{n}. "), format!("{n}. ").len()),
            Marker::Task(done) => (format!("- [{}] ", if done { "x" } else { " " }), 2),
            Marker::NumberedTask(n) => (format!("{n}. [ ] "), format!("{n}. ").len()),
        }
    }

    fn is_task(self) -> bool {
        matches!(self, Marker::Task(_) | Marker::NumberedTask(_))
    }
}

fn marker() -> impl Strategy<Value = Marker> {
    let number = prop::sample::select(&[1u64, 9, 99][..]);
    prop_oneof![
        Just(Marker::Bullet),
        number.clone().prop_map(Marker::Number),
        any::<bool>().prop_map(Marker::Task),
        number.prop_map(Marker::NumberedTask),
    ]
}

fn words() -> impl Strategy<Value = String> {
    let word =
        prop::sample::select(&["a", "bb", "text", "±°", "界面", "longerword", "e\u{301}"][..]);
    prop::collection::vec(word, 1..8).prop_map(|w| w.join(" "))
}

/// A block of an item that is not a list.
fn leaf() -> impl Strategy<Value = String> {
    prop_oneof![
        words(),
        words().prop_map(|w| format!("```\n{w}\n```")),
        words().prop_map(|w| format!("```rust\n{w}\n\n{w}\n```")),
        words().prop_map(|w| format!("> {w}")),
        words().prop_map(|w| format!("| {w} | b |\n|---|---|\n| c | {w} |")),
        words().prop_map(|w| format!("> [!NOTE]\n> {w}")),
    ]
}

/// An item: its marker and its blocks as source. A task item starts with
/// a paragraph; another may start with any block.
fn item_of(body: BoxedStrategy<String>) -> impl Strategy<Value = String> {
    (
        marker(),
        words(),
        prop::collection::vec(body, 0..3),
        any::<bool>(),
    )
        .prop_map(|(marker, first, mut blocks, paragraph_first)| {
            if marker.is_task() || paragraph_first || blocks.is_empty() {
                blocks.insert(0, first);
            }
            let (marker, indent) = marker.source();
            let text = blocks.join("\n\n");
            let mut out = String::new();
            for (i, line) in text.lines().enumerate() {
                match i {
                    0 => out.push_str(&marker),
                    _ => {
                        out.push('\n');
                        out.push_str(&" ".repeat(indent));
                    }
                }
                out.push_str(line);
            }
            out
        })
}

/// A list of one or two items, its items holding lists two levels deep.
fn list() -> impl Strategy<Value = String> {
    let items = |body: BoxedStrategy<String>| {
        prop::collection::vec(item_of(body), 1..3)
            .prop_map(|i| i.join("\n"))
            .boxed()
    };
    let deeper = |inner: BoxedStrategy<String>| prop_oneof![3 => leaf(), 1 => inner].boxed();
    let flat = items(leaf().boxed());
    let middle = items(deeper(flat));
    items(deeper(middle))
}

/// The width from which all the containers of [`list`] are drawn: in a
/// narrower window the outermost are left out, so that the text has room.
const ALL_DRAWN: usize = 44;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn the_rows_of_a_list_item_start_at_one_column(
        md in list(),
        w in 8usize..=60,
        wide in any::<bool>(),
        g in prop_oneof![
            Just(Glyphs::Unicode),
            Just(Glyphs::Basic),
            Just(Glyphs::Ascii)
        ],
    ) {
        check(&md, w, wide, g, w >= ALL_DRAWN)?;
    }
}

#[test]
fn a_wrapped_bullet_item_hangs_under_its_text() {
    assert_hangs("- text text text", 8);
}

#[test]
fn a_code_frame_in_a_bullet_item_is_square() {
    assert_hangs("- ```\n  code\n  ```", 14);
}

#[test]
fn a_wrapped_task_item_hangs_under_its_text_and_its_blocks_under_the_marker() {
    assert_hangs("- [ ] aaa bbb ccc\n\n  para two here", 12);
}

#[test]
fn a_nested_bullet_list_hangs_under_each_marker() {
    assert_hangs("- outer words here\n  - - aaa bbb ccc ddd", 14);
}

#[test]
fn a_quote_a_table_and_an_alert_in_a_bullet_item_start_at_its_column() {
    assert_hangs(
        "- a\n\n  > quoted words here\n\n  | b | c |\n  |---|---|\n  | d | e |\n\n  > [!TIP]\n  > some words",
        30,
    );
}
