//! The grammars of the tree-sitter source and their tags queries.

use tree_sitter_language::LanguageFn;

/// One grammar: the language id it covers, the crate it comes from,
/// and its tags query.
pub(super) struct Grammar {
    /// The language id, as `pathlamp_source::detect_language` names it.
    pub(super) language: &'static str,
    /// The extension that picks this grammar over the language's
    /// first one (`tsx`); `None` for a language's first grammar.
    pub(super) extension: Option<&'static str>,
    /// The crate and its version, as Cargo.lock has them.
    pub(super) crate_name: &'static str,
    pub(super) version: &'static str,
    pub(super) grammar: LanguageFn,
    /// Whether the grammar's scanner reads code points with C's
    /// `<ctype.h>`, which is defined only for a byte, so that it must
    /// be given none above U+00FF (`super::within_a_byte`).
    pub(super) bytes_only: bool,
    /// The tags query, in parts: compiled as one text.
    pub(super) query: &'static [&'static str],
}

/// Rust's `impl` blocks as the definitions their methods nest in, so
/// that a method is one level inside its block. The block is an
/// `@definition.impl`: a class labelled by what it is, `impl Point`,
/// and no definition of `Point` (P80). Its name is the type, which the
/// source widens to the label; before the crate's query, because of two
/// patterns that tag one name tree-sitter-tags keeps the first, and the
/// crate's tags an `impl`'s type as a reference. Written for pathlamp
/// (MIT).
const RUST_IMPLS: &str = "
(impl_item
    type: (_) @name) @definition.impl
";

/// TypeScript's type aliases, which neither its query nor
/// JavaScript's has. Written for pathlamp (MIT).
const TYPESCRIPT_TYPES: &str = "
(type_alias_declaration
    name: (type_identifier) @name) @definition.type
";

/// The grammars, in the order of D6. TypeScript's query adds to
/// JavaScript's, as its grammar adds to JavaScript's grammar, and
/// pathlamp's type aliases to both.
pub(super) const GRAMMARS: &[Grammar] = &[
    Grammar {
        language: "rust",
        extension: None,
        crate_name: "tree-sitter-rust",
        version: "0.24.2",
        grammar: tree_sitter_rust::LANGUAGE,
        bytes_only: false,
        query: &[RUST_IMPLS, tree_sitter_rust::TAGS_QUERY],
    },
    Grammar {
        language: "python",
        extension: None,
        crate_name: "tree-sitter-python",
        version: "0.25.0",
        grammar: tree_sitter_python::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_python::TAGS_QUERY],
    },
    Grammar {
        language: "typescript",
        extension: None,
        crate_name: "tree-sitter-typescript",
        version: "0.23.2",
        grammar: tree_sitter_typescript::LANGUAGE_TYPESCRIPT,
        bytes_only: false,
        query: &[
            tree_sitter_javascript::TAGS_QUERY,
            tree_sitter_typescript::TAGS_QUERY,
            TYPESCRIPT_TYPES,
        ],
    },
    Grammar {
        language: "typescript",
        extension: Some("tsx"),
        crate_name: "tree-sitter-typescript",
        version: "0.23.2",
        grammar: tree_sitter_typescript::LANGUAGE_TSX,
        bytes_only: false,
        query: &[
            tree_sitter_javascript::TAGS_QUERY,
            tree_sitter_typescript::TAGS_QUERY,
            TYPESCRIPT_TYPES,
        ],
    },
    Grammar {
        language: "javascript",
        extension: None,
        crate_name: "tree-sitter-javascript",
        version: "0.25.0",
        grammar: tree_sitter_javascript::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_javascript::TAGS_QUERY],
    },
    Grammar {
        language: "go",
        extension: None,
        crate_name: "tree-sitter-go",
        version: "0.25.0",
        grammar: tree_sitter_go::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_go::TAGS_QUERY],
    },
    Grammar {
        language: "c",
        extension: None,
        crate_name: "tree-sitter-c",
        version: "0.24.2",
        grammar: tree_sitter_c::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_c::TAGS_QUERY],
    },
    Grammar {
        language: "cpp",
        extension: None,
        crate_name: "tree-sitter-cpp",
        version: "0.23.4",
        grammar: tree_sitter_cpp::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_cpp::TAGS_QUERY],
    },
    Grammar {
        language: "java",
        extension: None,
        crate_name: "tree-sitter-java",
        version: "0.23.5",
        grammar: tree_sitter_java::LANGUAGE,
        bytes_only: false,
        query: &[tree_sitter_java::TAGS_QUERY],
    },
    Grammar {
        language: "shell",
        extension: None,
        crate_name: "tree-sitter-bash",
        version: "0.25.1",
        grammar: tree_sitter_bash::LANGUAGE,
        // Its scanner reads what follows a `{` with `isdigit`, which
        // glibc looks up past the end of a table of 384 entries: a
        // code point far enough past it is a SIGSEGV.
        bytes_only: true,
        query: &[include_str!("../../queries/shell/tags.scm")],
    },
    Grammar {
        language: "toml",
        extension: None,
        crate_name: "tree-sitter-toml-ng",
        version: "0.7.0",
        grammar: tree_sitter_toml_ng::LANGUAGE,
        bytes_only: false,
        query: &[include_str!("../../queries/toml/tags.scm")],
    },
];

/// The grammar for a file at `path` in `language`: the one for the
/// path's extension where the language has one for it, else the
/// language's first.
pub(super) fn find(language: &str, path: &str) -> Option<usize> {
    let extension = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase);
    let of_language = || {
        GRAMMARS
            .iter()
            .enumerate()
            .filter(move |(_, grammar)| grammar.language == language)
    };
    of_language()
        .find(|(_, grammar)| {
            grammar.extension.is_some() && grammar.extension == extension.as_deref()
        })
        .or_else(|| of_language().find(|(_, grammar)| grammar.extension.is_none()))
        .map(|(i, _)| i)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pathlamp_model::SymbolRole;
    use tree_sitter_tags::TagsConfiguration;

    use super::*;

    #[test]
    fn the_registry_has_the_ten_languages_and_tsx() {
        let languages: Vec<_> = GRAMMARS
            .iter()
            .map(|grammar| (grammar.language, grammar.extension))
            .collect();
        assert_eq!(
            languages,
            [
                ("rust", None),
                ("python", None),
                ("typescript", None),
                ("typescript", Some("tsx")),
                ("javascript", None),
                ("go", None),
                ("c", None),
                ("cpp", None),
                ("java", None),
                ("shell", None),
                ("toml", None),
            ]
        );
    }

    #[test]
    fn every_shipped_query_compiles_and_uses_only_the_vocabulary() {
        assert!(!GRAMMARS.is_empty());
        for grammar in GRAMMARS {
            let config =
                TagsConfiguration::new(grammar.grammar.into(), &grammar.query.concat(), "")
                    .unwrap_or_else(|e| panic!("{}: {e}", grammar.crate_name));
            for capture in config.query.capture_names() {
                let (role, name) = if let Some(name) = capture.strip_prefix("definition.") {
                    (SymbolRole::Definition, name)
                } else if let Some(name) = capture.strip_prefix("reference.") {
                    (SymbolRole::Reference, name)
                } else {
                    continue;
                };
                assert!(
                    super::super::kind(name, role).is_some(),
                    "{}: @{capture}",
                    grammar.crate_name
                );
            }
        }
    }

    /// The packages of the workspace's Cargo.lock, by name.
    fn locked() -> BTreeMap<String, String> {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
        let lock = std::fs::read_to_string(path).unwrap();
        let mut packages = BTreeMap::new();
        let mut name = None;
        for line in lock.lines() {
            if let Some(value) = line.strip_prefix("name = ") {
                name = Some(value.trim_matches('"').to_owned());
            } else if let (Some(value), Some(name)) = (line.strip_prefix("version = "), name.take())
            {
                packages.insert(name, value.trim_matches('"').to_owned());
            }
        }
        packages
    }

    #[test]
    fn every_grammar_names_the_crate_and_version_cargo_locked() {
        assert!(!GRAMMARS.is_empty());
        let locked = locked();
        for grammar in GRAMMARS {
            assert_eq!(
                locked.get(grammar.crate_name).map(String::as_str),
                Some(grammar.version),
                "{}",
                grammar.crate_name
            );
        }
    }
}
