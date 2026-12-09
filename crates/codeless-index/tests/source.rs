//! The scope tier as a symbol source, and what the index makes of a
//! source's name ranges.

use std::fs;
use std::time::{Duration, SystemTime};

use codeless_highlight::{Highlighter, SyntectHighlighter, resolve_language, shipped_rules};
use std::ops::Range;

use codeless_index::{Found, ScopeSource, Stamp, SymbolSource, located};
use codeless_model::{SymbolKind, SymbolRole};
use codeless_text::TextStore;
use proptest::prelude::*;

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).unwrap()
}

fn names(spans: &[Found], role: SymbolRole) -> Vec<&str> {
    spans
        .iter()
        .filter(|span| span.role == role)
        .map(|span| span.name.as_str())
        .collect()
}

#[test]
fn the_scope_source_finds_the_definitions_and_references_of_the_rust_fixture() {
    let spans = ScopeSource::shipped()
        .symbols("symbols.rs", "rust", &fixture("symbols.rs"))
        .unwrap();
    assert_eq!(
        names(&spans, SymbolRole::Definition),
        [
            "geometry", "UNIT", "Point", "Shape", "Area", "area", "new", "norm", "square",
            "scaled", "total", "main"
        ]
    );
    assert_eq!(
        names(&spans, SymbolRole::Reference),
        ["scaled", "norm", "new", "total", "scaled", "total"]
    );
}

#[test]
fn its_symbols_are_those_the_highlighter_finds_in_the_same_text() {
    let highlighter = SyntectHighlighter::new().with_rules(shipped_rules());
    for (language, file) in [
        ("rust", "symbols.rs"),
        ("python", "symbols.py"),
        ("go", "symbols.go"),
        ("toml", "symbols.toml"),
    ] {
        let text = fixture(file);
        let whole: Vec<Found> = highlighter
            .highlight(resolve_language(language).unwrap(), &text, None)
            .symbols
            .into_iter()
            .map(Found::from)
            .collect();
        assert!(!whole.is_empty(), "{file}");
        assert!(whole.iter().all(|found| found.extent.is_none()), "{file}");
        assert_eq!(
            ScopeSource::shipped().symbols(file, language, &text),
            Some(whole),
            "{file}"
        );
    }
}

#[test]
fn each_range_is_that_of_the_name_in_the_text() {
    let text = fixture("symbols.py");
    let spans = ScopeSource::shipped()
        .symbols("symbols.py", "python", &text)
        .unwrap();
    assert!(!spans.is_empty());
    for span in &spans {
        assert_eq!(&text[span.range.clone()], span.name);
    }
}

#[test]
fn a_file_with_windows_line_endings_has_the_symbols_of_the_same_file_without() {
    let unix = fixture("symbols.rs");
    let windows = unix.replace('\n', "\r\n");
    let source = ScopeSource::shipped();
    let expected = source.symbols("a.rs", "rust", &unix).unwrap();
    let found = source.symbols("a.rs", "rust", &windows).unwrap();
    assert_eq!(
        found
            .iter()
            .map(|s| (&s.name, s.kind, s.role))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|s| (&s.name, s.kind, s.role))
            .collect::<Vec<_>>()
    );
    for span in &found {
        assert_eq!(&windows[span.range.clone()], span.name);
    }
}

#[test]
fn a_language_without_a_rule_file_is_not_covered() {
    let source = ScopeSource::shipped();
    assert_eq!(source.symbols("a.md", "markdown", "# Title\n"), None);
    assert_eq!(source.symbols("a.json", "json", "{}\n"), None);
    assert_eq!(source.symbols("a.rs", "klingon", "fn main() {}\n"), None);
    assert_eq!(
        source.symbols("a.rs", "rust", ""),
        Some(Vec::new()),
        "covered, and empty"
    );
}

#[test]
fn the_id_names_the_scope_tier_and_is_the_same_for_the_same_rules() {
    let id = ScopeSource::shipped().id();
    assert!(id.starts_with("scopes/"), "{id}");
    assert_eq!(id, ScopeSource::shipped().id());
}

#[test]
fn located_symbols_are_at_the_start_of_their_names_at_level_one_with_no_extent() {
    let text = "fn größe() {}\nfn main() { größe() }\n";
    let store = TextStore::from_bytes(text.as_bytes());
    let spans = ScopeSource::shipped()
        .symbols("/p/a.rs", "rust", text)
        .unwrap();
    let symbols = located("/p/a.rs", &store, spans);
    let brief: Vec<_> = symbols
        .iter()
        .map(|s| {
            (
                s.name.as_str(),
                s.kind,
                s.role,
                s.location.pos.line,
                s.location.pos.col,
                s.location.pos.offset,
            )
        })
        .collect();
    let second = text.find("fn main").unwrap();
    assert_eq!(
        brief,
        [
            (
                "größe",
                SymbolKind::Function,
                SymbolRole::Definition,
                1,
                4,
                3
            ),
            (
                "main",
                SymbolKind::Function,
                SymbolRole::Definition,
                2,
                4,
                second + 3
            ),
            (
                "größe",
                SymbolKind::Function,
                SymbolRole::Reference,
                2,
                13,
                second + 12
            ),
        ]
    );
    for symbol in &symbols {
        assert_eq!(symbol.location.path, "/p/a.rs");
        assert_eq!(symbol.location.anchor, None);
        assert_eq!(symbol.location.view, None);
        assert_eq!(symbol.extent, None);
        assert_eq!(symbol.level, 1);
    }
}

fn found(name: &str, role: SymbolRole, range: Range<usize>, extent: Option<Range<usize>>) -> Found {
    Found {
        name: name.to_owned(),
        kind: SymbolKind::Function,
        role,
        range,
        extent,
    }
}

#[test]
fn the_scope_source_ignores_the_path() {
    let text = fixture("symbols.ts");
    let source = ScopeSource::shipped();
    assert_eq!(
        source.symbols("a.tsx", "typescript", &text),
        source.symbols("a.ts", "typescript", &text)
    );
}

#[test]
fn located_symbols_have_their_extent_as_positions() {
    let text = "x\nfn größe() {}\n";
    let store = TextStore::from_bytes(text.as_bytes());
    let start = text.find("fn").unwrap();
    let name = text.find("größe").unwrap();
    let end = text.len() - 1;
    let symbols = located(
        "/p/a.rs",
        &store,
        vec![found(
            "größe",
            SymbolRole::Definition,
            name..name + "größe".len(),
            Some(start..end),
        )],
    );
    let extent = symbols[0].extent.expect("an extent");
    assert_eq!(
        (extent.start.line, extent.start.col, extent.start.offset),
        (2, 1, start)
    );
    assert_eq!(
        (extent.end.line, extent.end.col, extent.end.offset),
        (2, 14, end)
    );
}

#[test]
fn a_symbol_inside_a_definitions_extent_is_one_level_deeper() {
    use SymbolRole::{Definition, Reference};
    let text = "x".repeat(100);
    let store = TextStore::from_bytes(text.as_bytes());
    let symbols = located(
        "/p/a",
        &store,
        vec![
            found("class", Definition, 1..2, Some(0..100)),
            found("method", Definition, 11..12, Some(10..50)),
            found("inner", Definition, 21..22, Some(20..30)),
            found("call", Reference, 25..26, Some(25..27)),
            found("other", Definition, 61..62, Some(60..70)),
            found("bare", Reference, 65..66, None),
            found("top", Definition, 99..100, Some(99..100)),
        ],
    );
    let levels: Vec<_> = symbols.iter().map(|s| (s.name.as_str(), s.level)).collect();
    assert_eq!(
        levels,
        [
            ("class", 1),
            ("method", 2),
            ("inner", 3),
            ("call", 4),
            ("other", 2),
            ("bare", 1),
            ("top", 2),
        ]
    );
}

#[test]
fn a_reference_does_not_nest_what_lies_inside_its_extent() {
    use SymbolRole::{Definition, Reference};
    let text = "x".repeat(20);
    let store = TextStore::from_bytes(text.as_bytes());
    let symbols = located(
        "/p/a",
        &store,
        vec![
            found("call", Reference, 0..1, Some(0..20)),
            found("closure", Definition, 5..6, Some(5..10)),
        ],
    );
    assert_eq!(symbols[1].level, 1);
}

#[test]
fn equal_extents_do_not_nest() {
    use SymbolRole::Definition;
    let text = "x".repeat(20);
    let store = TextStore::from_bytes(text.as_bytes());
    let symbols = located(
        "/p/a",
        &store,
        vec![
            found("outer", Definition, 0..1, Some(0..20)),
            found("a", Definition, 2..3, Some(2..10)),
            found("b", Definition, 4..5, Some(2..10)),
        ],
    );
    let levels: Vec<_> = symbols.iter().map(|s| s.level).collect();
    assert_eq!(levels, [1, 2, 2]);
}

/// Definitions whose extents nest as the brackets of `brackets` do
/// (`true` opens, `false` closes; what is left open closes at the
/// end), each named by its first byte, in source order.
fn nested(brackets: &[bool]) -> Vec<Found> {
    let mut open = Vec::new();
    let mut extents = Vec::new();
    for (at, &opens) in brackets.iter().enumerate() {
        if opens {
            open.push(at);
        } else if let Some(start) = open.pop() {
            extents.push(start..at + 1);
        }
    }
    extents.extend(open.into_iter().map(|start| start..brackets.len()));
    extents.sort_by_key(|extent| extent.start);
    extents
        .into_iter()
        .map(|extent| {
            found(
                "d",
                SymbolRole::Definition,
                extent.start..extent.start + 1,
                Some(extent),
            )
        })
        .collect()
}

proptest! {
    #[test]
    fn the_level_is_one_more_than_the_definitions_strictly_around_it(
        brackets in proptest::collection::vec(any::<bool>(), 0..200),
    ) {
        let text = "x".repeat(brackets.len());
        let store = TextStore::from_bytes(text.as_bytes());
        let found = nested(&brackets);
        let symbols = located("/p/a", &store, found.clone());
        prop_assert_eq!(symbols.len(), found.len());
        for (symbol, this) in symbols.iter().zip(&found) {
            let extent = this.extent.clone().unwrap();
            let around = found
                .iter()
                .filter_map(|other| other.extent.clone())
                .filter(|other| {
                    other.start <= extent.start && extent.end <= other.end && *other != extent
                })
                .count();
            prop_assert_eq!(usize::from(symbol.level), around + 1);
        }
    }
}

#[test]
fn a_stamp_is_a_files_size_and_its_modification_time_to_the_nanosecond() {
    let dir = tempfile::Builder::new()
        .prefix("codeless-index-stamp-")
        .tempdir()
        .unwrap();
    let path = dir.path().join("stamped");
    fs::write(&path, "twelve bytes").unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    let modified = SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000, 123_000_000);
    file.set_modified(modified).unwrap();
    drop(file);
    let stamp = Stamp::of(&fs::metadata(&path).unwrap());
    assert_eq!(
        stamp,
        Stamp {
            mtime: 1_700_000_000_123_000_000,
            size: 12
        }
    );
}
