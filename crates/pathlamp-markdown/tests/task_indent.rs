//! What is in a task is read with the indent of the task's own marker and not
//! with that of the first item of its list (markdown 6,
//! task-has-its-own-indent): its formulas and its code are those that the item
//! has without the box.

#[path = "common/formulas.rs"]
mod formulas;

use std::ops::Range;

use formulas::{doc, found};
use pathlamp_model::{Block, BlockKind, Span, SpanKind};
use proptest::prelude::*;

/// Where a box is in the texts below.
const BOX: &str = "@@@";

/// Text as long as a box.
const NO_BOX: &str = "bbb";

fn bytes(source: pathlamp_text::Range) -> Range<usize> {
    source.start.offset..source.end.offset
}

/// Each formula and each piece of code of `md`: what it is, its bytes, and the
/// bytes and the text of its leaves.
type Read = Vec<(String, Range<usize>, Vec<(Range<usize>, String)>)>;

/// Those of `md`, and how many tasks it has.
fn read(md: &str) -> (Read, usize) {
    fn leaves(spans: &[Span]) -> Vec<(Range<usize>, String)> {
        let leaves = spans.iter();
        leaves
            .map(|leaf| (bytes(leaf.source), leaf.text.clone()))
            .collect()
    }
    fn in_spans(spans: &[Span], out: &mut Read) {
        for span in spans {
            match span.kind {
                SpanKind::Math => {
                    let what = format!("a formula: {:?}", span.tex);
                    out.push((what, bytes(span.source), leaves(&span.children)));
                }
                SpanKind::Code => out.push((span.text.clone(), bytes(span.source), Vec::new())),
                _ => in_spans(&span.children, out),
            }
        }
    }
    fn in_blocks(blocks: &[Block], out: &mut (Read, usize)) {
        for block in blocks {
            match &block.kind {
                BlockKind::Math { .. } | BlockKind::Code { .. } => {
                    let what = format!("{:?}", block.kind);
                    out.0
                        .push((what, bytes(block.source), leaves(&block.spans)));
                }
                BlockKind::Item { task: Some(_) } => out.1 += 1,
                _ => {}
            }
            in_spans(&block.spans, &mut out.0);
            for cell in block.rows.iter().flatten() {
                in_spans(cell, &mut out.0);
            }
            in_blocks(&block.children, out);
        }
    }
    let mut out = (Vec::new(), 0);
    let doc = doc(md);
    in_blocks(&doc.blocks, &mut out);
    out
}

/// Checks that `text` has the same formulas and code with its boxes as without,
/// and some.
#[track_caller]
fn assert_same(text: &str) {
    for text in [text.to_owned(), text.replace('\n', "\r\n")] {
        let (without, none) = read(&text.replace(BOX, NO_BOX));
        assert!(!without.is_empty() && none == 0, "the premise: {text:?}");
        for shown in ["[ ]", "[x]"] {
            let md = text.replace(BOX, shown);
            let (with, tasks) = read(&md);
            assert_eq!(tasks, text.matches(BOX).count(), "the premise: {md:?}");
            assert_eq!(with, without, "{md:?}");
        }
    }
}

/// Checks the formula of `md`, its only one: its source, its TeX, and its leaves,
/// each the first such text after the one before.
#[track_caller]
fn assert_formula(md: &str, source: &str, tex: &str, leaves: &[&str]) {
    let d = doc(md);
    let [formula] = &found(&d.blocks)[..] else {
        panic!("one formula in {md:?}");
    };
    let start = md.find(source).expect("the test's formula");
    assert_eq!(bytes(formula.source), start..start + source.len(), "{md:?}");
    assert_eq!(formula.tex, tex, "{md:?}");
    let mut at = start;
    let expected = leaves.iter().map(|leaf| {
        let from = at + md[at..].find(leaf).expect("the test's leaf");
        at = from + leaf.len();
        (from..at, &md[from..at])
    });
    let expected: Vec<_> = expected.collect();
    let written = formula.leaves.iter();
    let written = written.map(|leaf| (bytes(leaf.source), &md[bytes(leaf.source)]));
    assert_eq!(written.collect::<Vec<_>>(), expected, "{md:?}");
}

/// Every kind of code and formula, in a quote, in others, and in none.
const BODIES: [&str; 18] = [
    "> $$\n> x\n> $$",
    "> c\n> $$\n> x\n> $$",
    "> ```math\n> x\n> ```",
    "> c $x\n> +y$ d `e\n> f`",
    "> > ~~~math\n> > x\n> >   y\n> > ~~~",
    "> [!NOTE]\n> c $x\n> +y$",
    "> c $x\n> +y$\n> ===",
    "> ```math\n> x\n>",
    "> ```sh\n> x\n>   $y$\n> ```",
    ">     x\n>       $y$",
    "> | a | $b$ |\n> |---|---|\n> | $`c`$ | `d` |",
    "```math\nx\n  y\n```",
    "$$\nx\n  y\n$$",
    "```sh\nx\n  $y$\n```",
    "    x\n      $y$",
    "- c\n\n  ```math\n  x\n    y\n  ```",
    "- > c\n  > $$\n  > x\n  > $$",
    // A task in the task.
    "- c\n- @@@ d\n\n  > $$\n  > x\n  > $$",
];

/// A marker, as it is before the text of its item.
#[derive(Debug, Clone)]
struct Marker {
    text: String,
    /// The columns of it, and so of the indent of the item's lines.
    columns: usize,
}

fn marker(text: &str) -> Marker {
    let columns = text.chars().fold(0, |column, c| match c {
        '\t' => column + 4 - column % 4,
        _ => column + 1,
    });
    Marker {
        text: text.to_owned(),
        columns,
    }
}

/// `lines` with `indent` columns before each, of tabs as far as they go if
/// `tabs`.
fn indented(lines: &str, indent: usize, tabs: bool) -> String {
    let indent = if tabs {
        "\t".repeat(indent / 4) + &" ".repeat(indent % 4)
    } else {
        " ".repeat(indent)
    };
    let lines = lines.lines();
    lines.map(|line| format!("{indent}{line}\n")).collect()
}

/// A list: the text of each item, which has `body` under it if it is the last.
fn list(items: &[(Marker, &str)], body: &str, tabs: bool) -> String {
    let (last, text) = items.last().expect("an item");
    let before = &items[..items.len() - 1];
    let lines = before
        .iter()
        .map(|(marker, text)| format!("{}{text}\n", marker.text));
    let lines: String = lines.collect();
    let body = indented(body, last.columns, tabs);
    format!("{lines}{}{text}\n{body}", last.text)
}

/// `md` in a container, whose marks are `first` and then `others`.
fn inside(md: &str, (first, others): (&str, &str)) -> String {
    let lines = md.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}

const AROUND: [(&str, &str); 5] = [
    ("", ""),
    ("> ", "> "),
    ("- ", "  "),
    // Under a line of its own, so that a tab goes as far on each line.
    ("[^n]: z\n\n    ", "    "),
    ("> 1. ", ">    "),
];

/// Every body in a task after an item with another marker, `before`.
#[track_caller]
fn assert_after(before: &str, own: &str) {
    for body in BODIES {
        for around in AROUND {
            for text in ["@@@ b", "@@@"] {
                let items = [(marker(before), "a"), (marker(own), text)];
                let body = format!("\n{body}");
                assert_same(&inside(&list(&items, &body, false), around));
            }
        }
    }
}

#[test]
fn a_task_with_the_marker_of_the_first_item_has_what_it_has_without_its_box() {
    for own in ["- ", "-   ", "-\t", "1. ", "10. ", "  - "] {
        assert_after(own, own);
    }
}

/// Another bullet or another mark after the number begins a list.
#[test]
fn a_task_that_begins_a_list_has_what_it_has_without_its_box() {
    for (before, own) in [
        ("-   ", "* "),
        ("10. ", "1) "),
        ("1. ", "- "),
        ("- ", "10. "),
    ] {
        assert_after(before, own);
    }
}

/// The first item has a wider marker, by its number or by the blanks after it.
#[test]
fn a_formula_and_a_fence_in_a_quote_are_read_with_the_indent_of_their_own_task() {
    for before in ["10. a", "1.  a", "1. a\n10. a\n1. a", "1.   [x] a"] {
        let task = format!("{before}\n1. [ ] b\n\n");
        assert_formula(
            &format!("{task}   > $$\n   > x\n   > $$\n"),
            "$$\n   > x\n   > $$",
            "\nx\n",
            &["$$", "\n", "x", "\n", "$$"],
        );
        assert_formula(
            &format!("{task}   > c\n   > $$\n   > x\n   > $$\n"),
            "$$\n   > x\n   > $$",
            "\nx\n",
            &["$$", "\n", "x", "\n", "$$"],
        );
        assert_formula(
            &format!("{task}   > ```math\n   > x\n   > ```\n"),
            "```math\n   > x\n   > ```",
            "x",
            &["```math", "\n", "x", "\n", "```"],
        );
    }
}

/// With no quote, and the tenth item as numbers go on: a line of a fence keeps
/// what it is indented further.
#[test]
fn a_fence_in_a_task_with_a_wider_marker_than_the_first_has_no_indent_in_its_text() {
    for (task, indent) in [
        ("9. [ ] a\n10. [ ] b", "    "),
        ("99. a\n100. [x] b", "     "),
        ("- a\n-   [ ] b", "    "),
        ("- a\n-\t[ ] b", "\t"),
    ] {
        assert_formula(
            &format!("{task}\n\n{indent}```math\n{indent}x\n{indent}  y\n{indent}```\n"),
            &format!("```math\n{indent}x\n{indent}  y\n{indent}```"),
            "x\n  y",
            &["```math", "\n", "x", "\n", "  y", "\n", "```"],
        );
    }
}

#[test]
fn a_task_has_what_it_has_without_its_box_after_an_item_with_a_wider_marker() {
    for (before, own) in [
        ("10. ", "1. "),
        ("1000000. ", "1. "),
        ("-   ", "- "),
        ("-\t", "- "),
        ("  - ", "- "),
        ("1.    ", "10. "),
    ] {
        assert_after(before, own);
    }
}

#[test]
fn a_task_has_what_it_has_without_its_box_after_an_item_with_a_narrower_marker() {
    for (before, own) in [
        ("9. ", "10. "),
        ("99. ", "100. "),
        ("1. ", "1000000. "),
        ("- ", "-    "),
        ("- ", "-\t"),
        ("- ", " - "),
        ("1. ", "1.   "),
    ] {
        assert_after(before, own);
    }
}

/// The box on the line under the marker or a definition, lists in tasks, a tab
/// that is not as wide as that of the first item, and lines without the mark of
/// their quote.
#[test]
fn a_task_has_its_own_indent_wherever_its_box_and_its_list_are() {
    for text in [
        "10. a\n1.\n   @@@ b\n\n   > c $x\n   > +y$\n",
        "- a\n-\n  @@@ b\n\n  ```math\n  x\n  ```\n-   @@@ b\n\n    ```math\n    x\n    ```\n",
        "10. a\n1. [z]: /u\n   @@@ b\n\n   > ```math\n   > x\n   > ```\n",
        "9. a\n10. [z]: /u\n    @@@ b\n\n    ```math\n    x\n    ```\n",
        "- @@@ b\n\n  10. c\n  1. @@@ d\n\n     > c $x\n     > +y$\n",
        "-   a\n- @@@ b\n\n  1.  c\n  1. @@@ d\n\n     > c $x\n     > +y$\n",
        "-   a\n- 10. @@@ b\n  1. @@@ d\n\n     > c $x\n     > +y$\n",
        "-   a\n- 1. @@@ b\n\n     > c $x\n     > +y$\n",
        "> -   a\n> - > 9. @@@ b\n>   > 10. @@@ d\n>   >\n>   >     > c $x\n>   >     > +y$\n>   >\n>   >     ```math\n>   >     x\n>   >     ```\n",
        "[^n]: 0.\tb\n    0.\t@@@ b\n        > $$\n        > x\n        > $$\n",
        ">\t-\ta\n>\t- @@@ b\n>\n>\t  > c $x\n>\t  > +y$\n",
        "10. a\n1. @@@ b\n\n   > c $x\n+y$ $z\n   > +w$\n",
    ] {
        assert_same(text);
    }
}

/// What can be between a marker and a text, the tab last.
const BLANKS: [&str; 6] = [" ", " ", "  ", "   ", "    ", "\t"];

/// The markers of a list: numbers with a full stop after them, or hyphens, and
/// some of `blanks`.
fn markers(
    count: Range<usize>,
    blanks: &'static [&'static str],
) -> impl Strategy<Value = Vec<Marker>> {
    let numbers = &["0", "1", "9", "10", "99", "100", "1000000"][..];
    let marker = move |numbered: bool| {
        let number = prop::sample::select(numbers);
        let indent = prop::sample::select(&["", "", "", " ", "  ", "   "][..]);
        let blanks = prop::sample::select(blanks);
        (indent, number, blanks).prop_map(move |(indent, number, blanks)| {
            let mark = if numbered {
                format!("{number}.")
            } else {
                "-".to_owned()
            };
            marker(&format!("{indent}{mark}{blanks}"))
        })
    };
    let list = move |numbered| prop::collection::vec(marker(numbered), count.clone());
    prop_oneof![list(true), list(false)]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(1024))]

    /// Tasks and other items with one marker, however it is. With a tab in it the
    /// columns of it are others on another line.
    #[test]
    fn a_task_in_a_list_of_one_marker_has_what_it_has_without_its_box(
        markers in markers(1..2, &BLANKS[..5]),
        boxed in prop::collection::vec(any::<bool>(), 0..4),
        body in prop::sample::select(&BODIES[..]),
        blank in any::<bool>(),
        around in prop::sample::select(&AROUND[..]),
        crlf in any::<bool>(),
    ) {
        let item = |boxed: &bool| (markers[0].clone(), if *boxed { "@@@ b" } else { "b" });
        let mut items: Vec<_> = boxed.iter().map(item).collect();
        items.push(item(&true));
        let body = format!("{}{body}", if blank { "\n" } else { "" });
        let text = inside(&list(&items, &body, false), around);
        let text = if crlf { text.replace('\n', "\r\n") } else { text };
        let md = text.replace(BOX, "[ ]");
        let (with, tasks) = read(&md);
        prop_assert!(tasks > 0, "the premise: {:?}", md);
        prop_assert_eq!(with, read(&text.replace(BOX, NO_BOX)).0, "{:?}", md);
    }

    /// Whatever the markers before it are.
    #[test]
    fn a_task_has_the_formulas_and_code_that_it_has_without_its_box(
        markers in markers(2..5, &BLANKS),
        boxed in prop::collection::vec(any::<bool>(), 4),
        body in prop::sample::select(&BODIES[..]),
        blank in any::<bool>(),
        tabs in any::<bool>(),
        around in prop::sample::select(&AROUND[..]),
        crlf in any::<bool>(),
    ) {
        let last = markers.len() - 1;
        let items = markers.into_iter().zip(boxed).enumerate();
        let items: Vec<_> = items
            .map(|(n, (marker, boxed))| (marker, if boxed || n == last { "@@@ b" } else { "b" }))
            .collect();
        let body = format!("{}{body}", if blank { "\n" } else { "" });
        let text = inside(&list(&items, &body, tabs), around);
        let text = if crlf { text.replace('\n', "\r\n") } else { text };
        let md = text.replace(BOX, "[ ]");
        prop_assert_eq!(read(&md).0, read(&text.replace(BOX, NO_BOX)).0, "{:?}", md);
    }
}
