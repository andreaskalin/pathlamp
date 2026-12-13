//! Rule files of the user's own: a set of rules in which a user's file
//! replaces the shipped file of its language, or adds a language.

use pathlamp_highlight::{
    Highlighter, RuleErrorKind, RuleSet, SymbolRole, SyntectHighlighter, resolve_language,
    shipped_rule_files,
};

const FUNCTIONS_ONLY: &str =
    "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n";

const RUST: &str = "struct Point;\nenum Shape {}\nfn area() {}\n";

fn definitions(set: &RuleSet, language: &str, text: &str) -> Vec<String> {
    let language = resolve_language(language).unwrap();
    let highlighter = SyntectHighlighter::new().with_rules(set.rules());
    let mut state = None;
    let mut names = Vec::new();
    for line in text.lines() {
        let highlighted = highlighter.highlight(language, line, state.as_ref());
        names.extend(
            highlighted
                .symbols
                .iter()
                .filter(|s| s.role == SymbolRole::Definition)
                .map(|s| s.name.clone()),
        );
        state = Some(highlighted.state);
    }
    names
}

#[test]
fn the_shipped_set_holds_every_shipped_file_as_it_is() {
    let set = RuleSet::shipped();
    for (language, text) in shipped_rule_files() {
        let id = resolve_language(language).unwrap();
        assert_eq!(set.text(id), Some(*text), "{language}");
        assert_eq!(set.origin(id), None, "{language}");
        assert!(set.has(id), "{language}");
    }
    assert_eq!(set.files().len(), shipped_rule_files().len());
}

#[test]
fn a_users_file_replaces_the_shipped_file_of_its_language_whole() {
    let rust = resolve_language("rust").unwrap();
    let all = definitions(&RuleSet::shipped(), "rust", RUST);
    assert_eq!(all, ["Point", "Shape", "area"]);

    let mut set = RuleSet::shipped();
    set.replace(rust, "/c/rules/rust.toml", FUNCTIONS_ONLY)
        .unwrap();
    assert_eq!(definitions(&set, "rust", RUST), ["area"]);
    assert_eq!(set.text(rust), Some(FUNCTIONS_ONLY));
    assert_eq!(set.origin(rust), Some("/c/rules/rust.toml"));
    assert_eq!(
        set.files().len(),
        shipped_rule_files().len(),
        "replaced, not added"
    );
}

#[test]
fn a_file_for_a_language_without_shipped_rules_adds_the_language() {
    let kotlin = resolve_language("kotlin").unwrap();
    let mut set = RuleSet::shipped();
    assert!(!set.has(kotlin));
    assert_eq!(set.text(kotlin), None);
    assert_eq!(
        definitions(&set, "kotlin", "fun main() {}\n"),
        Vec::<String>::new()
    );

    set.replace(kotlin, "k.toml", FUNCTIONS_ONLY).unwrap();
    assert!(set.has(kotlin));
    assert_eq!(definitions(&set, "kotlin", "fun main() {}\n"), ["main"]);
    assert_eq!(set.files().len(), shipped_rule_files().len() + 1);
}

#[test]
fn an_unknown_kind_is_reported_with_the_file_and_the_line_and_the_set_is_unchanged() {
    let rust = resolve_language("rust").unwrap();
    let mut set = RuleSet::shipped();
    let before = set
        .files()
        .iter()
        .map(|(l, t)| (*l, t.to_string()))
        .collect::<Vec<_>>();
    let text = "[[definition]]\nscope = \"entity.name.function\"\nkind = \"function\"\n\n[[definition]]\nscope = \"entity.name.struct\"\nkind = \"widget\"\n";
    let error = set.replace(rust, "/c/rules/rust.toml", text).unwrap_err();
    assert_eq!(error.file, "/c/rules/rust.toml");
    assert_eq!(error.line, 7);
    assert_eq!(error.kind, RuleErrorKind::UnknownKind("widget".into()));
    let after = set
        .files()
        .iter()
        .map(|(l, t)| (*l, t.to_string()))
        .collect::<Vec<_>>();
    assert_eq!(before, after);
    assert_eq!(set.origin(rust), None);
}

#[test]
fn the_files_are_by_language_whatever_order_they_were_given_in() {
    let (kotlin, lisp) = (
        resolve_language("kotlin").unwrap(),
        resolve_language("lisp").unwrap(),
    );
    let mut one = RuleSet::shipped();
    one.replace(kotlin, "a", FUNCTIONS_ONLY).unwrap();
    one.replace(lisp, "b", FUNCTIONS_ONLY).unwrap();
    let mut other = RuleSet::shipped();
    other.replace(lisp, "b", FUNCTIONS_ONLY).unwrap();
    other.replace(kotlin, "a", FUNCTIONS_ONLY).unwrap();
    assert_eq!(one.files(), other.files());
    let languages: Vec<&str> = one.files().iter().map(|(l, _)| *l).collect();
    assert!(languages.windows(2).all(|w| w[0] < w[1]), "{languages:?}");
}
