//! The grammars of the tree-sitter source and their tags queries.

use tree_sitter_language::LanguageFn;

/// One grammar: the language id it covers, the crate it comes from,
/// and its tags query.
pub(super) struct Grammar {
    /// The language id, as `codeless_source::detect_language` names it.
    pub(super) language: &'static str,
    /// The extension that picks this grammar over the language's
    /// first one (`tsx`); `None` for a language's first grammar.
    pub(super) extension: Option<&'static str>,
    /// The crate and its version, as Cargo.lock has them.
    pub(super) crate_name: &'static str,
    pub(super) version: &'static str,
    pub(super) grammar: LanguageFn,
    /// The tags query, in parts: compiled as one text.
    pub(super) query: &'static [&'static str],
}

/// The grammars, in the order of D6.
pub(super) const GRAMMARS: &[Grammar] = &[];

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use codeless_model::SymbolRole;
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
