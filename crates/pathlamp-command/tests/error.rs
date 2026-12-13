//! The `Error` type: codes, stable kinds and its JSON-RPC shape.

use pathlamp_command::{Error, code};
use serde_json::json;

#[test]
fn application_constructors_carry_their_code_and_kind() {
    let cases = [
        (Error::internal("doc.bug", "m"), code::INTERNAL, "doc.bug"),
        (
            Error::not_found("doc.no_file", "m"),
            code::NOT_FOUND,
            "doc.no_file",
        ),
        (
            Error::nothing_to_do("nav.no_history", "m"),
            code::NOTHING_TO_DO,
            "nav.no_history",
        ),
        (
            Error::not_permitted("fs.outside_root", "m"),
            code::NOT_PERMITTED,
            "fs.outside_root",
        ),
        (
            Error::unavailable("clip.off", "m"),
            code::UNAVAILABLE,
            "clip.off",
        ),
        (
            Error::cancelled("job.cancelled", "m"),
            code::CANCELLED,
            "job.cancelled",
        ),
        (
            Error::no_client("view.no_client", "m"),
            code::NO_CLIENT,
            "view.no_client",
        ),
    ];
    let codes: Vec<i32> = cases.iter().map(|(e, _, _)| e.code()).collect();
    assert_eq!(codes, [1000, 1001, 1002, 1003, 1004, 1005, 1006]);
    for (error, code, kind) in cases {
        assert_eq!(error.code(), code);
        assert_eq!(error.kind(), kind);
    }
}

#[test]
fn protocol_constructors_use_the_json_rpc_codes_and_rpc_kinds() {
    let parse = Error::parse_error("bad json");
    let request = Error::invalid_request("no method");
    let unknown = Error::unknown_method("nav.back");
    let params = Error::invalid_params("rpc.invalid_params", "missing `path`");
    assert_eq!((parse.code(), parse.kind()), (-32700, "rpc.parse_error"));
    assert_eq!(
        (request.code(), request.kind()),
        (-32600, "rpc.invalid_request")
    );
    assert_eq!(
        (unknown.code(), unknown.kind()),
        (-32601, "rpc.unknown_method")
    );
    assert_eq!(
        (params.code(), params.kind()),
        (-32602, "rpc.invalid_params")
    );
    assert!(unknown.message().contains("nav.back"));
}

#[test]
fn serialises_as_the_json_rpc_error_object() {
    let error = Error::nothing_to_do("nav.no_history", "history is empty");
    assert_eq!(
        serde_json::to_value(&error).unwrap(),
        json!({"code": 1002, "message": "history is empty", "data": {"kind": "nav.no_history"}})
    );
}

#[test]
fn extra_data_fields_sit_beside_the_kind() {
    let error = Error::invalid_params("search.invalid_pattern", "unclosed group")
        .with_data("offset", json!(4));
    assert_eq!(error.data("offset"), Some(&json!(4)));
    assert_eq!(
        serde_json::to_value(&error).unwrap()["data"],
        json!({"kind": "search.invalid_pattern", "offset": 4})
    );
}

#[test]
fn round_trips_through_json() {
    let error = Error::not_found("doc.no_file", "no such file").with_data("path", json!("a.md"));
    let back: Error = serde_json::from_value(serde_json::to_value(&error).unwrap()).unwrap();
    assert_eq!(back, error);
}

#[test]
fn a_kind_named_in_extra_data_cannot_replace_the_kind() {
    let error = Error::not_found("doc.no_file", "m").with_data("kind", json!("other"));
    assert_eq!(error.kind(), "doc.no_file");
    assert_eq!(
        serde_json::to_value(&error).unwrap()["data"]["kind"],
        json!("doc.no_file")
    );
}

#[test]
fn displays_code_kind_and_message() {
    let error = Error::not_found("doc.no_file", "no such file");
    assert_eq!(error.to_string(), "error 1001 (doc.no_file): no such file");
}

#[test]
fn request_too_large_is_minus_32600_with_its_own_kind() {
    let error = Error::request_too_large();
    assert_eq!(
        (error.code(), error.kind()),
        (-32600, "rpc.request_too_large")
    );
    assert!(error.message().contains("1048576"), "{}", error.message());
    assert_eq!(pathlamp_command::MAX_REQUEST_LINE, 1_048_576);
}
