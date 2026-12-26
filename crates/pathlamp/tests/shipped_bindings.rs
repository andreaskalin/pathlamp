//! Every key of every shipped profile runs a command that exists, with
//! the parameters that command requires and with values its schema
//! takes. Nothing is run: the bindings are read with `keys.effective`
//! and the commands as `rpc.discover` describes them, both from the
//! binary, which has every extension.

mod common;

use std::path::Path;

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

/// The shipped profiles: the files beside `base.toml`, the layer under
/// each of them, and `labels.toml`, which binds nothing.
fn profiles() -> Vec<String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../pathlamp-keymap/profiles");
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "toml"))
        .map(|path| path.file_stem().unwrap().to_str().unwrap().to_owned())
        .filter(|name| name != "base" && name != "labels")
        .collect();
    names.sort();
    assert!(names.len() >= 3, "{names:?}");
    names
}

/// The key contexts: the sections of the key sheet of all of them.
fn contexts() -> Vec<String> {
    let sheet = run(&["keys.effective", "format=markdown"]);
    let contexts: Vec<String> = sheet["markdown"]
        .as_str()
        .unwrap()
        .lines()
        .filter_map(|line| line.strip_prefix("## "))
        .map(str::to_owned)
        .collect();
    assert!(contexts.len() >= 10, "{contexts:?}");
    contexts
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

#[test]
fn every_binding_of_every_shipped_profile_gives_its_command_what_it_requires() {
    let discovery = run(&["rpc.discover"]);
    let methods = discovery["methods"].as_array().unwrap();
    let contexts = contexts();
    let mut checked = 0;
    let mut faulty = Vec::new();
    for profile in profiles() {
        for context in &contexts {
            let asked = format!("context={context}");
            let effective = run(&["--keys", &profile, "keys.effective", &asked]);
            for binding in effective["bindings"].as_array().unwrap() {
                // What a context falls through to is checked as its own.
                if binding["context"] != json!(context) {
                    continue;
                }
                checked += 1;
                let command = binding["command"].as_str().unwrap();
                for fault in faults(command, methods) {
                    faulty.push(format!(
                        "{profile} / {context} / `{}`: `{command}`: {fault}",
                        binding["keys"].as_str().unwrap()
                    ));
                }
            }
        }
    }
    assert!(checked > 300, "only {checked} bindings were read");
    assert!(faulty.is_empty(), "\n{}", faulty.join("\n"));
}
