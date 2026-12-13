//! The chooser: one symbol source per language, tree-sitter where the
//! build has it and its registry covers the language, the scope tier
//! for the rest.

use std::fs;
use std::sync::OnceLock;

use pathlamp_index::{ScopeSource, SourceName, Sources, SymbolSource};
use proptest::prelude::*;

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/code/{name}", env!("CARGO_MANIFEST_DIR"));
    fs::read_to_string(path).unwrap()
}

/// The fixtures in a language tree-sitter covers, with its id.
const COVERED: [(&str, &str); 10] = [
    ("symbols.rs", "rust"),
    ("symbols.py", "python"),
    ("symbols.ts", "typescript"),
    ("symbols.js", "javascript"),
    ("symbols.go", "go"),
    ("symbols.c", "c"),
    ("symbols.cpp", "cpp"),
    ("symbols.java", "java"),
    ("symbols.sh", "shell"),
    ("symbols.toml", "toml"),
];

/// The fixtures in a language only the scope tier reads.
const UNCOVERED: [(&str, &str); 2] = [("symbols.jl", "julia"), ("symbols.cs", "csharp")];

/// One chooser and one scope tier for every case: each compiles what
/// it needs once.
fn sources() -> &'static Sources {
    static SOURCES: OnceLock<Sources> = OnceLock::new();
    SOURCES.get_or_init(Sources::shipped)
}

fn scopes() -> &'static ScopeSource {
    static SCOPES: OnceLock<ScopeSource> = OnceLock::new();
    SCOPES.get_or_init(ScopeSource::shipped)
}

/// The first `cut` characters of `text`, at most all of it.
fn prefix(text: &str, cut: usize) -> &str {
    let end = text
        .char_indices()
        .nth(cut)
        .map_or(text.len(), |(at, _)| at);
    &text[..end]
}

#[test]
fn a_language_no_source_covers_is_none_and_has_no_symbols() {
    let sources = Sources::shipped();
    assert_eq!(sources.which("klingon"), None);
    assert_eq!(sources.which("markdown"), None);
    assert_eq!(sources.symbols("a.md", "markdown", "# Title\n"), None);
}

#[test]
fn julia_and_csharp_are_read_by_the_scope_tier() {
    let sources = Sources::shipped();
    let scopes = ScopeSource::shipped();
    for (file, language) in UNCOVERED {
        assert_eq!(sources.which(language), Some(SourceName::Scopes), "{file}");
        let text = fixture(file);
        let found = sources.symbols(file, language, &text);
        assert!(found.as_ref().is_some_and(|f| !f.is_empty()), "{file}");
        assert_eq!(found, scopes.symbols(file, language, &text), "{file}");
    }
}

#[test]
fn the_source_names_are_those_of_the_contract() {
    assert_eq!(SourceName::Scopes.as_str(), "scopes");
    assert_eq!(SourceName::TreeSitter.as_str(), "tree-sitter");
    assert_eq!(
        serde_json::to_value(SourceName::TreeSitter).unwrap(),
        "tree-sitter"
    );
    assert_eq!(
        serde_json::from_value::<SourceName>("scopes".into()).unwrap(),
        SourceName::Scopes
    );
}

#[test]
fn the_scope_tier_says_it_reads_what_it_covers() {
    let scopes = ScopeSource::shipped();
    assert_eq!(scopes.which("rust"), Some(SourceName::Scopes));
    assert_eq!(scopes.which("klingon"), None);
}

#[cfg(not(feature = "tree-sitter"))]
mod without_the_feature {
    use super::*;

    #[test]
    fn every_fixture_is_read_by_the_scope_tier() {
        let sources = Sources::shipped();
        for (file, language) in COVERED.iter().chain(&UNCOVERED) {
            assert_eq!(sources.which(language), Some(SourceName::Scopes), "{file}");
        }
    }

    #[test]
    fn the_id_is_the_scope_tiers() {
        assert_eq!(Sources::shipped().id(), ScopeSource::shipped().id());
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn the_choosers_symbols_are_the_scope_tiers_for_every_text(
            which in 0..COVERED.len() + UNCOVERED.len(),
            cut in 0..4_000_usize,
            noise in any::<String>(),
        ) {
            let (file, language) = COVERED.iter().chain(&UNCOVERED).nth(which).unwrap();
            let text = fixture(file);
            let text = format!("{}{noise}", prefix(&text, cut));
            prop_assert_eq!(
                sources().symbols(file, language, &text),
                scopes().symbols(file, language, &text)
            );
        }
    }
}

#[cfg(feature = "tree-sitter")]
mod with_the_feature {
    use pathlamp_index::TreeSitterSource;

    use super::*;

    fn tree_sitter() -> &'static TreeSitterSource {
        static TREE_SITTER: OnceLock<TreeSitterSource> = OnceLock::new();
        TREE_SITTER.get_or_init(TreeSitterSource::shipped)
    }

    #[test]
    fn the_ten_languages_are_read_by_tree_sitter() {
        let sources = Sources::shipped();
        for (file, language) in COVERED {
            assert_eq!(
                sources.which(language),
                Some(SourceName::TreeSitter),
                "{file}"
            );
        }
        let tree_sitter = TreeSitterSource::shipped();
        assert_eq!(tree_sitter.which("rust"), Some(SourceName::TreeSitter));
        assert_eq!(tree_sitter.which("julia"), None);
    }

    #[test]
    fn the_id_combines_both_and_differs_from_either() {
        let id = Sources::shipped().id();
        let scopes = ScopeSource::shipped().id();
        let tree_sitter = TreeSitterSource::shipped().id();
        assert!(id.contains(&scopes), "{id}");
        assert!(id.contains(&tree_sitter), "{id}");
        assert_ne!(id, scopes);
        assert_ne!(id, tree_sitter);
        assert_eq!(id, Sources::shipped().id());
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn the_choosers_symbols_are_tree_sitters_in_a_covered_language(
            which in 0..COVERED.len(),
            cut in 0..4_000_usize,
            noise in any::<String>(),
        ) {
            let (file, language) = COVERED[which];
            let text = fixture(file);
            let text = format!("{}{noise}", prefix(&text, cut));
            prop_assert_eq!(
                sources().symbols(file, language, &text),
                tree_sitter().symbols(file, language, &text)
            );
        }

        #[test]
        fn the_choosers_symbols_are_the_scope_tiers_in_an_uncovered_language(
            which in 0..UNCOVERED.len(),
            cut in 0..4_000_usize,
            noise in any::<String>(),
        ) {
            let (file, language) = UNCOVERED[which];
            let text = fixture(file);
            let text = format!("{}{noise}", prefix(&text, cut));
            prop_assert_eq!(
                sources().symbols(file, language, &text),
                scopes().symbols(file, language, &text)
            );
        }
    }
}
