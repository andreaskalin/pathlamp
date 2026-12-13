//! The shipped rule file of awk, the worked example of a rule file: a
//! function, `if` and `for` look alike to the syntax, and the file
//! tells them apart.

use pathlamp_highlight::{
    Highlighter, SymbolRole, SyntectHighlighter, resolve_language, shipped_rule_files,
    shipped_rules,
};

const FIXTURE: &str = include_str!("../../../fixtures/code/functions.awk");

#[test]
fn awk_has_a_shipped_rule_file() {
    assert!(shipped_rule_files().iter().any(|(id, _)| *id == "awk"));
}

#[test]
fn the_outline_of_the_awk_fixture_is_its_three_functions_and_nothing_else() {
    let awk = resolve_language("awk").unwrap();
    let highlighter = SyntectHighlighter::new().with_rules(shipped_rules());
    let mut state = None;
    let mut names = Vec::new();
    for line in FIXTURE.lines() {
        let highlighted = highlighter.highlight(awk, line, state.as_ref());
        names.extend(
            highlighted
                .symbols
                .iter()
                .filter(|s| s.role == SymbolRole::Definition)
                .map(|s| s.name.clone()),
        );
        state = Some(highlighted.state);
    }
    assert_eq!(names, ["square", "total", "describe"]);
}

#[test]
fn the_calls_of_the_awk_fixture_are_references_to_its_functions() {
    let awk = resolve_language("awk").unwrap();
    let highlighter = SyntectHighlighter::new().with_rules(shipped_rules());
    let mut state = None;
    let mut calls = Vec::new();
    for line in FIXTURE.lines() {
        let highlighted = highlighter.highlight(awk, line, state.as_ref());
        calls.extend(
            highlighted
                .symbols
                .iter()
                .filter(|s| s.role == SymbolRole::Reference)
                .map(|s| s.name.clone()),
        );
        state = Some(highlighted.state);
    }
    assert_eq!(calls, ["describe", "square", "total"]);
}
