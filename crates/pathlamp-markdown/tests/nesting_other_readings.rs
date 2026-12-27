//! A mark past a limit (`nesting_limit.rs`) beside what else the parser is
//! not given as it is written: formulas, the white space in labels, escaped
//! bars. Each is read as if it stood in a line of text that starts so, and
//! nothing is shown that is not written.

mod common;
#[path = "common/formulas.rs"]
mod formulas;
mod nesting_common;

use common::{verify_ranges, verify_ranges_above_table};
use formulas::{Found, found};
use nesting_common::{MARKS, around, around_word, doc, each, source, text};
use pathlamp_model::{Block, BlockKind, Document, LinkKind, Span, SpanKind};
use proptest::prelude::*;

/// As many marks as open blocks on a line.
fn deep() -> String {
    ">".repeat(MARKS)
}

/// `lines`, each behind as many marks as open blocks.
fn behind(lines: &[&str]) -> String {
    let line = |line: &&str| format!("{}{line}\n", deep());
    lines.iter().map(line).collect()
}

/// The only block behind the marks of `doc`.
#[track_caller]
fn only(doc: &Document) -> &Block {
    let (names, block) = around(doc, MARKS);
    assert_eq!(names, "q".repeat(MARKS), "{:?}", doc.text.text());
    block
}

/// The source of a formula and its TeX.
fn place_and_tex<'d>(doc: &'d Document, formula: &'d Found) -> (&'d str, &'d str) {
    let source = formula.source.start.offset..formula.source.end.offset;
    (&doc.text.text()[source], &formula.tex)
}

fn all_spans<'s>(spans: &'s [Span], out: &mut Vec<&'s Span>) {
    for span in spans {
        out.push(span);
        all_spans(&span.children, out);
    }
}

mod with_formulas {
    use super::*;

    /// The marks stand in the text, and the formula is what is written.
    #[track_caller]
    fn assert_formulas(lines: &[&str], expected: &[(&str, &str)]) {
        for end in ["\n", "\r\n"] {
            let written = |s: &str| s.replace('\n', end);
            let md = written(&behind(lines));
            let doc = doc(&md);
            let found = found(&doc.blocks);
            let found: Vec<_> = found.iter().map(|f| place_and_tex(&doc, f)).collect();
            let marks = deep();
            // Within a formula of several lines are the marks of the later ones.
            let source = |s: &str| written(&s.replace('\n', &format!("\n{marks}")));
            let expected: Vec<_> = expected.iter().map(|(s, tex)| (source(s), *tex)).collect();
            let expected: Vec<_> = expected.iter().map(|(s, tex)| (s.as_str(), *tex)).collect();
            assert_eq!(found, expected, "{lines:?}");
            assert_eq!(text(&only(&doc).spans), lines.join("\n"), "{lines:?}");
        }
    }

    #[test]
    fn behind_the_first_mark_past_the_limit() {
        for mark in [">", "> ", "- ", "+ ", "* ", "1. ", "7) ", "[^b]: "] {
            let line = format!("{mark}$x_1$ and $y$");
            assert_formulas(&[&line], &[("$x_1$", "x_1"), ("$y$", "y")]);
        }
    }

    /// A price is none, as in any other text.
    #[test]
    fn prices_behind_the_mark_are_none() {
        assert_formulas(&["> $5 and $10", "- a$x$ b"], &[]);
    }

    /// It starts on a line before the first mark that is past the limit, and
    /// ends after it.
    #[test]
    fn around_the_first_mark_past_the_limit() {
        for mark in [">", "> ", "- ", "+ ", "* ", "1. ", "7) ", "[^b]: "] {
            let last = format!("{mark}c$ d");
            let tex = format!("b\n{mark}c");
            assert_formulas(&["a $b", &last], &[(&format!("${tex}$"), &tex)]);
        }
    }

    /// What may be at the ends of a formula is said of the mark, not of what the
    /// parser is given for it.
    #[test]
    fn a_mark_at_the_end_of_a_formula() {
        assert_formulas(&["a $b", ">$ c"], &[("$b\n>$", "b\n>")]);
        assert_formulas(&["a $b", "> >$ c"], &[("$b\n> >$", "b\n> >")]);
    }

    #[test]
    fn around_several_marks_past_the_limit() {
        assert_formulas(
            &["> a $b", "- c", "> d$ e $f$", "1. $g$"],
            &[("$b\n- c\n> d$", "b\n- c\n> d"), ("$f$", "f"), ("$g$", "g")],
        );
    }

    /// What is before the mark on its own line is no part of the text.
    #[test]
    fn right_before_and_after_a_mark() {
        assert_formulas(
            &["$a$", ">$b$", "> $c$"],
            &[("$a$", "a"), ("$b$", "b"), ("$c$", "c")],
        );
    }

    #[test]
    fn alone_in_its_lines_with_a_mark_within() {
        for mark in ["> ", "- ", "1. "] {
            let md = behind(&["$$", &format!("{mark}x_1"), "$$"]);
            let doc = doc(&md);
            let block = only(&doc);
            let BlockKind::Math { tex, fence: None } = &block.kind else {
                panic!("{mark:?} is in {:?}", block.kind);
            };
            assert_eq!(tex.trim(), format!("{mark}x_1"));
            assert_eq!(text(&block.spans), format!("$$\n{mark}x_1\n$$"));
        }
    }

    /// In a fence every line is its text, and the marks past the limit too.
    #[test]
    fn in_a_fence() {
        for mark in [">", "> ", "- ", "1. ", "[^b]: "] {
            let doc = doc(&behind(&["```math", &format!("{mark}x_1"), "y", "```"]));
            let block = only(&doc);
            let BlockKind::Math {
                tex,
                fence: Some(_),
            } = &block.kind
            else {
                panic!("{mark:?} is in {:?}", block.kind);
            };
            assert_eq!(tex, &format!("{mark}x_1\ny"));
            assert_eq!(text(&block.spans), format!("```math\n{mark}x_1\ny\n```"));
        }
    }

    /// Past the limit of levels the same is so.
    #[test]
    fn behind_a_deep_indent() {
        let list: String = (0..25)
            .map(|i| format!("{}- w{i}. $x_{i}$\n", "\t".repeat(i)))
            .collect();
        let doc = doc(&list);
        let found = found(&doc.blocks);
        let found: Vec<_> = found.iter().map(|f| f.tex.clone()).collect();
        let expected: Vec<_> = (0..25).map(|i| format!("x_{i}")).collect();
        assert_eq!(found, expected);
        let (names, block) = around_word(&doc, "w24.");
        assert_eq!(
            (names.len(), text(&block.spans).as_str()),
            (24, "w23. $x_23$\n- w24. $x_24$")
        );
    }
}

mod with_labels {
    use super::*;

    /// White space that comrak is given other characters for.
    const SPACES: [char; 5] = ['\u{b}', '\u{c}', '\u{85}', '\u{a0}', '\u{3000}'];

    #[test]
    fn a_footnote_with_odd_white_space_is_found_beside_a_mark() {
        for space in SPACES {
            for mark in [">", "> ", "- ", "1. "] {
                let label = format!("{space}k");
                let md = format!(
                    "[^{label}]: w1 [^{label}]\n\n{}{mark}w2 [^{label}]\n",
                    deep()
                );
                let doc = doc(&md);
                let (_, block) = around_word(&doc, "w2");
                assert_eq!(text(&block.spans), format!("{mark}w2 [^{label}]"));
                let mut spans = Vec::new();
                all_spans(&block.spans, &mut spans);
                let links = spans.iter().filter_map(|span| span.link.as_ref());
                assert!(
                    links.clone().all(|link| link.kind == LinkKind::Footnote),
                    "{md:?}"
                );
                assert_eq!(links.count(), 1, "{md:?}");
                assert!(
                    matches!(&doc.blocks[0].kind, BlockKind::Footnote { label: l } if *l == label),
                    "{md:?}"
                );
            }
        }
    }

    /// The mark past the limit is itself one of a label with such white space.
    #[test]
    fn a_label_past_the_limit_is_text_as_it_is_written() {
        for space in SPACES {
            for rest in [
                format!("[^{space}k]: a"),
                format!("[^k{space}]: a [^k{space}]"),
                format!("[^{space}]:[^{space}]"),
                format!("> [^{space}k{space}]: a"),
            ] {
                let doc = doc(&behind(&[&rest]));
                let block = only(&doc);
                assert_eq!(block.kind, BlockKind::Paragraph, "{rest:?}");
                assert_eq!(text(&block.spans), rest);
                assert_eq!(source(&doc, block), rest);
            }
        }
    }
}

mod with_bars {
    use super::*;

    /// The lines above a table are read as cells are: `\|` is a bar.
    #[test]
    fn above_a_table_an_escaped_bar_is_a_bar() {
        for (written, shown) in [
            (r"a \| b", "a | b"),
            (r"a \\| b", r"a \| b"),
            (r"`a \| b`", "a | b"),
        ] {
            for mark in [">", "> ", "- ", "1. "] {
                let md = behind(&[
                    &format!("{mark}{written}"),
                    "| h |",
                    "|---|",
                    r"| c \| d \\| e |",
                ]);
                let doc = doc(&md);
                let mut blocks = Vec::new();
                each(&doc.blocks, 0, &mut blocks);
                let blocks: Vec<_> = blocks[MARKS..].iter().map(|(_, block)| *block).collect();
                assert_eq!(blocks.len(), 2, "{md:?}");
                let above = blocks[0];
                assert_eq!(text(&above.spans), format!("{mark}{shown}"));
                let range = (above.source.start.offset, above.source.end.offset);
                verify_ranges_above_table(&doc, &above.spans, range).unwrap();
                assert!(matches!(blocks[1].kind, BlockKind::Table { .. }), "{md:?}");
                assert_eq!(text(&blocks[1].rows[1][0]), r"c | d \| e");
            }
        }
    }

    /// The first mark past the limit starts a row of the table.
    #[test]
    fn a_row_that_starts_with_a_mark_has_it_in_its_first_cell() {
        for (mark, last) in [
            ("> ", "f"),
            ("- ", "f"),
            ("+ ", "f"),
            ("1. ", "f"),
            ("> ", "$f$"),
        ] {
            let row = format!(r"{mark}a \| b | c \\| d |");
            let md = behind(&["| h | i |", "|---|---|", &row, &format!("| e | {last} |")]);
            let doc = doc(&md);
            let table = only(&doc);
            assert!(
                matches!(table.kind, BlockKind::Table { .. }),
                "{mark:?}: {:?}",
                table.kind
            );
            let rows: Vec<Vec<String>> = table
                .rows
                .iter()
                .map(|row| row.iter().map(|cell| text(cell)).collect())
                .collect();
            let first = format!("{mark}a | b");
            assert_eq!(
                rows,
                [["h", "i"], [first.as_str(), r"c \| d"], ["e", last]],
                "{mark:?}"
            );
            if last == "f" {
                common::verify_table(&doc, table).unwrap();
            } else {
                assert_eq!(found(&doc.blocks).len(), 1);
            }
        }
    }
}

mod all_of_them {
    use super::*;

    /// Each has a reading of its own.
    #[test]
    fn a_formula_a_label_and_an_escaped_bar_beside_a_mark() {
        let label = "[^\u{a0}k\u{c}]";
        let md = format!(
            "{label}: w1\n\n{}",
            behind(&[
                &format!(r"> a \\| $x_1$ {label} b"),
                &format!("- $y$ {label} \\\\| c")
            ])
        );
        let doc = doc(&md);
        let (names, block) = around_word(&doc, "$x_1$");
        assert_eq!(names, "q".repeat(MARKS));
        let shown = format!("> a \\| $x_1$ {label} b\n- $y$ {label} \\| c");
        assert_eq!(text(&block.spans), shown);
        assert_eq!(found(&doc.blocks).len(), 2);
    }

    /// Whatever characters are in the text, none is taken for another, and
    /// one that is only written as an entity is one of them.
    #[test]
    fn a_text_with_every_character_that_could_stand_for_another() {
        let of = |from: u32, to: u32| (from..=to).filter_map(char::from_u32);
        let controls: String = of(1, 31)
            .chain([127 as char])
            .filter(|c| !matches!(c, '\t'..='\r'))
            .collect();
        let latin: String = of(0x80, 0x9f).filter(|c| *c != '\u{85}').collect();
        let manuscripts: String = of(0x2e00, 0x2e2e).collect();
        let private: String = of(0xe000, 0xf8ff).collect();
        let entities: String = (1..32)
            .filter(|c| !(9..=13).contains(c))
            .map(|c| format!("&#{c};"))
            .collect();
        let read: String = of(1, 31).filter(|c| !matches!(c, '\t'..='\r')).collect();
        for (more, shown) in [
            (controls.clone(), controls.clone()),
            (latin.clone(), latin),
            (manuscripts.clone(), manuscripts),
            (private.clone(), private),
            (entities, read),
            (
                "{}^$%;,?@~'\"/=:.".to_string(),
                "{}^$%;,?@~'\"/=:.".to_string(),
            ),
        ] {
            let md = behind(&[&format!("> w1{more}w2"), "- w3 $x$", "1. w4", "[^b]: w5"]);
            let doc = doc(&md);
            // It may be shown as it is written if no character is left.
            let block = only_or_code(&doc);
            if let Some(block) = block {
                let start = format!("> w1{shown}w2\n- w3 $x$\n1. w4\n[^b]: w5");
                assert_eq!(text(&block.spans), start);
            } else {
                assert!(more == controls, "{more:?} leaves some characters");
            }
        }
    }

    /// The block behind the marks, or `None` for a document that is one block
    /// of code with all of the text.
    fn only_or_code(doc: &Document) -> Option<&Block> {
        if let [
            Block {
                kind: BlockKind::Code { .. },
                source,
                ..
            },
        ] = &doc.blocks[..]
        {
            assert_eq!(
                &doc.text.text()[..source.end.offset],
                doc.text.text().trim_end()
            );
            assert_eq!(source.start.offset, 0);
            return None;
        }
        Some(only(doc))
    }

    /// An address and a title can go over lines too.
    #[test]
    fn a_mark_within_an_address_and_a_title_is_what_is_written() {
        let doc = doc(&behind(&["[a](", ">u \"t", ">v\")"]));
        let link = only(&doc).spans[0].link.as_ref().expect("a link");
        assert_eq!(link.target, ">u");
        assert_eq!(link.title.as_deref(), Some("t\n>v"));
    }

    /// The characters of a mark mean to the markup after them what they are.
    #[test]
    fn emphasis_is_as_behind_the_mark_itself() {
        let doc = doc(&behind(&[">_a_ b"]));
        let kinds: Vec<_> = only(&doc).spans.iter().map(|span| span.kind).collect();
        assert_eq!(kinds, [SpanKind::Text, SpanKind::Emphasis, SpanKind::Text]);
    }
}

/// A piece of a line with the word `W`, how it is shown, and the TeX of the
/// formula that it is.
const PIECES: [(&str, &str, bool); 9] = [
    ("W", "W", false),
    ("*W*", "W", false),
    ("`W`", "W", false),
    ("$W_1$", "$W_1$", true),
    ("$`W`$", "$`W`$", true),
    (r"\\|W", r"\|W", false),
    ("[W](u)", "W", false),
    ("\\>W", ">W", false),
    ("[^\u{a0}k]W", "[^\u{a0}k]W", false),
];

/// Lines of pieces behind marks: what is written, what is shown, and the
/// formulas in it.
fn lines() -> impl Strategy<Value = (String, String, Vec<String>)> {
    let mark = prop::sample::select(&["", ">", "> ", "- ", "+ ", "1. ", "> - "][..]);
    let line = (mark, prop::collection::vec(0..PIECES.len(), 1..5));
    (any::<bool>(), prop::collection::vec(line, 1..6)).prop_map(|(noted, lines)| {
        let (mut md, mut shown, mut tex) = (String::new(), Vec::new(), Vec::new());
        if noted {
            md += "[^\u{a0}k]: note\n\n";
        }
        let mut words = 0;
        for (mark, pieces) in lines {
            let (mut written, mut read) = (format!("{}{mark}t", deep()), format!("{mark}t"));
            for piece in pieces {
                words += 1;
                let (from, to, is_formula) = PIECES[piece];
                let word = format!("w{words}w");
                let from = from.replace('W', &word);
                written += &format!(" {from} t");
                read += &format!(" {} t", to.replace('W', &word));
                if is_formula {
                    tex.push(from.trim_matches(['$', '`']).to_string());
                }
            }
            md += &(written + "\n");
            shown.push(read);
        }
        (md, shown.join("\n"), tex)
    })
}

proptest! {
    /// With all kinds of markup behind the marks, every word is shown once, at
    /// its place, and every formula is found.
    #[test]
    fn markup_behind_the_marks_is_read_and_placed((md, shown, tex) in lines()) {
        let doc = doc(&md);
        let at = md.find(&deep()).unwrap() + MARKS;
        let (names, block) = around(&doc, at);
        prop_assert_eq!(names, "q".repeat(MARKS));
        prop_assert_eq!(text(&block.spans), shown);
        let found = found(&doc.blocks);
        let found_tex: Vec<_> = found.iter().map(|f| f.tex.clone()).collect();
        prop_assert_eq!(&found_tex, &tex);
        let mut spans = Vec::new();
        all_spans(&block.spans, &mut spans);
        for i in 1.. {
            let word = format!("w{i}w");
            let Some(at) = md.find(&word) else { break };
            let has = |span: &&&Span| span.text.contains(&word);
            let own: Vec<_> = spans.iter().filter(has).collect();
            prop_assert_eq!(own.len(), 1, "{} in {:?}", word, md);
            let place = own[0].source.start.offset..own[0].source.end.offset;
            prop_assert!(place.contains(&at) && place.contains(&(at + word.len() - 1)));
        }
        if tex.is_empty() && !md.contains('|') {
            let range = (block.source.start.offset, block.source.end.offset);
            verify_ranges(&doc, &block.spans, range).map_err(TestCaseError::fail)?;
        }
    }
}
