//! JSON-RPC framing and the terminal-safe JSON encoding.

use codeless_core::Session;
use codeless_core::wire::{encode, handle_line};
use serde_json::{Value, json};

fn respond(line: &str) -> Option<Value> {
    let out = handle_line(&mut Session::new(), line)?;
    assert!(!out.contains('\n'), "one line per response: {out}");
    Some(serde_json::from_str(&out).unwrap())
}

#[test]
fn a_request_gets_a_result_with_its_id() {
    assert_eq!(
        respond(r#"{"jsonrpc":"2.0","id":1,"method":"rpc.ping","params":{}}"#),
        Some(json!({"jsonrpc": "2.0", "id": 1, "result": {}}))
    );
    assert_eq!(
        respond(r#"{"jsonrpc":"2.0","id":"a","method":"rpc.ping"}"#),
        Some(json!({"jsonrpc": "2.0", "id": "a", "result": {}}))
    );
}

#[test]
fn a_command_error_is_an_error_response_with_its_id() {
    let response = respond(r#"{"jsonrpc":"2.0","id":7,"method":"nav.back"}"#).unwrap();
    assert_eq!(response["id"], 7);
    assert_eq!(response["error"]["code"], -32601);
    assert_eq!(response["error"]["data"]["kind"], "rpc.unknown_method");
    assert!(response.get("result").is_none());
}

#[test]
fn malformed_json_is_minus_32700_with_null_id() {
    let response = respond(r#"{"jsonrpc":"2.0","id":1,"#).unwrap();
    assert_eq!(response["id"], Value::Null);
    assert_eq!(response["error"]["code"], -32700);
}

#[test]
fn a_non_request_is_minus_32600() {
    for (line, id) in [
        ("3", Value::Null),
        (r#""rpc.ping""#, Value::Null),
        (r#"{"id":2,"method":"rpc.ping"}"#, json!(2)),
        (r#"{"jsonrpc":"1.0","id":2,"method":"rpc.ping"}"#, json!(2)),
        (r#"{"jsonrpc":"2.0","id":3,"method":4}"#, json!(3)),
        (
            r#"{"jsonrpc":"2.0","id":{},"method":"rpc.ping"}"#,
            Value::Null,
        ),
    ] {
        let response = respond(line).unwrap();
        assert_eq!(response["error"]["code"], -32600, "{line}");
        assert_eq!(response["id"], id, "{line}");
    }
}

#[test]
fn a_notification_runs_without_a_response() {
    assert_eq!(respond(r#"{"jsonrpc":"2.0","method":"rpc.ping"}"#), None);
}

#[test]
fn a_batch_array_gets_an_array_of_responses() {
    let response = respond(
        r#"[{"jsonrpc":"2.0","id":1,"method":"rpc.ping"},{"jsonrpc":"2.0","method":"rpc.ping"},5]"#,
    )
    .unwrap();
    let responses = response.as_array().unwrap();
    assert_eq!(responses.len(), 2);
    assert_eq!(responses[0]["result"], json!({}));
    assert_eq!(responses[1]["error"]["code"], -32600);
    assert_eq!(respond("[]").unwrap()["error"]["code"], -32600);
    assert_eq!(respond(r#"[{"jsonrpc":"2.0","method":"rpc.ping"}]"#), None);
}

#[test]
fn encode_escapes_what_a_terminal_would_act_on() {
    let hostile = "a\u{1b}[31m\u{7f}\u{80}\u{9b}\u{9f}\u{202a}\u{202e}\u{2066}\u{2069}\u{200e}é語";
    let value = json!({ "text": hostile, hostile: [hostile] });
    let out = encode(&value);
    assert!(
        !out.chars()
            .any(|c| c.is_control()
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')),
        "{out:?}"
    );
    for escaped in ["\\u007f", "\\u009b", "\\u202e", "\\u2066"] {
        assert!(out.contains(escaped), "{escaped} in {out}");
    }
    assert!(
        out.contains("é語\u{200e}") || out.contains("\u{200e}é語"),
        "other text stays readable"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&out).unwrap(),
        value,
        "lossless"
    );
}

#[test]
fn invalid_utf8_is_minus_32700() {
    let line = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"rpc.ping\",\"x\":\"\xff\"}";
    let out = handle_line(&mut Session::new(), line).unwrap();
    let response: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(response["error"]["code"], -32700);
}
