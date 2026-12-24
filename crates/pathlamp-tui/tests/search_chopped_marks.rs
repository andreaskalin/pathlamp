//! Guard (release 2, marks-of-a-chopped-long-line): with wrapping off, the
//! cells highlighted on the screen are those of the full list of matches,
//! at any sideways scroll: tabs, wide characters, matches that begin left
//! of the screen or end right of it, several long lines, a line laid out in
//! pieces, and in markdown a table with its first column kept in place, a
//! code block that does not wrap, and markup that renders nothing.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::mpsc;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use proptest::prelude::*;
use serde_json::{Value, json};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.unwrap_or_else(|e| panic!("{method}: {e:?}"));
        }
    }
}

/// A viewer on a file with `source`, wrapping off, and the directory the
/// file is in.
fn viewer(name: &str, source: &str, size: Size) -> (EventLoop, tempfile::TempDir) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-search-chopped-marks-")
        .tempdir()
        .unwrap();
    let path = tmp.path().join(name);
    std::fs::write(&path, source).unwrap();
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
    ok(
        &mut view,
        "config.set",
        json!({ "name": "view.wrap", "value": false }),
    );
    view.draw().unwrap();
    (view, tmp)
}

/// Searches for `pattern`, which matches somewhere, in `view`, and returns
/// the matches of the full list, asked of another session on the same file.
fn search(view: &mut EventLoop, dir: &tempfile::TempDir, pattern: &str) -> Vec<Range<usize>> {
    ok(view, "prompt.open", json!({ "kind": "search" }));
    let params = json!({ "action": "insert", "text": pattern });
    ok(view, "prompt.edit", params);
    ok(view, "prompt.accept", json!({}));

    full_list(dir, pattern)
}

/// Every match of `pattern` in the file of `dir`.
fn full_list(dir: &tempfile::TempDir, pattern: &str) -> Vec<Range<usize>> {
    let path = std::fs::read_dir(dir.path())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let mut session = Session::new();
    session
        .dispatch("doc.open", json!({ "path": path }))
        .unwrap();
    let params = json!({ "pattern": pattern, "mode": "regex" });
    session.dispatch("search.start", params).unwrap();
    let found = session.dispatch("search.matches", json!({})).unwrap();
    let offset = |m: &Value, end: &str| {
        usize::try_from(m["range"][end]["offset"].as_u64().unwrap()).unwrap()
    };
    found["matches"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| offset(m, "start")..offset(m, "end"))
        .collect()
}

fn hscroll(view: &mut EventLoop, offset: usize) -> usize {
    let at = ok(view, "view.hscroll", json!({ "offset": offset }));
    usize::try_from(at["offset"].as_u64().unwrap()).unwrap()
}

fn reversed(view: &EventLoop, x: usize, y: usize) -> bool {
    let (x, y) = (u16::try_from(x).unwrap(), u16::try_from(y).unwrap());
    view.front_end().style_at(x, y).unwrap().reverse
}

fn rows(view: &mut EventLoop) -> Vec<String> {
    view.draw().unwrap();
    let screen = ok(view, "view.render", json!({}));
    serde_json::from_value(screen["lines"].clone()).unwrap()
}

// Plain text: every cell is compared, those of tabs, spaces and halves of
// wide characters too.

/// The most bytes of a row of a long line (`pathlamp_layout::PIECE_BYTES`),
/// for a line of ASCII.
const PIECE: usize = 16 * 1024;

fn wide(c: char) -> bool {
    ('\u{4e00}'..='\u{9fff}').contains(&c)
}

/// The display columns of each row of `source`: for each column the offset
/// of the character that covers it, and what it draws there.
fn columns(source: &str) -> Vec<Vec<(usize, &str)>> {
    let mut all = Vec::new();
    let mut start = 0;
    for line in source.split_terminator('\n') {
        let mut row = Vec::new();
        for (at, c) in line.char_indices() {
            if at > 0 && at % PIECE == 0 {
                assert!(line.is_ascii(), "the premise of the model");
                all.push(std::mem::take(&mut row));
            }
            let offset = start + at;
            let drawn = &source[offset..offset + c.len_utf8()];
            if c == '\t' {
                for _ in row.len()..(row.len() / 4 + 1) * 4 {
                    row.push((offset, " "));
                }
            } else if wide(c) {
                row.push((offset, drawn));
                row.push((offset, ""));
            } else {
                row.push((offset, drawn));
            }
        }
        all.push(row);
        start += line.len() + 1;
    }
    all
}

/// Each cell of the rows of `source` on the screen is highlighted when the
/// character it shows is in one of `matches`, and not else; a half of a
/// wide character cut by an edge is blank and likewise. Returns how many
/// cells are highlighted.
fn assert_cells(
    view: &mut EventLoop,
    source: &str,
    matches: &[Range<usize>],
    offset: usize,
    width: usize,
) -> usize {
    let screen = rows(view);
    let model = columns(source);
    let (mut wrong, mut marked) = (Vec::new(), 0);
    // The breadcrumbs bar is row 0.
    for y in 1..=model.len() {
        let row = &model[y - 1];
        // A row that fits is not scrolled.
        let from = if row.len() > width { offset } else { 0 };
        let cells = || (0..width).map(|x| row.get(from + x));
        // What the model says the row shows, the premise of the rest.
        let text: String = cells()
            .enumerate()
            .map(|(x, cell)| match cell {
                None => " ",
                // The second half of a wide character, cut at the left.
                Some((_, "")) if x == 0 => " ",
                // The first half, cut at the right.
                Some((_, drawn)) if x + 1 == width && drawn.chars().any(wide) => " ",
                Some((_, drawn)) => drawn,
            })
            .collect();
        assert_eq!(
            screen[y].trim_end(),
            text.trim_end(),
            "row {y} at {offset}, the premise"
        );
        for (x, cell) in cells().enumerate() {
            let wanted = cell.is_some_and(|(at, _)| matches.iter().any(|m| m.contains(at)));
            let shown = reversed(view, x, y);
            marked += usize::from(shown);
            if shown != wanted {
                wrong.push((x, y, shown));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "at {offset}, (x, y, highlighted): {wrong:?}\n{}",
        screen.join("\n")
    );
    marked
}

/// A screen of 30 columns with room for eight lines, and the message line.
const SIZE: Size = Size {
    width: 30,
    height: 14,
};

const PATTERNS: [&str; 10] = [
    ".",
    "..",
    r"\S+",
    // Longer than the screen is wide.
    ".{40}",
    "a.*z",
    r"\t",
    "中|e中?",
    "^..",
    "..$",
    "[a-z] [a-z]",
];

fn text_line() -> impl Strategy<Value = String> {
    let part = prop_oneof![
        8 => "[a-z]{1,9}",
        3 => Just(" ".to_owned()),
        2 => Just("\t".to_owned()),
        2 => "[中文字]{1,4}",
    ];
    let parts = prop_oneof![3 => 0usize..6, 2 => 15usize..40];
    parts.prop_flat_map(move |n| {
        prop::collection::vec(part.clone(), n).prop_map(|parts| parts.concat())
    })
}

/// The guard is not passed by a screen that shows nothing: tabs, wide
/// characters cut by both edges, and matches that go on past them.
#[test]
fn the_cells_of_tabs_and_wide_characters_scrolled_sideways_are_highlighted() {
    let source = format!(
        "{}\n{}\nshort\n",
        "ab\t中文cd ".repeat(12),
        "x中".repeat(40)
    );
    let (mut view, dir) = viewer("f.txt", &source, SIZE);
    let matches = search(&mut view, &dir, ".");

    for offset in 0..16 {
        assert_eq!(hscroll(&mut view, offset), offset);
        let marked = assert_cells(&mut view, &source, &matches, offset, 30);
        assert!(marked >= 60, "{marked} at {offset}");
    }
    // The whole of the long line is one match: it begins left of the screen
    // and ends right of it.
    let matches = search(&mut view, &dir, "^a.*d ");
    assert_eq!(hscroll(&mut view, 40), 40);
    assert_eq!(assert_cells(&mut view, &source, &matches, 40, 30), 30);
}

/// A line of more than 16 KiB is a row for each 16 KiB: matches that span
/// two rows, and the rows' ends.
#[test]
fn the_cells_of_a_line_in_pieces_are_highlighted() {
    let line: String = (0..7_000).map(|i| format!("{i:06} ")).collect();
    let source = format!("{line}\nafter the long line\n");
    let (mut view, dir) = viewer("f.txt", &source, SIZE);
    for pattern in [".", "[0-9]{6}", "(?:[0-9 ]{7}){300}", "1[0-9]+"] {
        let matches = search(&mut view, &dir, pattern);
        let mut marked = 0;
        for offset in [0, 17, 8_192, PIECE - 30, PIECE - 10] {
            let at = hscroll(&mut view, offset);
            assert!(at <= offset);
            marked += assert_cells(&mut view, &source, &matches, at, 30);
        }
        assert!(marked > 20, "{pattern}: {marked}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_highlighted_cells_of_chopped_lines_are_those_of_the_full_list(
        lines in prop::collection::vec(text_line(), 1..9),
        searches in prop::collection::vec(
            (0..PATTERNS.len(), prop::collection::vec(0usize..250, 1..5)),
            1..5,
        ),
    ) {
        let source: String = lines.iter().map(|line| format!("{line}\n")).collect();
        let (mut view, dir) = viewer("f.txt", &source, SIZE);
        for (pattern, offsets) in searches {
            // A prompt with no match is not accepted.
            if full_list(&dir, PATTERNS[pattern]).is_empty() {
                continue;
            }
            let matches = search(&mut view, &dir, PATTERNS[pattern]);
            for offset in offsets {
                let at = hscroll(&mut view, offset);
                assert_cells(&mut view, &source, &matches, at, 30);
            }
        }
    }
}

// Markdown: every letter of the document is another one, so a cell says
// which place in the text it shows.

/// A table too wide for the screen, a code block and paragraphs, with
/// markup that renders nothing.
fn markdown() -> String {
    let mut letters = [
        'Ā'..='ſ',
        'α'..='ω',
        'а'..='џ',
        'Ҋ'..='ӿ',
        '\u{1e00}'..='\u{1e95}',
        '\u{1ea0}'..='\u{1ef9}',
    ]
    .into_iter()
    .flatten();
    let mut word = |n: usize| {
        let word: String = letters.by_ref().take(n).collect();
        assert_eq!(word.chars().count(), n, "letters for all");
        word
    };
    let mut table = String::new();
    for row in 0..4 {
        table.push('|');
        for column in 0..5 {
            let cell = match column {
                2 => format!("**{}** {}", word(5), word(6)),
                3 => format!("[{}](x) `{}`", word(6), word(4)),
                _ => word(12),
            };
            table.push_str(&format!(" {cell} |"));
        }
        table.push('\n');
        if row == 0 {
            table.push_str("|---|---|---|---|---|\n");
        }
    }
    let code: String = (0..3)
        .map(|_| format!("{} {} {}\n", word(24), word(24), word(24)))
        .collect();
    let text = format!("{} **{}** [{}](x) `{}`", word(5), word(4), word(4), word(3));
    format!("{table}\n```\n{code}```\n\n{text}\n")
}

/// The line of `source` the code block's text starts on.
fn first_code_line(source: &str) -> usize {
    source.lines().position(|line| line == "```").unwrap() + 2
}

/// A viewer on [`markdown`] with the code block chopped.
fn markdown_viewer(source: &str) -> (EventLoop, tempfile::TempDir) {
    let size = Size {
        width: 40,
        height: 20,
    };
    let (mut view, dir) = viewer("f.md", source, size);
    ok(
        &mut view,
        "view.cursor",
        json!({ "line": first_code_line(source) }),
    );
    ok(&mut view, "view.column", json!({ "enabled": false }));
    let wrap = ok(&mut view, "view.wrap", json!({ "enabled": false }));
    assert_eq!(wrap["kind"], "code", "the premise");
    (view, dir)
}

/// Each letter on the screen is highlighted when it is in one of `matches`,
/// and not else; a wide cell's letters are one column wide here. Returns how
/// many are highlighted, and the rows.
fn assert_letters(
    view: &mut EventLoop,
    source: &str,
    matches: &[Range<usize>],
) -> (usize, Vec<String>) {
    let screen = rows(view);
    let offsets: HashMap<char, usize> = source
        .char_indices()
        .filter(|(_, c)| !c.is_ascii())
        .map(|(at, c)| (c, at))
        .collect();
    let (mut wrong, mut marked) = (Vec::new(), 0);
    for (y, row) in screen.iter().enumerate().take(screen.len() - 1).skip(1) {
        for (x, letter) in row.chars().enumerate() {
            let Some(at) = offsets.get(&letter) else {
                continue;
            };
            let wanted = matches.iter().any(|m| m.contains(at));
            let shown = reversed(view, x, y);
            marked += usize::from(shown);
            if shown != wanted {
                wrong.push((x, y, letter, shown));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "(x, y, letter, highlighted): {wrong:?}\n{}",
        screen.join("\n")
    );
    (marked, screen)
}

/// The premise of the markdown guard: the table keeps its first column, the
/// code block is chopped, and both scroll; and markup alone marks nothing.
#[test]
fn a_table_and_a_code_block_scrolled_sideways_are_highlighted() {
    let source = markdown();
    let (mut view, dir) = markdown_viewer(&source);
    let matches = search(&mut view, &dir, ".");

    assert_eq!(hscroll(&mut view, 0), 0);
    let (marked, before) = assert_letters(&mut view, &source, &matches);
    assert!(marked > 60, "{marked}");
    assert_eq!(hscroll(&mut view, 30), 30);
    let (marked, after) = assert_letters(&mut view, &source, &matches);
    assert!(marked > 60, "{marked}");
    // The first column of the table has not moved, the rest has.
    let first: String = before[1].chars().take(14).collect();
    assert!(after[1].starts_with(&first), "{before:?}\n{after:?}");
    assert_ne!(after[1], before[1]);

    // What only markup matches is on no cell.
    for pattern in [r"\*\*", r"\]\(x\)"] {
        let matches = search(&mut view, &dir, pattern);
        assert!(!matches.is_empty(), "the premise");
        for offset in [0, 25, 60] {
            hscroll(&mut view, offset);
            view.draw().unwrap();
            let marked = (1..19)
                .flat_map(|y| (0..40).map(move |x| (x, y)))
                .filter(|&(x, y)| reversed(&view, x, y))
                .count();
            assert_eq!(marked, 0, "{pattern} at {offset}");
        }
    }
}

const LETTERS: [&str; 7] = [
    ".",
    "..",
    r"\S \S",
    "[α-ω]{2,}|[ā-ď]",
    ".{50}",
    r"\*\*[^*]+\*\*",
    "`[^`]*`",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    #[test]
    fn the_highlighted_letters_of_markdown_are_those_of_the_full_list(
        searches in prop::collection::vec(
            (0..LETTERS.len(), prop::collection::vec(0usize..120, 1..5)),
            1..5,
        ),
    ) {
        let source = markdown();
        let (mut view, dir) = markdown_viewer(&source);
        for (pattern, offsets) in searches {
            let matches = search(&mut view, &dir, LETTERS[pattern]);
            for offset in offsets {
                hscroll(&mut view, offset);
                assert_letters(&mut view, &source, &matches);
            }
        }
    }
}
