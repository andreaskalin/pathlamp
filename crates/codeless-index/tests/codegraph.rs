//! What is asked of the `codegraph` command line and how its `--json`
//! answer is read: the argument list, the identifier rule, the table
//! of kinds and the parse of `query`.

use codeless_index::Hint;
use codeless_index::codegraph::{
    Direction, LIMIT, calls_args, is_identifier, kind_of, parse_calls, parse_query, query_args,
};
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

/// One caller or callee of `codegraph callers|callees --json`: it has
/// no `updatedAt`, and `startLine` is the line of `fn`.
fn peer(name: &str, kind: &str, file: &str, line: u64) -> serde_json::Value {
    json!({
        "id": format!("{kind}:{name}:{line}"),
        "name": name,
        "kind": kind,
        "filePath": file,
        "startLine": line,
        "relationships": ["calls"],
    })
}

/// The whole output, as 1.6.2 prints it with the list under `key`.
fn calls_output(key: &str, peers: &[serde_json::Value], total: u64, truncated: bool) -> String {
    json!({
        "symbol": "dispatch",
        "targets": [{"name": "dispatch", "kind": "method", "filePath": "a.rs", "startLine": 1}],
        "ambiguous": false,
        "aggregation": "union",
        "filteredOut": 0,
        key: peers,
        "total": total,
        "truncated": truncated,
        "limit": 200,
        "definitions": [{"definition": {"name": "dispatch"}, key: peers, "edges": [], "total": total}],
    })
    .to_string()
}

#[test]
fn the_call_arguments_are_the_subcommand_name_json_path_root_limit() {
    for (direction, word) in [
        (Direction::Callers, "callers"),
        (Direction::Callees, "callees"),
    ] {
        assert_eq!(
            calls_args(direction, "dispatch", "/work/project"),
            Some(
                [
                    word,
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
    }
}

#[test]
fn a_name_that_is_no_identifier_is_given_to_no_call_subcommand() {
    for name in ["", "--json", "a b", "x;y", "dispatch.run", "a-b"] {
        assert_eq!(calls_args(Direction::Callers, name, "/p"), None, "{name:?}");
        assert_eq!(calls_args(Direction::Callees, name, "/p"), None, "{name:?}");
    }
}

#[test]
fn the_callers_of_the_top_level_list_are_definitions_with_no_column() {
    let peers = [
        peer("run_all", "function", "src/main.rs", 10),
        peer("handle", "method", "src/server.rs", 40),
    ];
    let listed = parse_calls(
        Direction::Callers,
        &calls_output("callers", &peers, 2, false),
    )
    .unwrap();
    assert_eq!(listed.unlisted, 0);
    assert_eq!(
        listed.hints,
        [
            Hint {
                path: "src/main.rs".to_owned(),
                line: 10,
                col: None,
                name: "run_all".to_owned(),
                kind: SymbolKind::Function,
                role: SymbolRole::Definition,
            },
            Hint {
                path: "src/server.rs".to_owned(),
                line: 40,
                col: None,
                name: "handle".to_owned(),
                kind: SymbolKind::Method,
                role: SymbolRole::Definition,
            },
        ]
    );
}

#[test]
fn the_callees_are_read_from_the_callees_list_and_not_from_the_callers() {
    let callees = [peer("step", "function", "a.rs", 3)];
    let other = [peer("who", "function", "a.rs", 9)];
    let mut output: serde_json::Value =
        serde_json::from_str(&calls_output("callees", &callees, 1, false)).unwrap();
    output["callers"] = json!(other);
    let listed = parse_calls(Direction::Callees, &output.to_string()).unwrap();
    assert_eq!(listed.hints.len(), 1);
    assert_eq!(listed.hints[0].name, "step");
    assert!(
        parse_calls(
            Direction::Callers,
            &calls_output("callees", &callees, 1, false)
        )
        .is_err()
    );
}

#[test]
fn a_cut_off_answer_counts_what_it_left_out_from_the_total() {
    let peers = [
        peer("a", "function", "a.rs", 1),
        peer("b", "function", "a.rs", 2),
    ];
    let cut = parse_calls(
        Direction::Callers,
        &calls_output("callers", &peers, 5, true),
    )
    .unwrap();
    assert_eq!(cut.hints.len(), 2);
    assert_eq!(cut.unlisted, 3);
    // A total beyond the list that is not marked cut off is not counted.
    let whole = parse_calls(
        Direction::Callers,
        &calls_output("callers", &peers, 5, false),
    )
    .unwrap();
    assert_eq!(whole.unlisted, 0);
    // A total below the list never counts a negative number.
    let odd = parse_calls(
        Direction::Callers,
        &calls_output("callers", &peers, 1, true),
    )
    .unwrap();
    assert_eq!(odd.unlisted, 0);
}

#[test]
fn a_call_node_of_a_kind_outside_the_table_is_left_out_and_an_empty_list_is_an_answer() {
    let peers = [
        peer("x", "import", "a.rs", 1),
        peer("y", "function", "a.rs", 2),
    ];
    let listed = parse_calls(
        Direction::Callers,
        &calls_output("callers", &peers, 2, false),
    )
    .unwrap();
    assert_eq!(listed.hints.len(), 1);
    let none = parse_calls(Direction::Callers, &calls_output("callers", &[], 0, false)).unwrap();
    assert_eq!(none.hints, []);
}

#[test]
fn the_not_found_text_and_anything_that_is_no_call_object_is_an_error() {
    for text in [
        "ℹ Symbol \"dispatch\" not found\n",
        "",
        "[]",
        "{}",
        "{\"callers\": 5}",
        "{\"callers\": [{\"name\": \"x\"}]}",
        "{\"callers\": [{\"name\": \"x\", \"kind\": \"function\", \"filePath\": \"a\", \"startLine\": 0}]}",
    ] {
        let error = parse_calls(Direction::Callers, text).expect_err(text);
        assert!(!error.is_empty(), "{text:?}");
    }
}

proptest! {
    #[test]
    fn parsing_calls_never_panics(text in ".{0,200}") {
        let _ = parse_calls(Direction::Callers, &text);
        let _ = parse_calls(Direction::Callees, &text);
    }
}
