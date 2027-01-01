//! The sideways scroll where the rows change (release 5,
//! search-shows-a-far-hit): the two views of markdown, `view.wrap`, another
//! size, and data whose rows are indented past the screen.

mod far_hit_common;
mod mouse_common;
mod mouse_select_common;

use far_hit_common::*;
use pathlamp_tui::{Event, Size};
use proptest::prelude::*;
use serde_json::json;

fn doc(name: &'static str, text: String) -> Doc {
    Doc {
        name,
        text,
        wraps: None,
        frozen: 0,
    }
}

/// A paragraph, a table and a code block, all wider than the screen.
fn markdown() -> Doc {
    let row = |r: usize| (0..30).map(|c| format!("r{r}c{c:02} |")).collect();
    let rows: Vec<String> = (0..9).map(row).collect();
    let text = format!(
        "{}\n\n|{}\n|{}\n|{}\n\n```text\n{}\n```\n\nThe end.\n",
        "some words ".repeat(9),
        rows[0],
        "---|".repeat(30),
        rows[1..].join("\n|"),
        "abcdefghi ".repeat(20)
    );
    doc("wide.md", text)
}

fn resize(reader: &mut Reader, (width, height): (u16, u16)) {
    let event = Event::Resize(Size { width, height });
    reader.view.sender().send(event).unwrap();
    reader.view.turn().unwrap();
}

/// The switch to the other view and back is to the scroll that was left, also
/// when the lines, of which the rendered view has none, wrap or not since.
#[test]
fn the_switch_and_back_keeps_the_sideways_scroll() {
    let wrap = |enabled: bool| ("view.wrap", json!({ "enabled": enabled }));
    let scroll = |offset: usize| ("view.hscroll", json!({ "offset": offset }));
    let switch = || ("view.format", json!({}));
    let walks = [
        (vec![scroll(20), switch(), switch()], 20),
        (
            vec![wrap(false), scroll(60), switch(), wrap(true), switch()],
            60,
        ),
        (vec![scroll(1), switch(), wrap(false), switch()], 1),
    ];
    for (walk, sideways) in walks {
        let mut reader = markdown().open();
        for (method, params) in &walk {
            reader.ok(method, params.clone());
        }
        assert_eq!(reader.sideways(), sideways, "{walk:?}");
    }
}

/// What a letter goes from is where the prompt was opened; that is a place in
/// the other view once the view was switched, whose columns say nothing here.
#[test]
fn a_letter_typed_after_a_switch_does_not_take_the_scroll_of_the_other_view() {
    let mut text = markdown().text;
    text.push_str("\nQ1 and Q3.\n");
    for written in [false, true] {
        for column in [false, true] {
            for again in [false, true] {
                let mut reader = doc("wide.md", text.clone()).open();
                reader.ok("view.format", json!({ "enabled": !written }));
                reader.ok("view.column", json!({ "enabled": column }));
                reader.scroll_to(60);
                reader.type_in("/", "Q");
                reader.ok("view.format", json!({}));
                if again {
                    reader.key("esc");
                    reader.type_in("/", "Q");
                }
                reader.type_more("3");
                let what = format!("written {written}, column {column}, again {again}");
                assert_eq!(reader.sideways(), 0, "{what}");
                assert!(reader.column_of("Q3").is_some(), "{what}");
            }
        }
    }
}

/// Nor does Escape, from a search begun after the switch.
#[test]
fn escape_after_a_switch_does_not_go_to_the_scroll_of_the_other_view() {
    let [_, json, ..] = deep();
    for doc in [markdown(), json] {
        for column in [false, true] {
            let mut reader = doc.clone().open();
            reader.ok("view.format", json!({ "enabled": true }));
            reader.ok("view.column", json!({ "enabled": column }));
            reader.scroll_to(20);
            reader.type_in("/", "e");
            reader.ok("view.format", json!({}));
            reader.key("esc");
            assert_eq!(reader.sideways(), 0, "{}, column {column}", doc.name);
            let before = reader.shown();
            reader.type_in("/", "end");
            reader.key("esc");
            assert_eq!(reader.shown(), before, "{}, column {column}", doc.name);
        }
    }
}

/// Data nested so deep that a row begins past the right edge, and the same as
/// text.
fn deep() -> [Doc; 5] {
    let words = "the innermost text is long and ends with a ZEBRA end";
    let json = |depth: usize| {
        let open: String = (0..depth).map(|n| format!("{{\"k{n}\":[")).collect();
        format!("{open}\"{words}\"{}\n", "]}".repeat(depth))
    };
    let tags = |mark: &str, n: usize| format!("<{mark}t{n}>");
    let xml = |depth: usize| {
        let open: String = (0..depth).map(|n| tags("", n)).collect();
        let close: String = (0..depth).rev().map(|n| tags("/", n)).collect();
        format!("{open}{words}{close}\n")
    };
    [
        doc("deep.json", json(25)),
        doc("less.json", json(10)),
        doc("deep.jsonl", format!("{{\"a\":1}}\n{}", json(25))),
        doc("deep.xml", xml(40)),
        doc(
            "long.rs",
            format!("{}// {words}\n", "let a = 1; ".repeat(20)),
        ),
    ]
}

/// Whether `text` is on the screen, broken over rows when they wrap.
fn shows(reader: &mut Reader, text: &str) -> bool {
    let rows = reader.body();
    let broken: String = rows.iter().map(|row| row.trim()).collect();
    rows.iter().any(|row| row.contains(text)) || (reader.sideways() == 0 && broken.contains(text))
}

/// The hit is in other columns once its lines are chopped for the scroll.
#[test]
fn a_hit_past_the_indent_is_shown_once_the_lines_are_chopped() {
    for doc in deep() {
        for (width, column) in [30, 40, 52, 70, 101].into_iter().flat_map(both) {
            for from in [0, 7, 300] {
                let mut reader = doc.clone().open();
                resize(&mut reader, (width, 14));
                if doc.name != "long.rs" {
                    reader.ok("view.format", json!({ "enabled": true }));
                }
                reader.ok("view.column", json!({ "enabled": column }));
                reader.ok("view.hscroll", json!({ "offset": from }));
                let what = format!("{}, {width} wide, column {column}, from {from}", doc.name);
                let before = reader.shown();
                reader.type_in("/", "ZEB");
                reader.type_more("RA");
                assert!(
                    shows(&mut reader, "ZEBRA"),
                    "{what}, typed: {:#?}",
                    reader.body()
                );
                let typed = reader.sideways();
                reader.key("esc");
                assert_eq!(reader.shown(), before, "{what}, escaped");
                reader.search("ZEBRA");
                assert!(shows(&mut reader, "ZEBRA"), "{what}: {:#?}", reader.body());
                let found = reader.shown();
                assert_eq!(reader.sideways(), typed, "{what}");
                reader.ok("search.accept", json!({}));
                assert_eq!(reader.shown(), found, "{what}, accepted");
            }
        }
    }
}

fn both(width: u16) -> [(u16, bool); 2] {
    [(width, false), (width, true)]
}

/// The largest number there is means all the way to the right.
#[test]
fn no_scroll_goes_past_the_widest_line() {
    for doc in [csv("wide.csv", &cells()[..20]), chopped(&long_lines())] {
        let end = |offset: u64| {
            let mut reader = doc.clone().open();
            reader.ok("view.hscroll", json!({ "offset": offset }));
            reader.shown()
        };
        assert_eq!(end(u64::MAX), end(1_000_000), "{}", doc.name);
    }
}

/// What the view of a document was asked for.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Asked {
    written: bool,
    wrap: bool,
    size: (u16, u16),
}

impl Asked {
    /// What a view shows that is opened now, asked for this and then for
    /// `sideways`.
    fn afresh(self, doc: &Doc, sideways: usize) -> (serde_json::Value, Vec<String>) {
        let mut reader = doc.clone().open();
        resize(&mut reader, self.size);
        if doc.name.ends_with(".md") {
            reader.ok("view.format", json!({ "enabled": !self.written }));
        }
        reader.ok("view.wrap", json!({ "enabled": self.wrap }));
        reader.ok("view.hscroll", json!({ "offset": sideways }));
        reader.shown()
    }
}

/// How a view was left by the switch.
#[derive(Debug, Clone, Copy)]
struct Left {
    asked: Asked,
    sideways: usize,
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(60))]

    /// Without a move the view is what it is asked for, however it got there:
    /// the rows of a view opened now. The scroll of a view that is switched to
    /// is the one it was left with.
    #[test]
    fn a_walk_without_a_move_ends_as_a_view_opened_now(
        which in 0..3usize,
        steps in prop::collection::vec((0..7u8, 0..160usize), 1..12),
    ) {
        const SIZES: [(u16, u16); 3] = [(WIDTH, HEIGHT), (24, 9), (70, 16)];
        let docs = [markdown(), csv("wide.csv", &cells()[..20]), doc("long.txt", long_lines())];
        let doc = docs[which].clone();
        let two = doc.name.ends_with(".md");
        let mut asked = Asked { written: false, wrap: true, size: SIZES[0] };
        let mut left: [Option<Left>; 2] = [None; 2];
        // The scroll the view was switched to with, and whether its size is
        // the same since.
        let mut arrived = (0, true);
        // The scroll that the last step but a new size left: a window too
        // wide for it shows less of it, and a narrower one all of it again.
        let mut kept = 0;
        let mut reader = doc.clone().open();
        for (step, n) in &steps {
            let before = reader.sideways();
            let sideways = match step {
                0..=2 if two => {
                    left[usize::from(asked.written)] = Some(Left { asked, sideways: before });
                    reader.ok("view.format", json!({}));
                    asked.written = !asked.written;
                    let there = left[usize::from(asked.written)];
                    let (at, same) = std::mem::replace(&mut arrived, (reader.sideways(), true));
                    match there {
                        Some(left) if left.asked.size == asked.size && at == before => {
                            // Rendered, the rows are the same whether lines wrap.
                            let as_left = !asked.written || left.asked.wrap == asked.wrap;
                            if as_left && same { left.sideways } else { arrived.0 }
                        }
                        _ => 0,
                    }
                }
                3 => {
                    asked.wrap = n % 2 == 0;
                    reader.ok("view.wrap", json!({ "enabled": asked.wrap }));
                    0
                }
                4 => {
                    asked.size = SIZES[n % 3];
                    resize(&mut reader, asked.size);
                    arrived.1 = false;
                    kept
                }
                _ => {
                    reader.ok("view.hscroll", json!({ "offset": n }));
                    *n
                }
            };
            if *step != 4 {
                kept = reader.sideways();
            }
            prop_assert_eq!(
                reader.shown(), asked.afresh(&doc, sideways),
                "{} {:?}, {:?}, scrolled to {}", doc.name, &steps, asked, sideways
            );
        }
    }
}
