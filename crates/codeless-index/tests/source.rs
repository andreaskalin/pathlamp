//! The scope tier as a symbol source, and what the index makes of a
//! source's name ranges.

use std::fs;
use std::time::{Duration, SystemTime};

use codeless_highlight::{Highlighter, SyntectHighlighter, resolve_language, shipped_rules};
use codeless_index::{ScopeSource, Stamp, SymbolSource, SymbolSpan, located};
use codeless_model::{SymbolKind, SymbolRole};
use codeless_text::TextStore;

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).unwrap()
}

fn names(spans: &[SymbolSpan], role: SymbolRole) -> Vec<&str> {
    spans
        .iter()
        .filter(|span| span.role == role)
        .map(|span| span.name.as_str())
        .collect()
}

#[test]
fn the_scope_source_finds_the_definitions_and_references_of_the_rust_fixture() {
    let spans = ScopeSource::shipped()
        .symbols("rust", &fixture("symbols.rs"))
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
        let whole = highlighter
            .highlight(resolve_language(language).unwrap(), &text, None)
            .symbols;
        assert!(!whole.is_empty(), "{file}");
        assert_eq!(
            ScopeSource::shipped().symbols(language, &text),
            Some(whole),
            "{file}"
        );
    }
}

#[test]
fn each_range_is_that_of_the_name_in_the_text() {
    let text = fixture("symbols.py");
    let spans = ScopeSource::shipped().symbols("python", &text).unwrap();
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
    let expected = source.symbols("rust", &unix).unwrap();
    let found = source.symbols("rust", &windows).unwrap();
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
    assert_eq!(source.symbols("markdown", "# Title\n"), None);
    assert_eq!(source.symbols("json", "{}\n"), None);
    assert_eq!(source.symbols("klingon", "fn main() {}\n"), None);
    assert_eq!(
        source.symbols("rust", ""),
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
    let spans = ScopeSource::shipped().symbols("rust", text).unwrap();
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

#[test]
fn a_stamp_is_a_files_size_and_its_modification_time_to_the_nanosecond() {
    let path = std::env::temp_dir().join(format!("codeless-index-stamp-{}", std::process::id()));
    fs::write(&path, "twelve bytes").unwrap();
    let file = fs::File::options().write(true).open(&path).unwrap();
    let modified = SystemTime::UNIX_EPOCH + Duration::new(1_700_000_000, 123_000_000);
    file.set_modified(modified).unwrap();
    drop(file);
    let stamp = Stamp::of(&fs::metadata(&path).unwrap());
    fs::remove_file(&path).unwrap();
    assert_eq!(
        stamp,
        Stamp {
            mtime: 1_700_000_000_123_000_000,
            size: 12
        }
    );
}
