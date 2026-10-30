//! Queries of the user's own over the bundled ones: compiled from
//! text, errors as values, the bundled query kept where one is
//! refused.

use codeless_highlight::RuleSet;
#[cfg(feature = "tree-sitter")]
use codeless_index::Found;
use codeless_index::{QueryIssue, Sources, SymbolSource, UserQuery};

fn query(language: &str, text: &str) -> UserQuery {
    UserQuery {
        language: language.to_owned(),
        path: format!("/config/queries/{language}/tags.scm"),
        text: text.to_owned(),
    }
}

fn chosen(queries: &[UserQuery]) -> (Sources, Vec<QueryIssue>) {
    Sources::with_queries(RuleSet::shipped(), queries)
}

#[cfg(not(feature = "tree-sitter"))]
mod without_the_feature {
    use super::*;

    #[test]
    fn a_query_is_not_read_and_nothing_is_reported() {
        let (sources, issues) = chosen(&[query("rust", "(function_item) @definition.function")]);
        assert_eq!(issues, []);
        assert_eq!(sources.id(), Sources::shipped().id());
        assert_eq!(sources.query("rust"), None);
    }
}

#[cfg(feature = "tree-sitter")]
mod with_the_feature {
    use super::*;

    const RUST: &str = "struct Point { x: f64 }\n\nimpl Point {\n    fn norm(&self) -> f64 { 0.0 }\n}\n\nfn main() {}\n";

    fn names(found: Option<Vec<Found>>) -> Vec<String> {
        found.unwrap().into_iter().map(|f| f.name).collect()
    }

    const FUNCTIONS: &str = "(function_item name: (identifier) @name) @definition.function\n";

    #[test]
    fn a_query_replaces_the_bundled_one_wholly() {
        let (sources, issues) = chosen(&[query("rust", FUNCTIONS)]);
        assert_eq!(issues, []);
        assert_eq!(
            names(sources.symbols("a.rs", "rust", RUST)),
            ["norm", "main"],
            "no struct and no impl"
        );
        let (bundled, _) = chosen(&[]);
        let all = names(bundled.symbols("a.rs", "rust", RUST));
        assert!(all.contains(&"Point".to_owned()), "{all:?}");
    }

    #[test]
    fn the_id_follows_the_query() {
        let bundled = chosen(&[]).0.id();
        let own = chosen(&[query("rust", FUNCTIONS)]).0.id();
        let other = chosen(&[query(
            "rust",
            "(struct_item name: (type_identifier) @name) @definition.class",
        )])
        .0
        .id();
        assert_ne!(bundled, own);
        assert_ne!(own, other);
        assert_eq!(bundled, Sources::shipped().id());
    }

    #[test]
    fn a_query_that_does_not_compile_is_an_issue_and_the_bundled_one_stays() {
        let (sources, issues) = chosen(&[query("rust", "(function_item @definition.function")]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].language, "rust");
        assert_eq!(issues[0].path, "/config/queries/rust/tags.scm");
        assert!(!issues[0].reason.is_empty());
        assert_eq!(sources.id(), Sources::shipped().id());
        assert!(names(sources.symbols("a.rs", "rust", RUST)).contains(&"Point".to_owned()));
    }

    #[test]
    fn a_query_with_no_name_capture_is_an_issue_not_a_panic() {
        let (_, issues) = chosen(&[query("rust", "(function_item) @definition.function")]);
        assert_eq!(issues.len(), 1, "{issues:?}");
    }

    #[test]
    fn a_capture_outside_the_vocabulary_is_an_issue_naming_it() {
        let (sources, issues) = chosen(&[query(
            "rust",
            "(function_item name: (identifier) @name) @definition.widget\n",
        )]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert!(
            issues[0].reason.contains("definition.widget"),
            "{}",
            issues[0].reason
        );
        assert!(names(sources.symbols("a.rs", "rust", RUST)).contains(&"Point".to_owned()));
        let (_, issues) = chosen(&[query(
            "rust",
            "(call_expression function: (identifier) @name) @reference.gadget\n",
        )]);
        assert!(
            issues[0].reason.contains("reference.gadget"),
            "{}",
            issues[0].reason
        );
    }

    #[test]
    fn a_query_for_a_language_without_a_grammar_is_an_issue_and_changes_nothing() {
        let (sources, issues) =
            chosen(&[query("julia", "(function_definition) @definition.function")]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].language, "julia");
        assert!(issues[0].reason.contains("grammar"), "{}", issues[0].reason);
        assert_eq!(sources.id(), Sources::shipped().id());
        assert_eq!(sources.query("julia"), None);
    }

    #[test]
    fn one_bad_query_leaves_the_good_one_in_effect() {
        let (sources, issues) = chosen(&[
            query("python", "(function_definition name: (identifier) @name"),
            query("rust", FUNCTIONS),
        ]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(issues[0].language, "python");
        assert_eq!(
            names(sources.symbols("a.rs", "rust", RUST)),
            ["norm", "main"]
        );
    }

    #[test]
    fn query_reports_the_bundled_query_with_the_grammar() {
        let (sources, _) = chosen(&[]);
        let info = sources.query("rust").unwrap();
        assert_eq!(info.origin, None);
        assert_eq!(info.grammar, "tree-sitter-rust 0.24.2");
        assert!(info.text.contains("@definition.impl"), "ours is part of it");
        assert!(info.text.contains("@definition.function"));
        assert_eq!(sources.query("julia"), None);
        assert_eq!(sources.query("markdown"), None);
    }

    #[test]
    fn query_reports_the_users_text_and_path() {
        let (sources, _) = chosen(&[query("rust", FUNCTIONS)]);
        let info = sources.query("rust").unwrap();
        assert_eq!(
            info.origin.as_deref(),
            Some("/config/queries/rust/tags.scm")
        );
        assert_eq!(info.text, FUNCTIONS);
        assert_eq!(info.grammar, "tree-sitter-rust 0.24.2");
        let python = sources.query("python").unwrap();
        assert_eq!(python.origin, None);
    }

    /// The last query of a language is the one in effect, and the
    /// queries of other languages stay.
    #[test]
    fn a_second_query_for_a_language_replaces_the_first() {
        let structs = "(struct_item name: (type_identifier) @name) @definition.class";
        let python = "(function_definition name: (identifier) @name) @definition.function";
        let both = chosen(&[query("rust", structs), query("rust", FUNCTIONS)]).0;
        let last = chosen(&[query("rust", FUNCTIONS)]).0;
        assert_eq!(both.id(), last.id());
        assert_eq!(
            names(both.symbols("a.rs", "rust", RUST)),
            ["norm", "main"],
            "the last one is in effect"
        );
        let with_python = chosen(&[
            query("python", python),
            query("rust", structs),
            query("rust", FUNCTIONS),
        ])
        .0;
        let python_and_last = chosen(&[query("python", python), query("rust", FUNCTIONS)]).0;
        assert_eq!(with_python.id(), python_and_last.id());
        assert_ne!(with_python.id(), last.id(), "the python query stays");
    }

    #[test]
    fn a_refused_query_is_not_the_query_in_effect() {
        let (sources, _) = chosen(&[query("rust", "(function_item @definition.function")]);
        assert_eq!(sources.query("rust").unwrap().origin, None);
    }

    #[test]
    fn a_query_of_our_own_capture_definition_impl_labels_the_block() {
        let (sources, issues) = chosen(&[query(
            "rust",
            "(impl_item type: (_) @name) @definition.impl\n",
        )]);
        assert_eq!(issues, []);
        assert_eq!(names(sources.symbols("a.rs", "rust", RUST)), ["impl Point"]);
    }

    #[test]
    fn a_typescript_query_serves_tsx_files_too() {
        let (sources, issues) = chosen(&[query(
            "typescript",
            "(function_declaration name: (identifier) @name) @definition.function\n",
        )]);
        assert_eq!(issues, []);
        let ts = "function a() {}\nclass B {}\n";
        assert_eq!(names(sources.symbols("a.ts", "typescript", ts)), ["a"]);
        assert_eq!(names(sources.symbols("a.tsx", "typescript", ts)), ["a"]);
    }

    #[test]
    fn a_query_that_fits_one_typescript_grammar_but_not_the_other_is_refused() {
        // `jsx_element` exists in the TSX grammar only.
        let (sources, issues) =
            chosen(&[query("typescript", "(jsx_element) @definition.function\n")]);
        assert_eq!(issues.len(), 1, "{issues:?}");
        assert_eq!(sources.id(), Sources::shipped().id());
    }
}
