//! Whatever the source is, there is no panic, no unsafe character and no
//! row over the width.

mod common;

use common::{DIAGRAMS, check};
use pathlamp_draw::Glyphs;
use proptest::prelude::*;
use proptest::strategy::ValueTree;
use proptest::test_runner::{Config, TestRunner};

/// Pieces that mean something to a mermaid reader, or to a terminal.
const PIECES: &[&str] = &[
    " ",
    "\n",
    "\t",
    "\r",
    "\"",
    "'",
    "`",
    "[",
    "]",
    "(",
    ")",
    "{",
    "}",
    "|",
    "<",
    ">",
    "/",
    "\\",
    "-",
    "--",
    "-->",
    "->>",
    "-.->",
    "==>",
    "<|--",
    "||--o{",
    ":",
    ";",
    ":::",
    ",",
    "#",
    "&",
    "%%",
    "%%{",
    "}%%",
    "---\n",
    "@{",
    "~",
    "*",
    "<br>",
    "<b>",
    "#27;",
    "#8238;",
    "&lt;",
    "end",
    "subgraph",
    "class",
    "style",
    "click",
    "note",
    "loop",
    "state",
    "section",
    "direction TB",
    "0",
    "99999999999",
    "2026-03-02",
    "å",
    "日本",
    "🎉",
    "\u{200d}",
    "\u{301}",
    "\u{1b}",
    "\u{9b}",
    "\u{202e}",
    "\u{0}",
];

const HEADERS: &[&str] = &[
    "flowchart LR\n",
    "graph TD\n",
    "sequenceDiagram\n",
    "classDiagram\n",
    "stateDiagram-v2\n",
    "erDiagram\n",
    "gantt\n",
    "gitGraph\n",
    "timeline\n",
    "block-beta\n",
    "architecture-beta\n",
    "pie\n",
];

#[derive(Debug, Clone)]
enum Edit {
    Delete {
        line: prop::sample::Index,
    },
    Repeat {
        line: prop::sample::Index,
        times: usize,
    },
    Take {
        from: prop::sample::Index,
        line: prop::sample::Index,
        to: prop::sample::Index,
    },
    Insert {
        at: prop::sample::Index,
        piece: &'static str,
    },
    Cut {
        at: prop::sample::Index,
        count: usize,
    },
}

fn edit() -> impl Strategy<Value = Edit> {
    let index = any::<prop::sample::Index>;
    prop_oneof![
        index().prop_map(|line| Edit::Delete { line }),
        (index(), 1..6usize).prop_map(|(line, times)| Edit::Repeat { line, times }),
        (index(), index(), index()).prop_map(|(from, line, to)| Edit::Take { from, line, to }),
        (index(), prop::sample::select(PIECES)).prop_map(|(at, piece)| Edit::Insert { at, piece }),
        (index(), 1..5usize).prop_map(|(at, count)| Edit::Cut { at, count }),
    ]
}

fn apply(source: &str, edit: &Edit) -> String {
    let mut lines: Vec<&str> = source.split_inclusive('\n').collect();
    match edit {
        Edit::Delete { line } if !lines.is_empty() => {
            lines.remove(line.index(lines.len()));
        }
        Edit::Repeat { line, times } if !lines.is_empty() => {
            let at = line.index(lines.len());
            let line = lines[at];
            lines.splice(at..at, std::iter::repeat_n(line, *times));
        }
        Edit::Take { from, line, to } => {
            let other: Vec<&str> = from.get(&DIAGRAMS).1.split_inclusive('\n').collect();
            lines.insert(to.index(lines.len() + 1), line.get(&other));
        }
        Edit::Insert { at, piece } => {
            let mut chars: Vec<char> = source.chars().collect();
            let at = at.index(chars.len() + 1);
            chars.splice(at..at, piece.chars());
            return chars.into_iter().collect();
        }
        Edit::Cut { at, count } => {
            let chars: Vec<char> = source.chars().collect();
            let at = at.index(chars.len() + 1);
            let kept = chars.iter().take(at).chain(chars.iter().skip(at + count));
            return kept.collect();
        }
        Edit::Delete { .. } | Edit::Repeat { .. } => {}
    }
    lines.concat()
}

/// A real diagram with a few changes.
fn edited() -> impl Strategy<Value = String> {
    let diagram = prop::sample::select(&DIAGRAMS[..]);
    (diagram, prop::collection::vec(edit(), 1..5)).prop_map(|((_, source), edits)| {
        edits
            .iter()
            .fold(source.to_owned(), |text, edit| apply(&text, edit))
    })
}

fn pieces() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        3 => prop::sample::select(PIECES).prop_map(str::to_owned),
        1 => "[a-c]{1,3}",
    ];
    (
        prop::sample::select(HEADERS),
        prop::collection::vec(piece, 0..40),
    )
        .prop_map(|(header, pieces)| format!("{header}{}", pieces.concat()))
}

fn glyphs() -> impl Strategy<Value = Glyphs> {
    prop_oneof![Just(Glyphs::Unicode), Just(Glyphs::Ascii)]
}

/// Whether nothing but ASCII can be in a label of `source`: no entity, no
/// icon and no stereotype, whose marks are the label's.
fn has_ascii_labels(source: &str) -> bool {
    source.is_ascii() && !["#", "&", ":fa-", "<<"].iter().any(|s| source.contains(s))
}

fn holds(source: &str, width: usize, glyphs: Glyphs) -> Result<(), TestCaseError> {
    let answer = check(source, width, glyphs).map_err(TestCaseError::fail)?;
    if let Ok(drawing) = answer
        && glyphs == Glyphs::Ascii
        && has_ascii_labels(source)
    {
        for run in drawing.rows.iter().flatten() {
            prop_assert!(run.text.is_ascii(), "{:?}", run);
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn arbitrary_text_gives_an_answer(
        text in any::<String>(),
        header in prop::option::of(prop::sample::select(HEADERS)),
        width in 0usize..200,
        glyphs in glyphs(),
    ) {
        holds(&format!("{}{text}", header.unwrap_or("")), width, glyphs)?;
    }

    #[test]
    fn a_header_and_pieces_of_mermaid_give_an_answer(
        source in pieces(),
        width in 0usize..200,
        glyphs in glyphs(),
    ) {
        holds(&source, width, glyphs)?;
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn a_changed_diagram_gives_an_answer(
        source in edited(),
        width in 0usize..120,
        glyphs in glyphs(),
    ) {
        holds(&source, width, glyphs)?;
    }
}

/// The changes are small enough that many a changed diagram is still one,
/// or the property above would look at errors only.
#[test]
fn many_a_changed_diagram_is_still_drawn() {
    let mut runner = TestRunner::new_with_rng(
        Config::default(),
        proptest::test_runner::TestRng::deterministic_rng(
            proptest::test_runner::RngAlgorithm::ChaCha,
        ),
    );
    let drawn = (0..40)
        .filter(|_| {
            let source = edited().new_tree(&mut runner).unwrap().current();
            pathlamp_draw::mermaid_text(&source, 120, Glyphs::Unicode).is_ok()
        })
        .count();
    assert!(drawn >= 10, "{drawn} of 40");
}
