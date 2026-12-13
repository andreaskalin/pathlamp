//! `keys.lint` passes with the keys of go to definition.

use pathlamp_core::Session;
use serde_json::json;

#[test]
fn keys_lint_passes_with_the_shipped_profiles() {
    let mut session = Session::new();
    let result = session.dispatch("keys.lint", json!({})).unwrap();
    assert_eq!(result["errors"], json!([]), "{result}");
}
