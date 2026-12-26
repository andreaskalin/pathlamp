//! `view.format` on a markdown document keeps the reader on the source
//! line, on the character of the cursor mode where both views draw it,
//! and with the same line at the top when the cursor then fits (markdown
//! 6, markdown-as-written).

mod written_common;

use pathlamp_tui::Size;
use proptest::prelude::*;
use serde_json::json;
use written_common::*;

/// The number of the source line (from 1) that `needle` is first on.
#[track_caller]
fn line_of(text: &str, needle: &str) -> u64 {
    let at = text.lines().position(|line| line.contains(needle));
    at.unwrap_or_else(|| panic!("{needle:?} is not in the text")) as u64 + 1
}

/// `count` paragraphs of one row, a blank line after each.
fn paragraphs(from: usize, count: usize) -> String {
    (from..from + count)
        .map(|n| format!("paragraph {n}\n\n"))
        .collect()
}

const DIAGRAM: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n\n";

/// Every kind of block whose rows are not its source lines, with a screen
/// of paragraphs between them.
fn text() -> String {
    let table_row = format!("| alpha2 | {} |", "cell words ".repeat(12));
    [
        paragraphs(0, 12),
        "joined one\njoined two\njoined three\n\n".to_owned(),
        paragraphs(12, 12),
        format!("| h | i |\n|---|---|\n| alpha1 | x |\n{table_row}\n| alpha3 | y |\n\n"),
        paragraphs(24, 12),
        "> quoted\n>\n> - item one\n> - item two\n>   goes on\n> - item three\n\n".to_owned(),
        paragraphs(36, 12),
        "```rust\nfn first() {}\nfn second() {}\nfn third() {}\n```\n\n".to_owned(),
        paragraphs(48, 12),
        DIAGRAM.to_owned(),
        paragraphs(60, 12),
    ]
    .concat()
}

/// From source line `line`, whose text has `needle`, rendered: the source
/// view has the cursor on that line, and the way back leads to a row that
/// shows it.
#[track_caller]
fn stays_on(needle: &str) {
    let text = text();
    let line = line_of(&text, needle);
    for column in [false, true] {
        let mut v = viewer(&text);
        v.settle();
        v.go_to(line);
        if v.line() != line {
            // Inside a row: a jump puts the cursor on it.
            let doc = v.path("doc.md");
            v.ok("nav.goto", json!({"path": doc, "line": line}));
        }
        assert_eq!(v.line(), line, "the premise");
        v.settle();
        if column {
            let col = text.lines().nth(line as usize - 1).unwrap();
            let col = col.find(needle).unwrap() + 1;
            v.ok("view.cursor", json!({"line": line, "col": col}));
        }
        let from = v.cursor_row();
        assert!(from.contains(needle), "the premise: {from:?}");
        let told = v.ok("view.cursor", json!({}));
        v.write_out();
        let row = v.cursor_row();
        assert!(row.contains(needle), "column {column}: on {row:?}");
        assert_eq!(v.line(), line, "column {column}");
        v.settle();
        assert_eq!(v.line(), line, "column {column}, settled");
        v.render();
        v.settle();
        let row = v.cursor_row();
        assert!(row.contains(needle), "column {column}: back on {row:?}");
        assert_eq!(v.ok("view.cursor", json!({}))["offset"], told["offset"]);
        // And the line is not forgotten where the row shows several.
        v.write_out();
        assert_eq!(v.line(), line, "column {column}, there again");
    }
}

#[test]
fn from_the_lines_of_a_joined_paragraph() {
    // All three are on one row, which starts with the first.
    stays_on("joined one");
    stays_on("joined two");
    stays_on("joined three");
}

#[test]
fn from_a_wrapped_table_row_and_the_rows_beside_it() {
    stays_on("alpha1");
    stays_on("alpha2");
    stays_on("alpha3");
}

#[test]
fn from_a_list_in_a_quote() {
    stays_on("item one");
    stays_on("item two");
    stays_on("item three");
}

#[test]
fn from_a_code_block() {
    stays_on("fn first");
    stays_on("fn third");
}

/// The cursor on a lower row of the wrapped cell is on the table row's
/// line all the same.
#[test]
fn from_a_lower_row_of_a_wrapped_table_row() {
    let text = text();
    let line = line_of(&text, "alpha2");
    let mut v = viewer(&text);
    v.go_to(line);
    v.ok("view.scroll", json!({"unit": "line", "count": 2}));
    assert!(!v.cursor_row().contains("alpha2"), "the premise");
    assert_eq!(v.line(), line, "the premise");
    v.write_out();
    assert_eq!(v.line(), line);
}

/// Every row of a drawing shows all of its lines, so which of them the
/// cursor is on is not said.
#[test]
fn from_a_drawn_diagram_and_back() {
    let text = text();
    let first = line_of(&text, "```mermaid");
    let lines = first..first + 4;
    let mut v = viewer(&text);
    v.go_to(first + 1);
    v.settle();
    v.assert_shows("│ Alpha │");
    v.ok("view.scroll", json!({"unit": "line", "count": 3}));
    assert!(v.cursor_row().contains('│'), "the premise");
    v.write_out();
    assert!(lines.contains(&v.line()), "line {}", v.line());
    v.assert_shows("    a[Alpha] --> b[Beta]");
    v.go_to(first + 2);
    v.render();
    v.settle();
    v.assert_shows("│ Alpha │");
    assert!(lines.contains(&v.line()), "back on line {}", v.line());
    let row = v.cursor_row();
    assert!(row.starts_with(['┌', '│', '└']), "back on {row:?}");
}

/// Lines that a rendered view has no row of: the cursor goes to a row
/// beside them.
#[test]
fn from_a_line_that_renders_nothing_to_the_nearest_row() {
    let hidden = [
        "[ref]: a.md",
        "[ref]: a.md\n[two]: other.md\n[three]: a.md",
        "[ref]: a.md 'a title'",
    ];
    for lines in hidden {
        let text = format!("{}{lines}\n\n{}", paragraphs(0, 20), paragraphs(20, 20));
        let from = line_of(&text, "[ref]");
        for line in from..from + lines.lines().count() as u64 {
            let mut v = written(&text);
            v.go_to(line);
            v.render();
            let row = v.cursor_row();
            let near = ["paragraph 19", "", "paragraph 20"];
            assert!(near.contains(&row.as_str()), "{lines:?} {line}: {row:?}");
            v.assert_shows("paragraph 19");
            v.assert_shows("paragraph 20");
        }
    }
    // The front matter is at the top.
    let text = format!("---\na: 1\nb: 2\n---\n\n{}", paragraphs(0, 40));
    for line in 1..=5 {
        let mut v = written(&text);
        v.go_to(line);
        v.render();
        assert_eq!(v.cursor_row(), "paragraph 0", "from line {line}");
    }
}

/// Where both views have the same rows nothing on the screen moves.
#[test]
fn where_the_rows_are_the_same_the_screen_stays() {
    let text = paragraphs(0, 60);
    for (line, scroll) in [(1, 0), (31, 0), (61, -9), (61, 7), (119, 0)] {
        for column in [false, true] {
            let mut v = viewer(&text);
            v.go_to(line);
            v.ok("view.scroll", json!({"unit": "line", "count": scroll}));
            if column {
                v.ok("view.column", json!({"enabled": true}));
            }
            let before = v.place();
            v.write_out();
            assert_eq!(v.place(), before, "from {line}, {scroll}, {column}");
            v.render();
            assert_eq!(v.place(), before, "back to {line}, {scroll}, {column}");
        }
    }
}

/// Four lines that are not rendered are between the top and the cursor:
/// the top stays, and the cursor's row is another.
#[test]
fn the_top_line_stays_when_the_cursor_then_fits() {
    let defs = "[a1]: a.md\n[a2]: a.md\n[a3]: a.md\n\n";
    let text = format!("{}{defs}{}", paragraphs(0, 20), paragraphs(20, 30));
    let mut v = viewer(&text);
    // `paragraph 16` at the top, the cursor on `paragraph 20`.
    v.go_to(line_of(&text, "paragraph 30"));
    v.ok("view.goto", json!({"target": "top"}));
    v.go_to(line_of(&text, "paragraph 24"));
    v.go_to(line_of(&text, "paragraph 20"));
    let before = v.place();
    let hidden_below_top = before.body[0].starts_with("paragraph 1") || before.body[0].is_empty();
    assert!(hidden_below_top, "the premise: {before:#?}");
    v.write_out();
    let after = v.place();
    assert_eq!(after.body[0], before.body[0], "the top line");
    assert_eq!(after.row, before.row + 4, "{after:#?}");
    assert_eq!(v.cursor_row(), "paragraph 20");
    v.render();
    assert_eq!(v.place(), before);
}

/// Lines with no row that a file can start with.
const STARTS: [&str; 4] = [
    "---\ntitle: T\nb: 2\n---\n\n",
    "[r1]: a.md\n[r2]: other.md\n\n",
    "\n\n\n",
    "---\na: 1\n---\n\n\n[r1]: a.md\n\n",
];

/// Who looks at a file from its start wants its start: from the very top of
/// one view to the very top of the other, the cursor on its text.
#[test]
fn from_the_very_top_the_other_view_is_at_its_very_top() {
    for start in STARTS {
        let text = format!("{start}# Title\n\n{}", paragraphs(0, 40));
        let source = text_rows(&text, SIZE, &[]);
        for (needle, column) in [
            ("# Title", false),
            ("paragraph 0", false),
            ("paragraph 3", false),
            ("paragraph 3", true),
        ] {
            let line = line_of(&text, needle);
            let mut v = viewer(&text);
            v.go_to(line);
            if column {
                v.ok("view.cursor", json!({"line": line, "col": 4}));
            }
            assert_eq!(v.info()["top"], json!(0), "the premise");
            let rendered = v.place();
            assert_eq!(rendered.body[0], "# Title", "the premise");
            for round in 0..2 {
                v.write_out();
                assert_eq!(v.info()["top"], json!(0), "{start:?} {needle} {round}");
                assert_eq!(v.body(), source, "{start:?} {needle} {round}");
                assert_eq!(v.cursor_row(), needle);
                assert_eq!(v.line(), line);
                v.render();
                assert_eq!(v.place(), rendered, "{start:?} {needle} {round}");
            }
        }
    }
}

/// And from a line of the start itself, which has no row when rendered.
#[test]
fn from_the_first_line_of_the_source_to_the_very_top() {
    for start in STARTS {
        let text = format!("{start}# Title\n\n{}", paragraphs(0, 40));
        let mut v = written(&text);
        v.go_to(1);
        assert_eq!(v.info()["top"], json!(0), "the premise");
        v.render();
        assert_eq!(v.info()["top"], json!(0), "{start:?}");
        assert_eq!(v.cursor_row(), "# Title", "{start:?}");
    }
}

/// The start is longer than the screen, or leaves no room for the cursor's
/// line: the top line stays, as anywhere else.
#[test]
fn from_the_top_over_a_start_that_leaves_no_room_for_the_cursor() {
    // 18 rows of document: with `# Title` on line 19 it does not fit, and
    // on line 18 it is on the last row.
    for (keys, fits) in [(40, false), (16, false), (15, false), (14, true)] {
        let front: String = (0..keys).map(|n| format!("k{n}: v\n")).collect();
        let text = format!("---\n{front}---\n\n# Title\n\n{}", paragraphs(0, 40));
        let mut v = viewer(&text);
        v.go_to(line_of(&text, "# Title"));
        let rendered = v.place();
        assert_eq!(rendered.body[0], "# Title", "the premise");
        v.write_out();
        assert_eq!(v.cursor_row(), "# Title", "{keys} keys");
        let first = if fits { "---" } else { "# Title" };
        assert_eq!(v.body()[0], first, "{keys} keys");
        v.render();
        assert_eq!(v.place(), rendered, "{keys} keys");
    }
}

/// One row down is not the top: the top line stays.
#[test]
fn from_one_row_below_the_top_the_top_line_stays() {
    let items: String = (0..60).map(|n| format!("- item {n} here\n")).collect();
    let text = format!("---\ntitle: T\n---\n\n{items}");
    let mut v = viewer(&text);
    let mut steps = 0;
    while v.info()["top"] == json!(0) {
        v.ok("view.scroll", json!({"unit": "line"}));
        steps += 1;
        assert!(steps < 60, "the view never scrolled");
    }
    assert_eq!(v.info()["top"], json!(1), "the premise");
    let before = v.place();
    assert_eq!(before.body[0], "• item 1 here", "the premise");
    v.write_out();
    let after = v.place();
    assert_eq!(after.body[0], "- item 1 here");
    assert_eq!(after.row, before.row);
    assert_eq!(v.line(), before.cursor["line"].as_u64().unwrap());
    v.render();
    assert_eq!(v.place(), before);
}

/// The lines between would push the cursor off the screen: it stays on it.
#[test]
fn the_cursor_is_on_the_screen_when_the_top_cannot_stay() {
    let defs: String = (0..25).map(|n| format!("[a{n}]: a.md\n")).collect();
    let text = format!("{}{defs}\n{}", paragraphs(0, 20), paragraphs(20, 30));
    let line = line_of(&text, "paragraph 21");
    let mut v = viewer(&text);
    v.go_to(line_of(&text, "paragraph 25"));
    v.go_to(line);
    v.assert_shows("paragraph 19");
    v.write_out();
    assert_eq!(v.line(), line);
    assert_eq!(v.cursor_row(), "paragraph 21");
}

/// The character under the cursor of the cursor mode, where both views
/// draw it: also one that is not at the same place in its row.
#[test]
fn the_cursor_mode_stays_on_its_character() {
    let text = "\
A [link](a.md) then *emphasis* and `code` end
goes on with **strong** words

> - deep item

| cell one | cell two |
|---|---|
| body one | body two |

```
code line
```
";
    for needle in [
        "link", "then", "mphasis", "code", "end", "goes", "trong", "words", "eep", "cell two",
        "body two", "ode line",
    ] {
        let offset = text.find(needle).unwrap();
        let line = text[..offset].matches('\n').count() + 1;
        let col = offset - text[..offset].rfind('\n').map_or(0, |at| at + 1) + 1;
        let mut v = viewer(text);
        let at = v.ok("view.cursor", json!({"line": line, "col": col}));
        assert_eq!(at["offset"], json!(offset), "the premise: {needle}");
        for round in 0..2 {
            v.write_out();
            let at = v.ok("view.cursor", json!({}));
            assert_eq!(at["offset"], json!(offset), "{needle}, written, {round}");
            assert_eq!(at["line"], json!(line), "{needle}");
            v.render();
            let at = v.ok("view.cursor", json!({}));
            assert_eq!(at["offset"], json!(offset), "{needle}, rendered, {round}");
        }
    }
}

/// A character only the source draws: the mode stays on, on its line.
#[test]
fn the_cursor_mode_goes_from_a_link_target_to_its_line() {
    let text = format!(
        "{}see [the link](a.md) here\n\n{}",
        paragraphs(0, 20),
        paragraphs(20, 20)
    );
    let line = line_of(&text, "the link");
    let mut v = written(&text);
    v.ok("view.cursor", json!({"line": line, "col": 17}));
    v.render();
    let at = v.ok("view.cursor", json!({}));
    assert_eq!(at["line"], json!(line), "{at}");
    assert!(at["offset"].is_u64(), "the cursor mode ended: {at}");
}

/// Scrolled sideways, the text starts at the left edge again, as formatted
/// data does.
#[test]
fn the_view_starts_at_the_left_edge() {
    let wide = "word ".repeat(40);
    let text = format!("```\n{wide}\n```\n\n{wide}\n");
    let mut v = viewer_with(&[("doc.md", &text)], SIZE, &[("view.wrap", json!(false))]);
    v.write_out();
    v.ok("view.hscroll", json!({"offset": 12}));
    assert_eq!(v.info()["hscroll"], json!(12), "the premise");
    v.render();
    assert_eq!(v.info()["hscroll"], json!(0));
}

/// Blocks that render as rows of their own source lines, those that do
/// not, and those with no row.
fn block() -> impl Strategy<Value = String> {
    prop_oneof![
        (1usize..5).prop_map(|n| "some words of a line\n".repeat(n) + "\n"),
        (1usize..30).prop_map(|n| format!("{}\n\n", "long ".repeat(n))),
        (1usize..4).prop_map(|n| format!("{}\n", "- item\n".repeat(n))),
        (1usize..4).prop_map(|n| format!("{}\n", "> - quoted item\n".repeat(n))),
        (0usize..5).prop_map(|n| format!("```\n{}```\n\n", "code line\n".repeat(n))),
        (1usize..4).prop_map(|n| format!("| a | b |\n|---|---|\n{}\n", "| c | d |\n".repeat(n))),
        (1usize..4).prop_map(|n| format!("{}\n", "[ref]: a.md\n".repeat(n))),
        Just("## Heading\n\n".to_owned()),
        Just("<!-- a\ncomment -->\n\n".to_owned()),
        Just("\n\n\n".to_owned()),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, ..ProptestConfig::default() })]

    /// From any row of any such document the source view has the cursor
    /// on the line the rendered view said, on the screen, and so after a
    /// second round.
    #[test]
    fn the_source_line_stays_from_anywhere(
        blocks in prop::collection::vec(block(), 1..14),
        down in 0u64..80,
        up in 0i64..12,
        numbers in any::<bool>(),
    ) {
        let text = blocks.concat();
        let size = Size { width: 40, height: 12 };
        let options = [("view.line_numbers", json!(numbers))];
        let mut v = viewer_with(&[("doc.md", &text)], size, &options);
        v.ok("view.scroll", json!({"unit": "line", "count": down}));
        v.ok("view.scroll", json!({"unit": "line", "count": -up}));
        let line = v.line();
        v.write_out();
        prop_assert_eq!(v.line(), line);
        let place = v.place();
        prop_assert!(place.row < 10, "off the screen: {:?}", place);
        v.render();
        let place = v.place();
        prop_assert!(place.row < 10, "off the screen: {:?}", place);
        let line = v.line();
        v.write_out();
        prop_assert_eq!(v.line(), line, "after a second round");
    }
}
