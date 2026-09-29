//! Self-description: the OpenRPC document `rpc.discover` returns,
//! generated from what the registry already holds (names, layers,
//! stability, descriptions and the `schemars` schemas attached at
//! registration). Nothing here is hand-written JSON Schema.
//!
//! **`$ref` decision.** Every schema in the document is
//! self-contained. `schemars` puts shared types in a `$defs` table at
//! the root of a schema and refers to them as `#/$defs/Name`; a
//! parameter's descriptor takes one property out of the root, so it
//! carries a copy of that `$defs` table, and every `#/$defs/..`
//! reference resolves against the schema it appears in. Nothing is
//! hoisted to `components`.

use codeless_command::{CommandInfo, Registry};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::{Map, Value};

/// The version of the command API described by the document.
///
/// Pre-1.0: this value only records the current state, and any release
/// may break the API (per `docs/command-api.md`). Semantic versioning
/// starts at 1.0.
pub const API_VERSION: &str = "0.1.0";

const OPENRPC_VERSION: &str = "1.3.2";

/// The OpenRPC document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct Discovery {
    /// The OpenRPC version the document follows.
    pub openrpc: String,
    /// Title and version of the described API.
    pub info: Info,
    /// The version of the command API; pre-1.0, any release may break it.
    pub api_version: String,
    /// Every command, sorted by name.
    pub methods: Vec<Method>,
}

/// The `info` object of the document.
#[derive(Debug, Clone, Default, PartialEq, Serialize, JsonSchema)]
pub struct Info {
    pub title: String,
    pub version: String,
}

/// One command.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct Method {
    /// The command name, `namespace.verb`.
    pub name: String,
    /// What the command does.
    pub description: String,
    /// Always `by-name`: parameters are a JSON object.
    #[serde(rename = "paramStructure")]
    pub param_structure: String,
    /// One descriptor per parameter.
    pub params: Vec<ContentDescriptor>,
    /// The result.
    pub result: ContentDescriptor,
    /// The layer: `primitive`, `session` or `view`.
    #[serde(rename = "x-layer")]
    pub layer: String,
    /// The stability: `stable`, `unstable` or `internal`.
    #[serde(rename = "x-stability")]
    pub stability: String,
    /// The JSON Schema of the whole parameter object, for validating it in one go.
    #[serde(rename = "x-params-schema")]
    pub params_schema: Value,
}

/// An OpenRPC content descriptor: a named, typed value.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct ContentDescriptor {
    pub name: String,
    /// Whether the parameter must be given; omitted for results.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// A self-contained JSON Schema.
    pub schema: Value,
}

/// Builds the document from every command in `registry`.
pub fn build(registry: &Registry) -> Discovery {
    Discovery {
        openrpc: OPENRPC_VERSION.into(),
        info: Info {
            title: "codeless".into(),
            version: API_VERSION.into(),
        },
        api_version: API_VERSION.into(),
        methods: registry.commands().map(method).collect(),
    }
}

/// Checks that every method has a non-blank description, a parameter
/// schema and a result schema. Returns one message per problem.
pub fn check_complete(discovery: &Discovery) -> Result<(), Vec<String>> {
    let mut problems = Vec::new();
    for m in &discovery.methods {
        if m.description.trim().is_empty() {
            problems.push(format!("`{}` has no description", m.name));
        }
        if !m.params_schema.is_object() {
            problems.push(format!("`{}` has no parameter schema", m.name));
        }
        if !m.result.schema.is_object() {
            problems.push(format!("`{}` has no result schema", m.name));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems)
    }
}

fn method(info: &CommandInfo) -> Method {
    let schema = info.params_schema();
    let required: Vec<&str> = schema
        .get("required")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    let defs = schema.get("$defs");
    let params = schema
        .get("properties")
        .and_then(Value::as_object)
        .map(|properties| {
            properties
                .iter()
                .map(|(name, property)| ContentDescriptor {
                    name: name.clone(),
                    required: Some(required.contains(&name.as_str())),
                    schema: self_contained(property, defs),
                })
                .collect()
        })
        .unwrap_or_default();
    Method {
        name: info.name().into(),
        description: info.description().into(),
        param_structure: "by-name".into(),
        params,
        result: ContentDescriptor {
            name: "result".into(),
            required: None,
            schema: info.result_schema().clone(),
        },
        layer: word(info.layer()),
        stability: word(info.stability()),
        params_schema: schema.clone(),
    }
}

/// `property` with the `$defs` table of its parent schema when it
/// refers into it, so that its `#/$defs/..` references resolve.
fn self_contained(property: &Value, defs: Option<&Value>) -> Value {
    let mut schema: Map<String, Value> = property.as_object().cloned().unwrap_or_default();
    if let Some(defs) = defs.filter(|_| refers_to_defs(property)) {
        schema.insert("$defs".into(), defs.clone());
    }
    Value::Object(schema)
}

fn word(value: impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(Value::String(word)) => word,
        _ => String::new(),
    }
}

fn refers_to_defs(schema: &Value) -> bool {
    match schema {
        Value::Object(map) => map
            .iter()
            .any(|(key, v)| (key == "$ref" && v.is_string()) || refers_to_defs(v)),
        Value::Array(items) => items.iter().any(refers_to_defs),
        _ => false,
    }
}
