//! Code blocks are drawn in a frame that spans the layout width, with
//! the language in the top border; a code line too long for the frame
//! wraps inside it.

mod common;

use common::{doc, text, texts, width};
use pathlamp_layout::{
    Cell, CodeLine, Glyphs, Layout, LayoutOptions, code_line, code_lines, layout,
};
use pathlamp_model::{Block, BlockKind};
use pathlamp_text::{expand_tabs, sanitise};
use proptest::prelude::*;

fn lay_as(md: &str, w: usize, glyphs: Glyphs) -> Layout {
    layout(&doc(md), w, &LayoutOptions::default(), glyphs)
}

fn lay_at(md: &str, w: usize) -> Layout {
    lay_as(md, w, Glyphs::Unicode)
}

/// A framed body row: `│ ` + `content` padded to `inner` + ` │`.
fn row(content: &str, inner: usize) -> String {
    format!("│ {content:<inner$} │")
}

#[test]
fn a_fenced_block_with_a_language_has_the_label_in_the_top_border() {
    let l = lay_at("```rust\nfn x() {}\n```", 20);
    assert_eq!(
        texts(&l),
        vec![
            "┌ rust ────────────┐".to_string(),
            row("fn x() {}", 16),
            "└──────────────────┘".to_string(),
        ]
    );
}

#[test]
fn a_fenced_block_without_a_language_has_no_label() {
    let l = lay_at("```\nab\n```", 10);
    assert_eq!(
        texts(&l),
        vec![
            "┌────────┐".to_string(),
            row("ab", 6),
            "└────────┘".to_string()
        ]
    );
}

#[test]
fn an_indented_block_is_framed_without_a_label_and_without_its_indent() {
    let l = lay_at("    a\n    b\n", 10);
    assert_eq!(
        texts(&l),
        vec![
            "┌────────┐".to_string(),
            row("a", 6),
            row("b", 6),
            "└────────┘".to_string()
        ]
    );
}

#[test]
fn an_indented_block_keeps_indent_beyond_four_columns_on_every_line() {
    let l = lay_at("      a\n\n      b", 12);
    assert_eq!(texts(&l)[1], row("  a", 8));
    assert_eq!(texts(&l)[2], row("", 8));
    assert_eq!(texts(&l)[3], row("  b", 8));
}

#[test]
fn a_long_code_line_wraps_inside_the_frame_and_loses_nothing() {
    let l = lay_at("```\nabcdefghijklmn\n```", 10);
    assert_eq!(
        texts(&l),
        vec![
            "┌────────┐".to_string(),
            row("abcdef", 6),
            row("ghijkl", 6),
            row("mn", 6),
            "└────────┘".to_string()
        ]
    );
}

#[test]
fn wrapping_keeps_whitespace_and_breaks_mid_word() {
    let l = lay_at("```\na b  c d\n```", 9);
    let body: Vec<String> = texts(&l)[1..texts(&l).len() - 1].to_vec();
    assert_eq!(body, vec![row("a b  ", 5), row("c d", 5)]);
}

#[test]
fn the_frame_is_as_wide_as_the_layout_width_at_every_width() {
    let md = "```rust\nlet answer = 42; // a fairly long comment line\nx\n```";
    for w in [12, 30, 57, 80] {
        let l = lay_at(md, w);
        assert!(l.lines.len() >= 3);
        for line in &l.lines {
            assert_eq!(width(line), w, "{:?} at {w}", text(line));
        }
    }
}

#[test]
fn the_ascii_glyph_set_uses_plus_minus_and_bar() {
    let l = lay_as("```rust\nx\n```", 12, Glyphs::Ascii);
    assert_eq!(
        texts(&l),
        vec![
            "+ rust ----+".to_string(),
            "| x        |".to_string(),
            "+----------+".to_string(),
        ]
    );
}

#[test]
fn the_basic_glyph_set_draws_the_unicode_frame() {
    let a = lay_as("```rust\nx\n```", 12, Glyphs::Basic);
    assert_eq!(a, lay_at("```rust\nx\n```", 12));
}

#[test]
fn classes_name_the_body_the_frame_and_the_label() {
    let l = lay_at("```rust\nx\n```", 12);
    let classes = |i: usize| -> Vec<(&str, &str)> {
        l.lines[i]
            .runs
            .iter()
            .map(|r| (r.class.as_str(), r.text.as_str()))
            .collect()
    };
    assert_eq!(
        classes(0),
        vec![
            ("code.frame", "┌"),
            ("code.lang", " rust "),
            ("code.frame", "────┐")
        ]
    );
    let body = classes(1);
    assert_eq!(body.first(), Some(&("code.frame", "│")));
    assert_eq!(body.last(), Some(&("code.frame", "│")));
    assert!(
        body.iter()
            .any(|(c, t)| *c == "code.block" && t.contains('x'))
    );
    assert_eq!(classes(2), vec![("code.frame", "└──────────┘")]);
}

#[test]
fn a_missing_closing_fence_still_gets_a_bottom_border() {
    let l = lay_at("```\nab", 10);
    assert_eq!(texts(&l).last().unwrap(), "└────────┘");
    assert_eq!(texts(&l).len(), 3);
}

#[test]
fn an_empty_fenced_block_is_two_borders() {
    let l = lay_at("```\n```", 6);
    assert_eq!(texts(&l), vec!["┌────┐".to_string(), "└────┘".to_string()]);
}

#[test]
fn blank_code_lines_are_framed() {
    let l = lay_at("```\na\n\nb\n```", 8);
    assert_eq!(texts(&l)[2], row("", 4));
    assert_eq!(texts(&l).len(), 5);
}

#[test]
fn a_long_label_is_cut_to_the_frame() {
    let l = lay_at("```verylonglanguage\nx\n```", 10);
    let top = text(&l.lines[0]);
    assert_eq!(width(&l.lines[0]), 10);
    assert!(top.starts_with("┌ very"), "{top}");
    assert!(top.ends_with('┐'));
}

#[test]
fn code_is_sanitised_and_tabs_expand_from_the_start_of_the_code_line() {
    let l = lay_at("```\na\x1bb\tc\n```", 20);
    assert_eq!(texts(&l)[1], row("a^[b    c", 16));
}

#[test]
fn wide_characters_wrap_by_display_width() {
    let l = lay_at("```\n日本語日本語\n```", 9);
    let t = texts(&l);
    assert_eq!(t[1], "│ 日本  │");
    assert_eq!(l.lines.iter().map(width).collect::<Vec<_>>(), vec![9; 5]);
}

#[test]
fn a_tab_wider_than_the_frame_is_split_and_nothing_is_lost() {
    let l = lay_at("```\n\tx\n```", 6);
    let body: String = texts(&l)[1..texts(&l).len() - 1]
        .iter()
        .map(|t| t.trim_matches('│').trim().to_string())
        .collect();
    assert_eq!(body, "x");
    for line in &l.lines {
        assert_eq!(width(line), 6);
    }
}

#[test]
fn body_cells_map_to_the_code_and_the_frame_maps_to_no_code() {
    let md = "```rust\nab\ncd\n```";
    let l = lay_at(md, 12);
    let at = |line, col| l.map.to_source(Cell { line, col });
    assert_eq!(at(1, 2), Some(md.find("ab").unwrap()));
    assert_eq!(at(1, 3), Some(md.find('b').unwrap()));
    assert_eq!(at(2, 2), Some(md.find("cd").unwrap()));
    for col in [0, 1, 4, 10, 11] {
        assert_eq!(at(1, col), None, "col {col}");
    }
    assert_eq!(
        l.map.to_cell(md.find('b').unwrap()),
        Some(Cell { line: 1, col: 3 })
    );
}

#[test]
fn the_border_lines_map_to_the_fence_lines() {
    let md = "```rust\nab\n```";
    let l = lay_at(md, 12);
    assert_eq!(l.map.to_source(Cell { line: 0, col: 3 }), Some(0));
    assert_eq!(
        l.map.to_source(Cell { line: 2, col: 5 }),
        Some(md.rfind("```").unwrap())
    );
    let src = |i: usize| &md[l.lines[i].source.start.offset..l.lines[i].source.end.offset];
    assert_eq!(src(0), "```rust");
    assert_eq!(src(1), "ab");
    assert_eq!(src(2), "```");
    assert_eq!(l.map.to_cell(0), Some(Cell { line: 0, col: 0 }));
}

#[test]
fn a_wrapped_line_maps_its_continuation_to_the_middle_of_the_code_line() {
    let md = "```\nabcdefgh\n```";
    let l = lay_at(md, 9);
    assert_eq!(
        l.map.to_source(Cell { line: 2, col: 2 }),
        Some(md.find('f').unwrap())
    );
    assert_eq!(
        l.map.to_cell(md.find('f').unwrap()),
        Some(Cell { line: 2, col: 2 })
    );
}

#[test]
fn a_frame_that_cannot_fit_shows_the_code_plain_and_loses_nothing() {
    for w in 0..6 {
        let l = lay_at("```rust\nabcdefgh\n```", w);
        let all: String = texts(&l).concat();
        assert_eq!(all, "abcdefgh", "width {w}");
        for line in &l.lines {
            assert!(width(line) <= w.max(1), "{:?} at {w}", text(line));
            assert!(line.runs.iter().all(|r| r.class == "code.block"));
        }
    }
}

#[test]
fn a_block_after_a_code_block_is_unaffected() {
    let l = lay_at("```\nx\n```\n\nafter", 10);
    assert_eq!(texts(&l).last().unwrap(), "after");
}

fn code_source() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        4 => "[a-z]{1,6}".boxed(),
        2 => Just(" ".to_string()).boxed(),
        1 => Just("\t".to_string()).boxed(),
        1 => Just("\x1b".to_string()).boxed(),
        1 => Just("\u{202e}".to_string()).boxed(),
        1 => Just("日本".to_string()).boxed(),
        1 => Just("😀".to_string()).boxed(),
        1 => Just("e\u{301}".to_string()).boxed(),
        2 => Just("\n".to_string()).boxed(),
        1 => Just("\r\n".to_string()).boxed(),
    ];
    prop::collection::vec(piece, 0..25).prop_map(|v| v.concat())
}

fn expected_body(code: &str) -> String {
    code.lines()
        .map(|line| expand_tabs(&sanitise(line), 4, Default::default()))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn framed_code_keeps_every_character_at_every_width(
        code in code_source(),
        lang in prop::sample::select(vec!["", "rust", "a-very-long-language-name"]),
        w in prop::sample::select(vec![0usize, 1, 2, 5, 6, 7, 10, 20, 80]),
    ) {
        let md = format!("```{lang}\n{code}\n```");
        let d = doc(&md);
        let l = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
        let again = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
        prop_assert_eq!(&l, &again);
        // Sanitised.
        for r in l.lines.iter().flat_map(|l| &l.runs) {
            prop_assert!(!r.text.chars().any(char::is_control), "{:?}", r.text);
        }
        // No line is wider than the width (but for a wide grapheme in a
        // frame of width 1), and a frame is exactly as wide.
        for line in &l.lines {
            prop_assert!(width(line) <= w.max(2), "{:?} at {}", text(line), w);
            if w >= 6 {
                prop_assert_eq!(width(line), w);
            }
        }
        // Every character of the code shows, in order.
        let body: String = l
            .lines
            .iter()
            .flat_map(|line| line.runs.iter().filter(|r| r.class == "code.block"))
            .map(|r| r.text.as_str())
            .collect();
        let shown: String = body.chars().filter(|c| *c != ' ').collect();
        let want: String = expected_body(&code).chars().filter(|c| *c != ' ').collect();
        prop_assert_eq!(shown, want);
        // Every offset maps, and mapped cells round-trip.
        for o in (0..=md.len()).filter(|&o| md.is_char_boundary(o)) {
            let c = l.map.to_cell(o).expect("an offset maps");
            prop_assert!(c.line < l.lines.len());
        }
        for (i, line) in l.lines.iter().enumerate() {
            for col in 0..width(line) {
                if let Some(o) = l.map.to_source(Cell { line: i, col }) {
                    prop_assert!(o <= md.len());
                    let back = l.map.to_cell(o).unwrap();
                    prop_assert_eq!(l.map.to_source(back), Some(o));
                }
            }
        }
    }
}

/// The code of a layout: the text of its `code.block` runs, trimmed of
/// the frame's padding, one entry per row.
fn code_rows(l: &Layout) -> Vec<String> {
    l.lines
        .iter()
        .flat_map(|line| line.runs.iter().filter(|r| r.class == "code.block"))
        .map(|r| r.text.trim().to_string())
        .collect()
}

#[test]
fn a_fenced_block_in_a_quote_is_framed_after_the_bar_without_its_markers() {
    let l = lay_at("> ```rust\n> a\n>\n> b\n> ```", 20);
    assert_eq!(
        texts(&l),
        vec![
            "│ ┌ rust ──────────┐".to_string(),
            format!("│ {}", row("a", 14)),
            format!("│ {}", row("", 14)),
            format!("│ {}", row("b", 14)),
            "│ └────────────────┘".to_string(),
        ]
    );
    assert_eq!(code_rows(&l), vec!["a", "", "b"]);
    for line in &l.lines {
        assert_eq!(width(line), 20);
    }
}

#[test]
fn a_fenced_block_in_a_list_item_is_framed_after_the_marker_and_indent() {
    let l = lay_at("- item\n\n  ```\n  a\n\n  b\n  ```", 20);
    let t = texts(&l);
    assert_eq!(t[0], "• item");
    assert_eq!(t[2], "  ┌────────────────┐");
    assert_eq!(t[3], format!("  {}", row("a", 14)));
    assert_eq!(t[4], format!("  {}", row("", 14)));
    assert_eq!(t[5], format!("  {}", row("b", 14)));
    assert_eq!(t[6], "  └────────────────┘");
}

#[test]
fn a_block_right_after_the_marker_takes_the_marker_line() {
    let l = lay_at("1. ```\n   a\n   ```\n2. z", 20);
    assert_eq!(
        texts(&l),
        vec![
            "1. ┌───────────────┐".to_string(),
            format!("   {}", row("a", 13)),
            "   └───────────────┘".to_string(),
            "2. z".to_string(),
        ]
    );
}

#[test]
fn a_fenced_block_in_a_quote_in_a_list_item_shows_only_its_code() {
    let l = lay_at("- > ```\n  > x\n  >   y\n  > ```", 20);
    assert_eq!(
        texts(&l),
        vec![
            "• │ ┌──────────────┐".to_string(),
            format!("  │ {}", row("x", 12)),
            format!("  │ {}", row("  y", 12)),
            "  │ └──────────────┘".to_string(),
        ]
    );
    for line in &l.lines {
        assert_eq!(width(line), 20);
    }
}

#[test]
fn an_indented_block_in_a_list_item_loses_the_indent_and_only_that() {
    let l = lay_at("- item\n\n      code\n        more\n", 20);
    assert_eq!(code_rows(&l), vec!["code", "more"]);
    let t = texts(&l);
    assert_eq!(t[3], format!("  {}", row("code", 14)));
    assert_eq!(t[4], format!("  {}", row("  more", 14)));
}

#[test]
fn a_closing_fence_is_found_after_the_prefix() {
    let l = lay_at("> ```\n> a\n> ```\n\nafter", 12);
    assert_eq!(texts(&l)[2], "│ └────────┘");
    assert_eq!(texts(&l).len(), 5);
}

#[test]
fn a_frame_in_a_container_maps_code_cells_and_never_the_prefix() {
    let md = "> ```\n> ab\n> ```";
    let l = lay_at(md, 20);
    let at = |line, col| l.map.to_source(Cell { line, col });
    assert_eq!(at(1, 4), Some(md.find("ab").unwrap()));
    assert_eq!(at(1, 5), Some(md.find('b').unwrap()));
    for col in [0, 1, 2, 3, 6] {
        assert_eq!(at(1, col), None, "col {col}");
    }
    assert_eq!(
        l.map.to_cell(md.find('b').unwrap()),
        Some(Cell { line: 1, col: 5 })
    );
}

#[test]
fn a_container_that_leaves_no_room_shows_the_code_plain() {
    let l = lay_at("- ```\n  abcdef\n  ```", 6);
    let code = code_rows(&l).concat();
    assert_eq!(code, "abcd".to_string() + "ef");
}

/// `code` fenced (or indented) and put into a container: the prefix of
/// its first line and of the others.
fn contained(code: &str, fenced: bool, first: &str, rest: &str) -> String {
    let body = if fenced {
        format!("```\n{code}\n```")
    } else {
        code.lines()
            .map(|l| format!("    {l}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    body.lines()
        .enumerate()
        .map(|(i, l)| format!("{}{l}\n", if i == 0 { first } else { rest }))
        .collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn code_in_containers_shows_every_character_once_and_no_prefix(
        // An indented block's first line is not blank, and a list item
        // has text after its marker: the first line starts with a letter.
        code in "[a-z][a-z ]{0,5}(\n[a-z ]{0,6}){0,3}",
        // Without its space, `>` leaves an indented line one column
        // short, so `(">", ">")` is only offered for a fenced block.
        (fenced, (first, rest)) in any::<bool>().prop_flat_map(|fenced| {
            let mut containers = vec![
                ("", ""),
                ("> ", "> "),
                ("- ", "  "),
                ("1. ", "   "),
                ("> - ", ">   "),
                ("- > ", "  > "),
            ];
            if fenced {
                containers.push(("> ", ">"));
            }
            prop::sample::select(containers).prop_map(move |c| (fenced, c))
        }),
        w in prop::sample::select(vec![0usize, 3, 8, 12, 20, 80]),
    ) {
        let md = contained(&code, fenced, first, rest);
        let d = doc(&md);
        let l = layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode);
        prop_assert_eq!(&l, &layout(&d, w, &LayoutOptions::default(), Glyphs::Unicode));
        let shown: String = code_rows(&l).concat().chars().filter(|c| *c != ' ').collect();
        let want: String = code.chars().filter(|c| *c != ' ' && *c != '\n').collect();
        prop_assert_eq!(shown, want, "{:?} at {}", md, w);
        for line in &l.lines {
            prop_assert!(width(line) <= w.max(2 + 4), "{:?} at {}", text(line), w);
            for r in line.runs.iter().filter(|r| r.class == "code.block") {
                prop_assert!(!r.text.contains(['>', '-', '`']), "{:?}", r.text);
            }
        }
        for (i, line) in l.lines.iter().enumerate() {
            for col in 0..width(line) {
                if let Some(o) = l.map.to_source(Cell { line: i, col }) {
                    prop_assert!(md.as_bytes()[o].is_ascii_lowercase() || md.as_bytes()[o] == b'`' || md.as_bytes()[o] == b' ');
                    prop_assert_eq!(l.map.to_source(l.map.to_cell(o).unwrap()), Some(o));
                }
            }
        }
    }
}

#[test]
fn code_lines_are_the_lines_between_the_fences_without_container_prefix() {
    let md = "> ```rust\n> fn a() {}\n>\n> let b = 1;\n> ```\n";
    let d = doc(md);
    let block = &d.blocks[0].children[0];
    let lines: Vec<&str> = pathlamp_layout::code_lines(md, block)
        .into_iter()
        .map(|r| &md[r])
        .collect();
    assert_eq!(lines, vec!["fn a() {}", "", "let b = 1;"]);
}

#[test]
fn code_lines_of_an_unclosed_block_run_to_its_end() {
    let md = "```\nx\ny";
    let d = doc(md);
    let lines: Vec<&str> = pathlamp_layout::code_lines(md, &d.blocks[0])
        .into_iter()
        .map(|r| &md[r])
        .collect();
    assert_eq!(lines, vec!["x", "y"]);
}

/// What each line of the first code block of `md` is, looked at alone.
fn lines_alone(md: &str) -> Vec<CodeLine> {
    let d = doc(md);
    let Some(block) = first_code(&d.blocks) else {
        return Vec::new();
    };
    let (from, to) = (block.source.start.offset, block.source.end.offset);
    let mut at = 0;
    let mut lines = Vec::new();
    for line in md.split_inclusive('\n') {
        let end = at + line.trim_end_matches(['\r', '\n']).len();
        if at < to && at + line.len() > from {
            lines.push(code_line(md, block, at..end));
        }
        at += line.len();
    }
    lines
}

fn first_code(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().find_map(|block| match block.kind {
        BlockKind::Code { .. } => Some(block),
        _ => first_code(&block.children),
    })
}

#[test]
fn a_line_looked_at_alone_is_a_fence_or_code_without_the_prefix() {
    let md = "> ```rust x\n> a\n> ```\n";
    let is = |line| match line {
        CodeLine::Open(at) => ("open", &md[at]),
        CodeLine::Code(at) => ("code", &md[at]),
        CodeLine::Close(at) => ("close", &md[at]),
    };
    let lines: Vec<_> = lines_alone(md).into_iter().map(is).collect();
    assert_eq!(
        lines,
        [("open", "```rust x"), ("code", "a"), ("close", "```")]
    );
}

proptest! {
    /// Of any code block the lines looked at alone are those looked at
    /// together.
    #[test]
    fn lines_looked_at_alone_are_those_of_the_block(
        prefix in prop::sample::select(vec![("", ""), ("> ", "> "), ("- ", "  "), ("> 1. ", ">    "), ("   ", " ")]),
        fence in prop::sample::select(vec!["```", "~~~~", "```rust", "    ", "\t"]),
        lines in prop::collection::vec(
            prop::sample::select(vec!["", " ", "a", "  b", "\tc", "```", " ````  ", "~~~", "~~~~~", "    d", "> e", "- f", "\r"]),
            0..8,
        ),
    ) {
        let mut md = format!("{}{fence}first\n", prefix.0);
        for line in lines {
            md += &format!("{}{line}\n", prefix.1);
        }
        let d = doc(&md);
        // A tab after a marker may be too little for code.
        let code = first_code(&d.blocks).map_or(Vec::new(), |block| code_lines(&md, block));
        let alone: Vec<_> = lines_alone(&md)
            .into_iter()
            .filter_map(|line| match line {
                CodeLine::Code(at) => Some(at),
                _ => None,
            })
            .collect();
        prop_assert_eq!(alone, code, "{:?}", md);
    }
}
