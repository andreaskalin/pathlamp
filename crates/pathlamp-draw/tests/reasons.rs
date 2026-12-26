//! A wrong, unknown or too large diagram gives a reason and no rows, and
//! gives it fast.

mod common;

use std::fmt::Write;
use std::time::{Duration, Instant};

use common::check;
use pathlamp_draw::{Glyphs, MAX_SOURCE, NotDrawn, mermaid_text};

fn why(source: &str) -> NotDrawn {
    match mermaid_text(source, 80, Glyphs::Unicode) {
        Err(why) => why,
        Ok(_) => {
            let start: String = source.chars().take(200).collect();
            panic!("drawn: {start}")
        }
    }
}

/// `line` for each number below `count`, after `header`.
fn many(header: &str, count: usize, line: impl Fn(usize) -> String) -> String {
    let mut out = format!("{header}\n");
    for i in 0..count {
        writeln!(out, "  {}", line(i)).unwrap();
    }
    out
}

#[test]
fn a_type_that_is_not_drawn_is_unsupported() {
    let sources = [
        "pie title Pets\n  \"Dogs\" : 3\n  \"Cats\" : 5",
        "mindmap\n  root((Home))\n    Kitchen\n    Garden",
        "%% a comment first\npie\n  \"Dogs\" : 3",
        "---\ntitle: Pets\n---\npie\n  \"Dogs\" : 3",
    ];
    for source in sources {
        assert_eq!(why(source), NotDrawn::Unsupported, "{source}");
    }
}

#[test]
fn a_wrong_diagram_is_invalid() {
    let sources = [
        "",
        " \n\n",
        "Hello, this is a letter.",
        "flowchart LR\n  a[Open --> b]]\n  ((c",
        "sequenceDiagram\n  Reader ->> : open\n  loop",
        "classDiagram\n  class Shape {\n    +int sides",
        "erDiagram\n  AUTHOR ||--o{ : writes",
    ];
    for source in sources {
        assert_eq!(why(source), NotDrawn::Invalid, "{source}");
    }
}

#[test]
fn a_diagram_with_nothing_to_draw_is_invalid() {
    assert_eq!(why("flowchart LR\n"), NotDrawn::Invalid);
}

#[test]
fn a_source_over_the_limit_is_too_large_whatever_is_in_it() {
    for start in ["flowchart LR\n  a[Write]\n%% ", "pie\n%% ", "no diagram "] {
        let source = format!("{start}{}", "x".repeat(MAX_SOURCE + 1 - start.len()));
        assert_eq!(source.len(), MAX_SOURCE + 1);
        assert_eq!(why(&source), NotDrawn::TooLarge, "{start}");
    }
    // Bytes count, not characters.
    let source = format!(
        "flowchart LR\n  a[Write]\n%% {}",
        "å".repeat(MAX_SOURCE / 2)
    );
    assert_eq!(why(&source), NotDrawn::TooLarge);
}

#[test]
fn a_source_at_the_limit_is_read() {
    let start = "flowchart LR\n  a[Write]\n%% ";
    let source = format!("{start}{}\n", "x".repeat(MAX_SOURCE - 1 - start.len()));
    assert_eq!(source.len(), MAX_SOURCE);
    let drawing = mermaid_text(&source, 80, Glyphs::Unicode).unwrap();
    assert_eq!(common::texts(&drawing)[1], "│ Write │");
}

#[test]
fn a_diagram_with_too_many_parts_is_too_large() {
    let sources = [
        many("flowchart LR", 3_000, |i| format!("n{i} --> n{}", i + 1)),
        many("sequenceDiagram", 3_000, |i| format!("A->>B: m{i}")),
        many("classDiagram", 3_000, |i| format!("class C{i}")),
        many("stateDiagram-v2", 3_000, |i| format!("s{i} --> s{}", i + 1)),
        many("erDiagram", 2_000, |i| {
            format!("E{i} ||--|| E{} : is", i + 1)
        }),
        many("gantt\n  dateFormat YYYY-MM-DD", 2_000, |i| {
            format!("t{i} :2026-03-02, 1d")
        }),
    ];
    for source in sources {
        assert!(source.len() <= MAX_SOURCE, "{}", source.len());
        let start: String = source.chars().take(60).collect();
        assert_eq!(why(&source), NotDrawn::TooLarge, "{start}");
    }
}

/// A diagram that no width is enough for is too large, not too narrow for
/// a width that does not help. A library that does not draw the type may
/// say so.
#[test]
fn a_diagram_wider_than_any_drawing_is_not_too_narrow() {
    let source = many("block-beta\n  columns 150", 150, |i| {
        format!("b{i}[\"Warehouse {i}\"]")
    });
    for width in [80, usize::MAX] {
        let answer = check(&source, width, Glyphs::Unicode).unwrap();
        assert!(
            matches!(answer, Err(NotDrawn::TooLarge | NotDrawn::Unsupported)),
            "{width}: {answer:?}"
        );
    }
}

/// How long a source far over the limits may take. A drawing library
/// refuses it in milliseconds; the rest is room for a slow machine and a
/// debug build.
const FAST: Duration = Duration::from_secs(10);

#[test]
fn a_source_far_over_the_limits_is_answered_fast() {
    let nested = |count: usize| {
        let open: String = (0..count).map(|i| format!("subgraph s{i}\n")).collect();
        format!("flowchart LR\n{open}a[Deep]\n{}", "end\n".repeat(count))
    };
    let joined = |count: usize| {
        many("flowchart LR", count * count, |i| {
            format!("n{} --> n{}", i / count, i % count)
        })
    };
    let huge = [
        many("flowchart LR", 1_000_000, |i| {
            format!("n{i} --> n{}", i + 1)
        }),
        many("sequenceDiagram", 1_000_000, |i| format!("A->>B: m{i}")),
        format!("flowchart LR\n  a[{}]", "long ".repeat(4_000_000)),
        nested(500_000),
    ];
    for source in &huge {
        let start = Instant::now();
        assert_eq!(why(source), NotDrawn::TooLarge);
        assert!(start.elapsed() < FAST, "{:?}", start.elapsed());
    }
    for source in [nested(2_500), joined(60)] {
        assert!(source.len() <= MAX_SOURCE, "{}", source.len());
        let start = Instant::now();
        assert_eq!(why(&source), NotDrawn::TooLarge);
        assert!(start.elapsed() < FAST, "{:?}", start.elapsed());
    }
}

/// Text that makes a careless reader go over the rest of it at every
/// step. What the answer is does not matter here.
#[test]
fn text_made_to_be_slow_to_read_is_answered_fast() {
    for (header, piece) in [
        ("flowchart LR", "\n"),
        ("flowchart LR", "("),
        ("flowchart LR", "%%{"),
        ("flowchart LR", "<a "),
        ("flowchart LR\n  a[\"", "&"),
        ("---", "\n---"),
        ("sequenceDiagram", "\n  loop x"),
        ("stateDiagram-v2", "\n  state x {"),
        ("classDiagram", "\n  namespace x {"),
        ("gantt\n  Dig :", "1,"),
    ] {
        let count = (MAX_SOURCE - header.len()) / piece.len();
        let source = format!("{header}{}", piece.repeat(count));
        let start = Instant::now();
        let answer = mermaid_text(&source, 80, Glyphs::Unicode);
        let took = start.elapsed();
        assert!(took < FAST, "{header:?} {piece:?}: {took:?}, {answer:?}");
    }
}

#[test]
fn a_task_of_a_million_years_is_answered_fast() {
    let source = "gantt\n  dateFormat YYYY-MM-DD\n  Wait :a, 2026-03-02, 999999999d\n  More :b, after a, 999999999d";
    let start = Instant::now();
    check(source, 80, Glyphs::Unicode).unwrap().ok();
    assert!(start.elapsed() < FAST, "{:?}", start.elapsed());
}
