//! The commands as `rpc.discover` describes them, read from the binary,
//! which has every extension.

use serde_json::Value;

use crate::common;

pub fn run(args: &[&str]) -> Value {
    let output = common::pathlamp().arg("run").args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Whether `value` fits `schema`, as far as the types, the choices and
/// the lower bounds say; `root` holds what a `$ref` points into.
pub fn fits(value: &Value, schema: &Value, root: &Value) -> bool {
    if let Some(reference) = schema["$ref"].as_str() {
        let target = root.pointer(reference.trim_start_matches('#'));
        return fits(value, target.expect("a `$ref` that resolves"), root);
    }
    for any in ["anyOf", "oneOf"] {
        if let Some(choices) = schema[any].as_array() {
            return choices.iter().any(|choice| fits(value, choice, root));
        }
    }
    if let Some(choices) = schema["enum"].as_array() {
        return choices.contains(value);
    }
    if let Some(constant) = schema.get("const") {
        return constant == value;
    }
    let is = |name: &str| match name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        other => panic!("unknown type `{other}`"),
    };
    let typed = match &schema["type"] {
        Value::String(name) => is(name),
        Value::Array(names) => names.iter().any(|name| is(name.as_str().unwrap())),
        _ => true,
    };
    let bounded = match (value.as_f64(), schema["minimum"].as_f64()) {
        (Some(value), Some(minimum)) => value >= minimum,
        _ => true,
    };
    typed && bounded
}
