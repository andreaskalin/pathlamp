//! What must hold of the symbols of any text: the checks of
//! `validate_symbols`, and that highlighting a text line by line through
//! `Checkpointed`, in any chunks and any order, finds the symbols one
//! cold pass over the whole text finds.

use codeless_highlight::{
    Checkpointed, Highlighter, InvalidSymbol, Rules, SymbolKind, SymbolRole, SymbolSpan,
    SyntectHighlighter, resolve_language, shipped_rules, validate_symbols,
};
use proptest::prelude::*;
use std::sync::OnceLock;

/// One highlighter with the shipped rules for every case: loading the
/// syntax set is the slow part.
fn highlighter() -> &'static SyntectHighlighter {
    static HIGHLIGHTER: OnceLock<SyntectHighlighter> = OnceLock::new();
    HIGHLIGHTER.get_or_init(|| SyntectHighlighter::new().with_rules(shipped_rules()))
}

/// The fixtures of `fixtures/code/` with a rule file, by language.
const FIXTURES: [(&str, &str); 12] = [
    ("rust", include_str!("../../../fixtures/code/symbols.rs")),
    ("python", include_str!("../../../fixtures/code/symbols.py")),
    (
        "typescript",
        include_str!("../../../fixtures/code/symbols.ts"),
    ),
    (
        "javascript",
        include_str!("../../../fixtures/code/symbols.js"),
    ),
    ("go", include_str!("../../../fixtures/code/symbols.go")),
    ("c", include_str!("../../../fixtures/code/symbols.c")),
    ("cpp", include_str!("../../../fixtures/code/symbols.cpp")),
    ("java", include_str!("../../../fixtures/code/symbols.java")),
    ("csharp", include_str!("../../../fixtures/code/symbols.cs")),
    ("julia", include_str!("../../../fixtures/code/symbols.jl")),
    ("shell", include_str!("../../../fixtures/code/symbols.sh")),
    ("toml", include_str!("../../../fixtures/code/symbols.toml")),
];

fn symbol(name: &str, role: SymbolRole, start: usize) -> SymbolSpan {
    SymbolSpan {
        name: name.to_string(),
        kind: SymbolKind::Function,
        role,
        range: start..start + name.len(),
    }
}

fn definition(name: &str, start: usize) -> SymbolSpan {
    symbol(name, SymbolRole::Definition, start)
}

fn reference(name: &str, start: usize) -> SymbolSpan {
    symbol(name, SymbolRole::Reference, start)
}

const TEXT: &str = "fn é() { main() }";

#[test]
fn symbols_in_order_with_their_names_are_valid() {
    let symbols = [definition("é", 3), reference("main", 10)];
    assert_eq!(validate_symbols(TEXT, &symbols), Ok(()));
    assert_eq!(validate_symbols(TEXT, &[]), Ok(()));
}

#[test]
fn a_range_out_of_bounds_or_off_a_character_boundary_is_invalid() {
    let outside = SymbolSpan {
        range: 15..40,
        ..reference("main", 15)
    };
    assert_eq!(
        validate_symbols(TEXT, &[outside]),
        Err(InvalidSymbol::BadRange(15..40))
    );
    let inside_a_character = SymbolSpan {
        range: 4..5,
        ..definition("é", 4)
    };
    assert_eq!(
        validate_symbols(TEXT, &[inside_a_character]),
        Err(InvalidSymbol::BadRange(4..5))
    );
    let empty = SymbolSpan {
        range: 3..3,
        ..definition("", 3)
    };
    assert_eq!(
        validate_symbols(TEXT, &[empty]),
        Err(InvalidSymbol::BadRange(3..3))
    );
}

#[test]
fn a_name_that_is_not_the_text_of_its_range_is_invalid() {
    assert_eq!(
        validate_symbols(TEXT, &[reference("mine", 10)]),
        Err(InvalidSymbol::NotTheName(10..14))
    );
}

#[test]
fn symbols_out_of_source_order_are_invalid() {
    let symbols = [reference("main", 10), definition("é", 3)];
    assert_eq!(
        validate_symbols(TEXT, &symbols),
        Err(InvalidSymbol::OutOfOrder(3..5))
    );
}

#[test]
fn two_overlapping_definitions_are_invalid() {
    let symbols = [definition("main", 10), definition("ain", 11)];
    assert_eq!(
        validate_symbols(TEXT, &symbols),
        Err(InvalidSymbol::Overlap(11..14))
    );
    let apart = [
        definition("ma", 10),
        reference("main", 10),
        definition("in", 12),
    ];
    assert_eq!(validate_symbols(TEXT, &apart), Ok(()));
}

/// A piece of Rust-like text: a keyword, punctuation, a comment or
/// string delimiter, a line end, or an identifier, some not ASCII.
fn piece() -> impl Strategy<Value = String> {
    prop_oneof![
        prop::sample::select(vec![
            "fn",
            "struct",
            "enum",
            "trait",
            "impl",
            "mod",
            "const",
            "static",
            "type",
            "union",
            "macro_rules!",
            "let",
            "pub",
            "use",
            "for",
            "where",
            "self",
            "Self",
        ])
        .prop_map(str::to_string),
        prop::sample::select(vec![
            "(", ")", "{", "}", "<", ">", ";", ":", "::", ".", ",", "=", "->", "!", "&", "#[", "]",
            "'", "\"", "//", "/*", "*/", "r#\"", "\"#", "\\",
        ])
        .prop_map(str::to_string),
        prop::sample::select(vec!["\n", "\n", " ", "  ", "\t", "\r\n"]).prop_map(str::to_string),
        "[a-zA-Z_][a-zA-Z0-9_]{0,8}",
        "[a-zåéñλ名前]{1,4}",
    ]
}

/// Pieces joined by a space or by nothing.
fn rust_text() -> impl Strategy<Value = String> {
    prop::collection::vec((piece(), any::<bool>()), 0..80).prop_map(|pieces| {
        pieces
            .into_iter()
            .map(|(piece, space)| if space { format!("{piece} ") } else { piece })
            .collect()
    })
}

/// A fixture, its lines cut into chunks at any lines, the chunks in
/// any order.
fn chunked_fixture() -> impl Strategy<Value = (usize, Vec<std::ops::Range<usize>>)> {
    (0..FIXTURES.len())
        .prop_flat_map(|at| {
            let lines = FIXTURES[at].1.lines().count();
            (Just(at), prop::collection::vec(any::<bool>(), lines - 1))
        })
        .prop_flat_map(|(at, cuts)| {
            let mut chunks = Vec::new();
            let mut start = 0;
            for (line, cut) in cuts.iter().enumerate() {
                if *cut {
                    chunks.push(start..line + 1);
                    start = line + 1;
                }
            }
            chunks.push(start..cuts.len() + 1);
            (Just(at), Just(chunks).prop_shuffle())
        })
}

/// The Rust fixture's lines cut into chunks at any lines, the chunks
/// in any order.
fn chunked_rust_fixture() -> impl Strategy<Value = Vec<std::ops::Range<usize>>> {
    let lines = FIXTURES[0].1.lines().count();
    prop::collection::vec(any::<bool>(), lines - 1).prop_flat_map(move |cuts| {
        let mut chunks = Vec::new();
        let mut start = 0;
        for (line, cut) in cuts.iter().enumerate() {
            if *cut {
                chunks.push(start..line + 1);
                start = line + 1;
            }
        }
        chunks.push(start..lines);
        Just(chunks).prop_shuffle()
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// Highlighting a text's lines through `Checkpointed`, in any
    /// chunks and any order, finds the symbols one cold pass over the
    /// whole text finds, at the same offsets.
    #[test]
    fn checkpointed_symbols_equal_a_cold_pass(
        (at, chunks) in chunked_fixture(),
        interval in 1usize..16,
    ) {
        let (language, text) = FIXTURES[at];
        let language = resolve_language(language).unwrap();
        let highlighter = highlighter();
        let cold = highlighter.highlight(language, text, None).symbols;
        prop_assert!(!cold.is_empty());

        let lines: Vec<&str> = text.split('\n').collect();
        let starts: Vec<usize> = lines
            .iter()
            .scan(0, |start, line| {
                let at = *start;
                *start += line.len() + 1;
                Some(at)
            })
            .collect();
        let mut cache = Checkpointed::with_interval(language, interval);
        let mut lazy: Vec<SymbolSpan> = Vec::new();
        for chunk in chunks {
            let highlighted = cache.highlight_lines(highlighter, &lines, chunk.clone());
            for (line, highlighted) in chunk.zip(highlighted) {
                lazy.extend(highlighted.symbols.into_iter().map(|s| SymbolSpan {
                    range: starts[line] + s.range.start..starts[line] + s.range.end,
                    ..s
                }));
            }
        }
        lazy.sort_by_key(|s| s.range.start);
        prop_assert_eq!(lazy, cold);
    }
}

/// A rule file whose rules look at both neighbours of a name, most of
/// them on the base scope, so that many stretches are put to them.
const NEIGHBOUR_RULES: &str = r#"
[[definition]]
scope = "constant.other"
kind = "constant"
after = ["const", "static"]

[[reference]]
scope = "source.rust"
kind = "function"
after = ["::", "."]
before = ["(", "::", ";"]

[[definition]]
scope = "source.rust"
kind = "variable"
after = ["let", "mut"]
before = ["=", ":"]
"#;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// A neighbour is looked for on the same line only, so a rule
    /// file with `after` and `before` finds through `Checkpointed`, in
    /// any chunks and any order, what one cold pass finds.
    #[test]
    fn checkpointed_neighbour_symbols_equal_a_cold_pass(
        chunks in chunked_rust_fixture(),
        interval in 1usize..16,
    ) {
        let text = FIXTURES[0].1;
        let rust = resolve_language("rust").unwrap();
        let rules = Rules::parse("rules/rust.toml", NEIGHBOUR_RULES).unwrap();
        let highlighter = SyntectHighlighter::new().with_rules(vec![(rust, rules)]);
        let cold = highlighter.highlight(rust, text, None).symbols;
        prop_assert!(cold.iter().any(|s| s.kind == SymbolKind::Constant));
        prop_assert!(cold.iter().any(|s| s.kind == SymbolKind::Variable));
        prop_assert!(cold.iter().any(|s| s.kind == SymbolKind::Function));

        let lines: Vec<&str> = text.split('\n').collect();
        let mut cache = Checkpointed::with_interval(rust, interval);
        let mut lazy: Vec<SymbolSpan> = Vec::new();
        for chunk in chunks {
            let highlighted = cache.highlight_lines(&highlighter, &lines, chunk.clone());
            for (line, highlighted) in chunk.zip(highlighted) {
                let start: usize = lines[..line].iter().map(|l| l.len() + 1).sum();
                lazy.extend(highlighted.symbols.into_iter().map(|s| SymbolSpan {
                    range: start + s.range.start..start + s.range.end,
                    ..s
                }));
            }
        }
        lazy.sort_by_key(|s| s.range.start);
        prop_assert_eq!(validate_symbols(text, &lazy), Ok(()));
        prop_assert_eq!(lazy, cold);
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Whatever the text, its symbols are in bounds, on character
    /// boundaries, named by the text of their range, in source order,
    /// and no two definitions overlap.
    #[test]
    fn the_symbols_of_any_rust_text_are_valid(text in rust_text()) {
        let highlighter = highlighter();
        let rust = resolve_language("rust").unwrap();
        let symbols = highlighter.highlight(rust, &text, None).symbols;
        prop_assert_eq!(validate_symbols(&text, &symbols), Ok(()));
        for symbol in &symbols {
            prop_assert!(!symbol.name.contains(char::is_whitespace), "{:?}", symbol);
        }
    }
}
