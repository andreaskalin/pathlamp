//! What is asked of the `codegraph` command line and how its `--json`
//! answer is read: the argument list, the identifier rule, the table
//! of kinds and the parse of `query`.

use codeless_index::Hint;
use codeless_index::codegraph::{LIMIT, is_identifier, kind_of, parse_query, query_args};
use codeless_model::{SymbolKind, SymbolRole};
use proptest::prelude::*;
use serde_json::json;

/// One element of `codegraph query --json`, as 1.6.2 prints it, with
/// the fields codeless does not read.
fn node(name: &str, kind: &str, file: &str, line: u64) -> serde_json::Value {
    json!({
        "node": {
            "id": format!("{kind}:{name}"),
            "kind": kind,
            "name": name,
            "qualifiedName": format!("a::{name}"),
            "filePath": file,
            "language": "rust",
            "startLine": line,
            "endLine": line + 2,
            "startColumn": 4,
            "endColumn": 1,
            "docstring": null,
            "signature": "fn x()",
            "visibility": "public",
            "isExported": true,
            "isAsync": false,
            "isStatic": false,
            "isAbstract": false,
            "returnType": null,
            "updatedAt": 1_700_000_000_000_u64,
        },
        "score": 99.5,
    })
}

#[test]
fn the_arguments_are_query_name_json_path_root_limit_and_nothing_else() {
    assert_eq!(
        query_args("dispatch", "/work/project"),
        Some(
            [
                "query",
                "dispatch",
                "--json",
                "--path",
                "/work/project",
                "--limit",
                "200"
            ]
            .map(String::from)
            .to_vec()
        )
    );
    assert_eq!(LIMIT, 200);
}

#[test]
fn a_name_that_is_not_an_identifier_has_no_arguments() {
    for name in [
        "", "a b", "--json", "a-b", "x;y", "a.b", "a\n", "naïve", "$(x)", "-h",
    ] {
        assert_eq!(query_args(name, "/p"), None, "{name:?}");
        assert!(!is_identifier(name), "{name:?}");
    }
    for name in ["dispatch", "_x", "A1_b2", "7"] {
        assert!(is_identifier(name), "{name:?}");
        assert!(query_args(name, "/p").is_some(), "{name:?}");
    }
}

#[test]
fn a_name_starting_with_a_dash_never_reaches_the_arguments() {
    // `-` is not an identifier character, so an option cannot be smuggled in.
    assert_eq!(query_args("-rf", "/p"), None);
}

proptest! {
    #[test]
    fn only_identifiers_reach_the_arguments(name in ".{0,12}") {
        let args = query_args(&name, "/p");
        prop_assert_eq!(args.is_some(), is_identifier(&name));
        if let Some(args) = args {
            prop_assert!(name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            prop_assert_eq!(&args[1], &name);
        }
    }
}

#[test]
fn every_kind_seen_on_the_repository_maps_into_the_vocabulary() {
    let table = [
        ("class", SymbolKind::Class),
        ("constant", SymbolKind::Constant),
        ("enum", SymbolKind::Class),
        ("enum_member", SymbolKind::Constant),
        ("field", SymbolKind::Variable),
        ("function", SymbolKind::Function),
        ("interface", SymbolKind::Interface),
        ("method", SymbolKind::Method),
        ("module", SymbolKind::Module),
        ("namespace", SymbolKind::Module),
        ("property", SymbolKind::Variable),
        ("struct", SymbolKind::Class),
        ("trait", SymbolKind::Interface),
        ("type_alias", SymbolKind::Type),
        ("variable", SymbolKind::Variable),
    ];
    for (kind, expected) in table {
        assert_eq!(kind_of(kind), Some(expected), "{kind}");
    }
}

#[test]
fn files_imports_and_unknown_kinds_are_dropped() {
    for kind in [
        "file",
        "import",
        "export",
        "parameter",
        "",
        "Function",
        "something_new",
    ] {
        assert_eq!(kind_of(kind), None, "{kind:?}");
    }
}

#[test]
fn a_query_answer_becomes_definition_hints_without_a_column() {
    let text = json!([
        node("dispatch", "function", "src/main.rs", 73),
        node("dispatch", "method", "src/session.rs", 39),
    ])
    .to_string();
    assert_eq!(
        parse_query(&text),
        Ok(vec![
            Hint {
                path: "src/main.rs".to_owned(),
                line: 73,
                col: None,
                name: "dispatch".to_owned(),
                kind: SymbolKind::Function,
                role: SymbolRole::Definition,
            },
            Hint {
                path: "src/session.rs".to_owned(),
                line: 39,
                col: None,
                name: "dispatch".to_owned(),
                kind: SymbolKind::Method,
                role: SymbolRole::Definition,
            },
        ])
    );
}

#[test]
fn nodes_of_a_kind_that_is_no_symbol_are_dropped_and_the_rest_stay() {
    let text = json!([
        node("main.rs", "file", "src/main.rs", 1),
        node("dispatch", "import", "src/main.rs", 2),
        node("dispatch", "something_new", "src/main.rs", 3),
        node("dispatch", "function", "src/main.rs", 4),
    ])
    .to_string();
    let hints = parse_query(&text).unwrap();
    assert_eq!(hints.len(), 1);
    assert_eq!(hints[0].line, 4);
}

#[test]
fn no_match_is_an_empty_answer() {
    assert_eq!(parse_query("[]"), Ok(Vec::new()));
    assert_eq!(parse_query("  [ ]\n"), Ok(Vec::new()));
}

#[test]
fn unknown_fields_are_tolerated() {
    let mut item = node("dispatch", "function", "a.rs", 1);
    item["node"]["somethingNewIn2_0"] = json!({"deep": [1, 2, 3]});
    item["extra"] = json!(true);
    assert_eq!(parse_query(&json!([item]).to_string()).unwrap().len(), 1);
}

#[test]
fn text_that_is_not_the_expected_json_is_an_error_with_a_reason() {
    for text in [
        "",
        "✗ CodeGraph not initialized in /work/project\n",
        "not json at all",
        "{\"node\": {}}",
        "42",
        "null",
        "[1, 2]",
        "[{\"score\": 1}]",
        "[{\"node\": {\"name\": \"x\"}}]",
        "[{\"node\": {\"name\": 5, \"kind\": \"function\", \"filePath\": \"a\", \"startLine\": 1}}]",
        "[{\"node\": {\"name\": \"x\", \"kind\": \"function\", \"filePath\": \"a\", \"startLine\": -1}}]",
        "[{\"node\": {\"name\": \"x\", \"kind\": \"function\", \"filePath\": \"a\", \"startLine\": 0}}]",
        "[{\"node\": {\"name\": \"x\", \"kind\": \"function\", \"filePath\": \"a\", \"startLine\"",
    ] {
        let error = parse_query(text).expect_err(text);
        assert!(!error.is_empty(), "{text:?}");
    }
}

proptest! {
    #[test]
    fn parsing_never_panics(text in ".{0,200}") {
        let _ = parse_query(&text);
    }
}
