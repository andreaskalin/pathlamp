//! How many blocks a line can put around its text, and what is made of the
//! rest of its marks.
//!
//! comrak 1.4 takes any number of marks on a line, and layout draws all the
//! blocks around a line before it, so a line of 100 kB of `> - ` was a
//! gigabyte; and the model drops what is deeper than `MAX_DEPTH`, text and
//! all. So the marks past a limit are not marks of blocks.
//!
//! # The rule
//!
//! Each line is looked at by itself, from its start (on the first line after
//! a byte order mark; in front matter there are no marks). At each step:
//!
//! 1. Spaces and tabs are passed over. They are the *indent*; its width is
//!    in columns, a tab leading to the next multiple of four columns of the
//!    line.
//! 2. If the rest of the line is a thematic break (three or more of one of
//!    `-`, `*` and `_`, with nothing but spaces and tabs between and after
//!    them), it has no more marks. (So `- - - -` of any length is a rule, as
//!    it is now.)
//! 3. A *mark* is `>`; or `-`, `+`, `*`, or one to nine digits with `.` or
//!    `)`, before a space, a tab or the end of the line; or `[^label]:`, whose
//!    label is not empty and has no `]`, space, tab or NUL. Anything else ends
//!    the marks of the line.
//! 4. There are two counts. The line has at most [`MARKS`] marks, whatever
//!    the indent before them. And it has at most [`LEVELS`] levels: a mark is
//!    one, and its indent one for each two whole columns (no list item takes
//!    fewer, so that no line leads into more blocks than its count). The first
//!    mark with which either count is over is text, and so is everything after
//!    it on the line.
//! 5. Some of the blanks after a mark are its own and no indent: one column
//!    after `>`; after a list mark all of them when they are one to four
//!    columns with text after them, else one column; all of them after a
//!    `[^label]:`.
//!
//! What is made text is read as a line of text there is: it goes on with an
//! open paragraph or starts one, and what is in it is inline markup.
//! Nothing else of the document is read differently. The same marks where
//! they are no marks of blocks now (in a code block, in HTML, in a line that
//! goes on with a paragraph or a code span) are shown as they are
//! written (`nesting_below_limit.rs`), and so are they beside formulas, labels
//! and escaped bars (`nesting_other_readings.rs`). Not asked for: a link
//! definition whose destination is on such a line of its own may stop being
//! one.
//!
//! # Why two limits
//!
//! What costs is marks that are written on one line. A list that goes in by
//! its indent has lines as long as it is deep, so it may be deeper: 24 levels
//! by four columns or tabs, and 48 by two. A level of a list is two blocks, the list
//! and its item, so 48 levels are at most 96 blocks. That is below `MAX_DEPTH`, and
//! below the 100 blocks past which comrak takes no more marks of lists.
//! The 1 883 markdown files (10.8 MB) of the crates in
//! the cargo registry of the machine this was written on have at most 6 marks
//! on a line, 11 in comrak's own tests.

mod nesting_common;

use nesting_common::{LEVELS, MARKS, around, around_word, doc, source, start_of, text};
use pathlamp_model::{Block, BlockKind};

/// The text of `md` from the byte `at` to its end is one paragraph in the
/// blocks `names`.
#[track_caller]
fn assert_text_from(md: &str, at: usize, names: &str) {
    let doc = doc(md);
    let rest = md[at..].trim_end();
    let (found, block) = around(&doc, at);
    let start = start_of(md);
    assert_eq!(found, names, "the blocks of {start:?}...");
    assert_eq!(block.kind, BlockKind::Paragraph, "in {start:?}...");
    assert_eq!(source(&doc, block), rest, "the source in {start:?}...");
    assert_eq!(text(&block.spans), rest, "the text in {start:?}...");
}

/// The first `count` letters of `names` over and over.
fn cycle(names: &str, count: usize) -> String {
    names.chars().cycle().take(count).collect()
}

/// The byte at which the mark number `mark`, from 0, of `unit` over and over
/// starts; it has `each` marks, with blanks after all but the last at least.
fn nth_mark(unit: &str, each: usize, mark: usize) -> usize {
    let mut starts = vec![0];
    let mut blank = false;
    for (at, c) in unit.char_indices() {
        if blank && !c.is_whitespace() {
            starts.push(at);
        }
        blank = c.is_whitespace();
    }
    assert_eq!(starts.len(), each, "the marks of {unit:?}");
    mark / each * unit.len() + starts[mark % each]
}

/// `unit` over and over makes `names` over and over up to the limit of marks,
/// and the rest of its marks are text.
#[track_caller]
fn assert_cut(unit: &str, names: &str) {
    let each = names.len();
    let at = nth_mark(unit, each, MARKS);
    for times in [MARKS / each + 1, 40, 1_000] {
        let md = format!("{}a\n", unit.repeat(times));
        assert_text_from(&md, at, &cycle(names, MARKS));
    }
}

/// `lines` that are a list with a level more on each, and a blank line after
/// each of them.
fn levels(count: usize, indent: &str, mark: &str) -> String {
    (0..count)
        .map(|i| format!("{}{mark}w{i}.\n\n", indent.repeat(i)))
        .collect()
}

mod marks {
    use super::*;

    #[test]
    fn the_marks_past_the_limit_are_text() {
        for (unit, name) in [
            (">", "q"),
            ("> ", "q"),
            ("- ", "i"),
            ("+ ", "i"),
            ("* ", "i"),
            ("1. ", "i"),
            ("2) ", "i"),
            ("123456789. ", "i"),
            ("[^a]: ", "f"),
            ("[^é]:", "f"),
        ] {
            assert_cut(unit, name);
        }
    }

    #[test]
    fn mixed_marks_count_one_each() {
        assert_cut("> - ", "qi");
        assert_cut("- > ", "iq");
        assert_cut("> - 1. ", "qii");
        assert_cut("* - + ", "iii");
        assert_cut("> [^a]: ", "qf");
        assert_cut("> - [^a]: 1) + ", "qifii");
        let md = format!("- {}a\n", ">".repeat(40));
        assert_text_from(&md, 1 + MARKS, &format!("i{}", "q".repeat(MARKS - 1)));
        let md = format!("{}- 1. a\n", ">".repeat(MARKS - 1));
        assert_text_from(&md, MARKS + 1, &format!("{}i", "q".repeat(MARKS - 1)));
    }

    /// Each kind of mark is text as the first past the limit, whatever kind the
    /// others are.
    #[test]
    fn any_mark_is_the_first_past_the_limit() {
        for before in [">", "> ", "- ", "> - "] {
            let count = before.matches(['>', '-']).count();
            let marks = before.repeat(MARKS / count);
            let names = cycle(
                if count == 2 {
                    "qi"
                } else if before == "- " {
                    "i"
                } else {
                    "q"
                },
                MARKS,
            );
            for mark in [
                "> ", ">", "- ", "-\t", "+ ", "* ", "1. ", "7) ", "12. ", "[^b]: ", "[^b]:",
            ] {
                let md = format!("{marks}{mark}a\n");
                assert_text_from(&md, marks.len(), &names);
            }
            // At the end of its line.
            for mark in [">", "+", "*", "3.", "4)", "[^b]:"] {
                let md = format!("{marks}{mark}\n");
                assert_text_from(&md, marks.len(), &names);
            }
        }
    }

    /// One less than that is a block still.
    #[test]
    fn the_last_mark_within_the_limit_opens_a_block() {
        for (mark, name) in [
            (">", 'q'),
            ("- ", 'i'),
            ("+\t", 'i'),
            ("* ", 'i'),
            ("1. ", 'i'),
            ("[^b]: ", 'f'),
        ] {
            let md = format!("{}{mark}a\n", "> ".repeat(MARKS - 1));
            let names = format!("{}{name}", "q".repeat(MARKS - 1));
            assert_text_from(&md, md.len() - 2, &names);
        }
    }

    /// These are one mark each, however many columns are between them.
    #[test]
    fn indent_does_not_count_as_marks() {
        for unit in [">   ", ">\t", ">  ", " > ", "-\t", "-   ", "-    ", "1.  "] {
            let name = if unit.contains('>') { "q" } else { "i" };
            let md = format!("{}a\n", unit.repeat(MARKS + 4));
            let before = unit.len() - unit.trim_start().len();
            assert_text_from(&md, unit.len() * MARKS + before, &cycle(name, MARKS));
        }
        // Within a list that goes in by its indent.
        let list = levels(8, "    ", "- ");
        let deep = format!("{}{}", " ".repeat(30), "> ".repeat(MARKS));
        let md = format!("{list}{deep}> a\n");
        let names = format!("{}{}", "i".repeat(8), "q".repeat(MARKS));
        assert_text_from(&md, list.len() + deep.len(), &names);
    }

    #[test]
    fn a_line_of_marks_alone_ends_in_the_rest_of_them() {
        for times in [MARKS + 1, 100, 1_000] {
            let md = format!("{}\n", ">".repeat(times));
            assert_text_from(&md, MARKS, &"q".repeat(MARKS));
            let md = format!("{}+", "+ ".repeat(times - 1));
            assert_text_from(&md, 2 * MARKS, &"i".repeat(MARKS));
        }
    }

    #[test]
    fn a_second_line_goes_on_with_the_text() {
        let deep = ">".repeat(MARKS + 3);
        let doc = doc(&format!("{deep}a\n{deep}b\n\n# c\n"));
        let (names, block) = around(&doc, MARKS);
        assert_eq!(names, "q".repeat(MARKS));
        assert_eq!(text(&block.spans), ">>>a\n>>>b");
        assert_eq!(doc.blocks.len(), 2);
        assert_eq!(doc.blocks[1].kind, BlockKind::Heading { level: 1 });
    }

    /// What a mark would start behind the limit is text with it.
    #[test]
    fn no_other_block_starts_behind_the_rest_of_the_marks() {
        for rest in ["# a", "```", "| a |", "[!NOTE]", "    a", "---x"] {
            let md = format!("{}> {rest}\n", ">".repeat(MARKS));
            assert_text_from(&md, MARKS, &"q".repeat(MARKS));
        }
    }

    /// What is behind the rest of the marks is markup of text.
    #[test]
    fn what_is_behind_the_rest_of_the_marks_is_inline_markup() {
        let marks = ">".repeat(MARKS);
        for (mark, shown) in [
            (">", ">"),
            ("> ", "> "),
            ("- ", "- "),
            ("1. ", "1. "),
            ("[^b]: ", "[^b]: "),
        ] {
            let doc = doc(&format!("{marks}{mark}*a* `b`\n"));
            let (_, block) = around(&doc, MARKS);
            let classes: Vec<_> = block
                .spans
                .iter()
                .map(|span| text(std::slice::from_ref(span)))
                .collect();
            assert_eq!(classes, [shown, "a", " ", "b"], "{mark:?}");
        }
    }
}

mod levels {
    use super::*;

    /// The texts of the first paragraph of each level of a list.
    fn texts(doc: &pathlamp_model::Document) -> Vec<String> {
        let mut texts = Vec::new();
        let mut blocks: &[Block] = &doc.blocks;
        while let Some(list) = blocks.last() {
            let Some(item) = list.children.first() else {
                break;
            };
            texts.push(text(&item.children[0].spans));
            blocks = &item.children[1..];
        }
        texts
    }

    /// A list with a level more on each line. The first line that is over the
    /// limit goes on with the paragraph above it, and so do those under it.
    #[track_caller]
    fn assert_levels(indent: &str, mark: &str, most: usize) {
        let line = |i: usize| format!("{mark}w{i}.");
        for count in [most + 1, most + 9] {
            let md: String = (0..count)
                .map(|i| format!("{}{}\n", indent.repeat(i), line(i)))
                .collect();
            let mut expected: Vec<String> = (0..most).map(|i| format!("w{i}.")).collect();
            for i in most..count {
                expected[most - 1] += &format!("\n{}", line(i));
            }
            assert_eq!(texts(&doc(&md)), expected, "{indent:?} {mark:?} {count}");
        }
    }

    /// Before the 25th mark are 96 columns: 48 levels and itself.
    #[test]
    fn a_list_by_four_columns_or_tabs_has_24() {
        assert_levels("    ", "- ", 24);
        assert_levels("\t", "- ", 24);
        assert_levels("\t", "+ ", 24);
        assert_levels("\t", "1. ", 24);
        assert_levels("    ", "1. ", 24);
    }

    /// Before the 49th mark are 96 columns.
    #[test]
    fn a_list_by_two_columns_has_48() {
        assert_levels("  ", "- ", 48);
        assert_levels("  ", "+ ", 48);
    }

    /// Before the 32nd mark are 93 columns: 46 levels and itself. Before the
    /// next are 96.
    #[test]
    fn a_list_by_three_columns_has_32() {
        assert_levels("   ", "- ", 32);
        assert_levels("   ", "1. ", 32);
    }

    /// A list 17 levels deep by four columns, and a line in all of it whose
    /// indent is 33 levels: 15 marks more are within the limit.
    #[test]
    fn the_marks_and_the_indent_count_together() {
        for (indent, step, own) in [("    ", 66, " "), ("\t", 66, "\t")] {
            let list = levels(17, indent, "- ");
            let start = if own == " " {
                " ".repeat(step)
            } else {
                "\t".repeat(16) + "  "
            };
            for (unit, names) in [
                ("> ", "q"),
                (">", "q"),
                ("- ", "i"),
                ("1. ", "i"),
                ("> - ", "qi"),
                ("+ > ", "iq"),
            ] {
                let each = names.len();
                let room = LEVELS - step / 2;
                let at = list.len() + start.len() + nth_mark(unit, each, room);
                let md = format!("{list}{start}{}a\n", unit.repeat(MARKS));
                assert_text_from(
                    &md,
                    at,
                    &format!("{}{}", "i".repeat(17), cycle(names, room)),
                );
            }
        }
    }

    /// One mark less, and all of them open a block.
    #[test]
    fn a_line_at_the_limit_of_levels_is_whole() {
        let list = levels(17, "    ", "- ");
        let md = format!("{list}{}{}a\n", " ".repeat(66), "> ".repeat(LEVELS - 33));
        let names = format!("{}{}", "i".repeat(17), "q".repeat(LEVELS - 33));
        assert_text_from(&md, md.len() - 2, &names);
    }

    /// An odd column of indent is no level.
    #[test]
    fn a_single_column_does_not_count() {
        let list = levels(17, "    ", "- ");
        for (more, room) in [(1, 15), (2, 14), (3, 14)] {
            let start = format!("{list}{}", " ".repeat(66 + more));
            let md = format!("{start}{}a\n", "> ".repeat(MARKS));
            let names = format!("{}{}", "i".repeat(17), "q".repeat(room));
            assert_text_from(&md, start.len() + 2 * room, &names);
        }
    }

    /// Blanks between marks count for the levels as those before the first do.
    #[test]
    fn the_indent_between_marks_counts() {
        let list = levels(12, "    ", "- ");
        // The first mark is level 24. Each one after it is two levels more; but
        // the first tab leads one column on only, which is the mark's own.
        let start = format!("{list}{}", " ".repeat(46));
        for unit in [">   ", ">\t"] {
            let md = format!("{start}{}a\n", unit.repeat(MARKS));
            let names = format!("{}{}", "i".repeat(12), "q".repeat(13));
            assert_text_from(&md, start.len() + 13 * unit.len(), &names);
        }
    }

    /// 32 levels of a list by two columns and 16 marks in it are 48 levels, and 96
    /// blocks if those are items too. No text of them is lost.
    #[test]
    fn the_text_at_the_limit_is_shown_in_all_its_blocks() {
        let start = levels(32, "  ", "- ") + &"  ".repeat(32);
        for (unit, name) in [("> ", "q"), ("- ", "i"), ("[^b]: ", "f"), ("> - ", "qi")] {
            let marks = unit.repeat(MARKS / name.len());
            let md = format!("{start}{marks}deep\n\nafter\n");
            let doc = doc(&md);
            let (names, block) = around_word(&doc, "deep");
            let own = cycle(name, MARKS);
            assert_eq!(names, format!("{}{own}", "i".repeat(32)), "{unit:?}");
            assert_eq!(text(&block.spans), "deep", "{unit:?}");
        }
    }
}

mod places {
    use super::*;

    const ENDS: [&str; 3] = ["\n", "\r\n", "\r"];

    #[test]
    fn a_line_is_cut_wherever_it_is_and_however_it_ends() {
        for start in [
            "",
            "\u{feff}",
            "---\nt: v\n---\n",
            "\u{feff}---\nt: v\n---\n",
            "before\n\n",
        ] {
            for end in ENDS {
                for (unit, name) in [
                    (">", "q"),
                    ("> ", "q"),
                    ("- ", "i"),
                    ("+\t", "i"),
                    ("> - ", "qi"),
                ] {
                    let marks = unit.repeat(MARKS / name.len());
                    let md = format!("{start}{marks}{unit}a{end}{end}after{end}");
                    let doc = doc(&md);
                    let at = start.len() + marks.len();
                    let (names, block) = around(&doc, at);
                    assert_eq!(names, cycle(name, MARKS), "{md:?}");
                    assert_eq!(source(&doc, block), format!("{unit}a"), "{md:?}");
                    assert_eq!(text(&block.spans), format!("{unit}a"), "{md:?}");
                    assert_eq!(doc.front_matter.is_some(), start.contains("---"), "{md:?}");
                    assert_eq!(text(&around_word(&doc, "after").1.spans), "after");
                }
            }
        }
    }

    /// The columns of a tab are counted from after the byte order mark.
    #[test]
    fn a_byte_order_mark_has_no_width() {
        let list = |start: &str| format!("{start}{}\t> {}a\n", ">".repeat(3), "> ".repeat(MARKS));
        let md = list("");
        let at = nesting_common::past(md.trim_end()).unwrap();
        assert_text_from(&md, at, &"q".repeat(MARKS));
        assert_text_from(&list("\u{feff}"), at + 3, &"q".repeat(MARKS));
    }

    #[test]
    fn every_line_is_counted_by_itself() {
        for end in ENDS {
            let deep = ">".repeat(MARKS + 2);
            let md = format!(
                "a{end}{end}{deep}b{end}{deep}c{end}{end}{}d{end}",
                ">".repeat(MARKS)
            );
            let doc = doc(&md);
            let (names, block) = around_word(&doc, "b");
            assert_eq!(names, "q".repeat(MARKS), "{end:?}");
            assert_eq!(text(&block.spans), ">>b\n>>c", "{end:?}");
            let (names, block) = around_word(&doc, "d");
            assert_eq!((names.len(), text(&block.spans)), (MARKS, "d".to_string()));
        }
    }

    /// Marks in front matter are its own text, and the lines after it are
    /// counted from their own start.
    #[test]
    fn front_matter_has_no_marks() {
        let matter = format!("---\n{}x\n---", "> - ".repeat(40));
        let md = format!("{matter}\n{}a\n", ">".repeat(MARKS + 1));
        let doc = doc(&md);
        let range = doc.front_matter.expect("front matter");
        assert_eq!(&md[range.start.offset..range.end.offset], matter);
        assert_text_from(&md, matter.len() + 1 + MARKS, &"q".repeat(MARKS));
    }

    /// The last line of a file with no line ending.
    #[test]
    fn a_last_line_without_an_ending_is_cut_too() {
        for unit in [">", "> ", "- ", "1. "] {
            let md = format!("before\n\n{}a", unit.repeat(MARKS + 1));
            let name = if unit.starts_with('>') { "q" } else { "i" };
            assert_text_from(&md, 8 + unit.len() * MARKS, &cycle(name, MARKS));
        }
    }
}
