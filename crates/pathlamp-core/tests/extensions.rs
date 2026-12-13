//! The extension hook: commands a client registers on top of core's own.

use pathlamp_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_core::Session;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Deserialize, JsonSchema)]
struct Params {}

#[derive(Serialize, JsonSchema)]
struct Reply {
    answer: u32,
}

fn toy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "toy.answer",
            Layer::Primitive,
            Stability::Unstable,
            "Returns the answer.",
        ),
        |_: Params| Ok::<_, Error>(Reply { answer: 42 }),
    )
}

#[test]
fn an_extension_command_dispatches() {
    let mut session = Session::with_extensions(&[toy]);
    assert_eq!(
        session.dispatch("toy.answer", json!({})).unwrap(),
        json!({"answer": 42})
    );
}

#[test]
fn an_extension_command_appears_in_discovery_beside_core_commands() {
    let mut session = Session::with_extensions(&[toy]);
    let document = session.dispatch("rpc.discover", json!({})).unwrap();
    let names: Vec<&str> = document["methods"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"toy.answer"), "{names:?}");
    assert!(names.contains(&"rpc.ping"), "{names:?}");
}

#[test]
fn a_plain_session_has_no_extension_commands() {
    let mut session = Session::new();
    let error = session.dispatch("toy.answer", json!({})).unwrap_err();
    assert_eq!(error.code(), -32601);
}
