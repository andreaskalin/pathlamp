//! What is wrong with a command string, going by the commands as
//! `rpc.discover` of the binary describes them: the binary has every
//! extension. The command is not run.

mod common;

use pathlamp_command::parse_command_string;
use serde_json::{Value, json};

/// What stands for `{char}`, the key typed, which gives the parameter
/// whatever its value.
const TYPED: &str = "TYPED_KEY";

/// Values that a command takes and its schema does not list: aliases of
/// `forward` and `back`, which a schema made from the parameter type
/// leaves out. Each is a command, a parameter and a value.
const ALIASES: [(&str, &str, &str); 4] = [
    ("prompt.open", "direction", "backward"),
    ("prompt.edit", "direction", "backward"),
    ("prompt.edit", "direction", "next"),
    ("prompt.edit", "direction", "prev"),
];

fn run(args: &[&str]) -> Value {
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
fn fits(value: &Value, schema: &Value, root: &Value) -> bool {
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

/// What is wrong with the command string `command`, going by `methods`,
/// the `methods` of the discovery document.
fn faults(command: &str, methods: &[Value]) -> Vec<String> {
    let (name, params) = match parse_command_string(&command.replace("{char}", TYPED)) {
        Ok(parsed) => parsed,
        Err(error) => return vec![format!("does not parse: {error}")],
    };
    let Some(method) = methods.iter().find(|m| m["name"] == json!(name)) else {
        return vec![format!("no command `{name}`")];
    };
    let described = method["params"].as_array().unwrap();
    let given = params.as_object().unwrap();
    let mut faults = Vec::new();
    for param in described {
        let param_name = param["name"].as_str().unwrap();
        if param["required"] == true && !given.contains_key(param_name) {
            faults.push(format!("missing parameter `{param_name}`"));
        }
    }
    for (key, value) in given {
        match described.iter().find(|p| p["name"] == json!(key)) {
            None => faults.push(format!("no parameter `{key}`")),
            Some(param) if value != TYPED => {
                let schema = &param["schema"];
                let alias = ALIASES
                    .iter()
                    .any(|&(m, p, v)| m == name && p == key && value == v);
                if !alias && !fits(value, schema, schema) {
                    faults.push(format!("parameter `{key}` does not take {value}"));
                }
            }
            Some(_) => {}
        }
    }
    faults
}

#[test]
fn the_check_finds_what_a_binding_can_lack() {
    let discovery = run(&["rpc.discover"]);
    let methods = discovery["methods"].as_array().unwrap();
    for command in [
        "view.scroll unit=line count=-1",
        "view.answer answer=yes",
        "mark.set name={char}",
    ] {
        assert_eq!(faults(command, methods), [""; 0], "{command}");
    }
    for (command, fault) in [
        ("mark.set", "missing parameter `name`"),
        ("no.such", "no command `no.such`"),
        ("mark.set name=a nmae=a", "no parameter `nmae`"),
        (
            "view.scroll unit=mile",
            "parameter `unit` does not take \"mile\"",
        ),
    ] {
        assert_eq!(faults(command, methods), [fault], "{command}");
    }
}
