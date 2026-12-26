//! `rpc.discover`, through `Session::dispatch`: the OpenRPC document
//! generated from the registry.

use pathlamp_command::{CommandSpec, Layer, Registry, Stability};
use pathlamp_core::Session;
use pathlamp_core::discovery::{self, API_VERSION};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

fn discover() -> Value {
    Session::new().dispatch("rpc.discover", json!({})).unwrap()
}

fn methods(document: &Value) -> &Vec<Value> {
    document["methods"].as_array().unwrap()
}

fn method<'a>(document: &'a Value, name: &str) -> &'a Value {
    methods(document)
        .iter()
        .find(|m| m["name"] == name)
        .unwrap_or_else(|| panic!("no method `{name}`"))
}

#[test]
fn document_is_openrpc_with_info_and_api_version() {
    let document = discover();
    assert_eq!(document["openrpc"], "1.3.2");
    assert_eq!(document["api_version"], API_VERSION);
    assert_eq!(document["info"]["title"], "pathlamp");
    assert_eq!(document["info"]["version"], API_VERSION);
}

#[test]
fn methods_are_every_command_sorted_by_name() {
    let document = discover();
    let names: Vec<&str> = methods(&document)
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "bookmark.delete",
            "bookmark.jump",
            "bookmark.list",
            "bookmark.set",
            "config.get",
            "config.list",
            "config.reload",
            "config.set",
            "config.sources",
            "config.toggle",
            "dir.collapse",
            "dir.enter",
            "dir.expand",
            "dir.filter",
            "dir.find",
            "dir.open",
            "dir.preview",
            "dir.sibling",
            "dir.sort",
            "dir.toggle_hidden",
            "dir.up",
            "doc.blocks",
            "doc.close",
            "doc.draw",
            "doc.info",
            "doc.links",
            "doc.list",
            "doc.open",
            "doc.outline",
            "doc.parse",
            "doc.reload",
            "doc.text",
            "events.subscribe",
            "events.unsubscribe",
            "fs.classify",
            "fs.list",
            "fs.resolve",
            "fs.root",
            "fs.stat",
            "git.blame",
            "git.diff",
            "git.show",
            "git.status",
            "help.open",
            "job.cancel",
            "job.list",
            "job.status",
            "job.wait",
            "keys.bind",
            "keys.effective",
            "keys.feed",
            "keys.lint",
            "keys.profile",
            "keys.unbind",
            "mark.delete",
            "mark.get",
            "mark.jump",
            "mark.list",
            "mark.set",
            "nav.back",
            "nav.breadcrumbs",
            "nav.follow",
            "nav.forward",
            "nav.goto",
            "nav.history",
            "nav.jump",
            "nav.update",
            "nav.visited",
            "prompt.complete",
            "rpc.discover",
            "rpc.ping",
            "search.abort",
            "search.accept",
            "search.clear",
            "search.files",
            "search.filter_lines",
            "search.headings",
            "search.history",
            "search.matches",
            "search.next",
            "search.prev",
            "search.recall",
            "search.start",
            "search.tree",
            "search.update",
            "session.close",
            "session.info",
            "session.list",
            "session.rename",
            "sym.callees",
            "sym.callers",
            "sym.definition",
            "sym.index",
            "sym.outline",
            "sym.references",
            "sym.rules",
            "sym.search",
            "text.fuzzy",
            "text.search",
            "user.changes",
            "user.follow",
            "user.open_editor",
            "user.open_with",
            "user.send",
            "user.send_kitty",
            "user.send_pane",
            "user.send_panes",
            "user.send_tmux",
            "user.send_wezterm",
            "user.send_zellij"
        ]
    );
}

#[test]
fn rpc_discover_describes_itself() {
    let document = discover();
    let own = method(&document, "rpc.discover");
    assert!(!own["description"].as_str().unwrap().is_empty());
    assert_eq!(own["result"]["schema"]["type"], "object");
}

#[test]
fn doc_parse_requires_a_path_parameter() {
    let document = discover();
    let parse = method(&document, "doc.parse");
    assert_eq!(parse["paramStructure"], "by-name");
    assert_eq!(parse["x-layer"], "primitive");
    assert_eq!(parse["x-stability"], "unstable");
    let params = parse["params"].as_array().unwrap();
    assert_eq!(params.len(), 1);
    assert_eq!(params[0]["name"], "path");
    assert_eq!(params[0]["required"], true);
    assert_eq!(params[0]["schema"]["type"], "string");
    assert_eq!(parse["x-params-schema"]["required"], json!(["path"]));
}

#[test]
fn optional_parameters_are_not_required() {
    let document = discover();
    let text = method(&document, "doc.text");
    let range = text["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["name"] == "range")
        .unwrap();
    assert_eq!(range["required"], false);
}

#[test]
fn every_method_is_complete_in_the_real_session() {
    let document = discover();
    for m in methods(&document) {
        let name = m["name"].as_str().unwrap();
        assert!(!m["description"].as_str().unwrap().is_empty(), "{name}");
        assert!(m["params"].is_array(), "{name}: params");
        assert!(m["x-params-schema"].is_object(), "{name}: params schema");
        assert!(m["result"]["schema"].is_object(), "{name}: result schema");
    }
    let session = Session::new();
    assert_eq!(
        discovery::check_complete(&discovery::build(session.registry())),
        Ok(())
    );
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct NoResult {}

fn fixture_registry(description: &str) -> Registry {
    let mut registry = Registry::new();
    registry
        .register(
            CommandSpec::new("fix.good", Layer::Primitive, Stability::Stable, "Fine."),
            |_: NoParams| Ok::<_, pathlamp_command::Error>(NoResult {}),
        )
        .unwrap();
    registry
        .register(
            CommandSpec::new("fix.bad", Layer::Primitive, Stability::Stable, description),
            |_: NoParams| Ok::<_, pathlamp_command::Error>(NoResult {}),
        )
        .unwrap();
    registry
}

#[test]
fn completeness_check_fails_for_an_empty_description() {
    let errors = discovery::check_complete(&discovery::build(&fixture_registry(""))).unwrap_err();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("fix.bad"), "{errors:?}");
}

#[test]
fn completeness_check_fails_for_a_blank_description() {
    assert!(discovery::check_complete(&discovery::build(&fixture_registry("  \n"))).is_err());
}

#[test]
fn completeness_check_passes_a_described_fixture() {
    assert_eq!(
        discovery::check_complete(&discovery::build(&fixture_registry("Described."))),
        Ok(())
    );
}

/// Follows every `$ref` in `value` within `root` (a self-contained schema).
fn assert_refs_resolve(value: &Value, root: &Value, what: &str) {
    match value {
        Value::Object(map) => {
            for (key, v) in map {
                if key == "$ref" {
                    let pointer = v
                        .as_str()
                        .unwrap()
                        .strip_prefix('#')
                        .unwrap_or_else(|| panic!("{what}: non-local ref {v}"));
                    assert!(root.pointer(pointer).is_some(), "{what}: dangling {v}");
                } else {
                    assert_refs_resolve(v, root, what);
                }
            }
        }
        Value::Array(items) => items
            .iter()
            .for_each(|v| assert_refs_resolve(v, root, what)),
        _ => {}
    }
}

#[test]
fn every_ref_resolves_within_its_own_schema() {
    let document = discover();
    let mut with_refs = 0;
    for m in methods(&document) {
        let name = m["name"].as_str().unwrap();
        for p in m["params"].as_array().unwrap() {
            assert_refs_resolve(&p["schema"], &p["schema"], name);
        }
        assert_refs_resolve(&m["x-params-schema"], &m["x-params-schema"], name);
        assert_refs_resolve(&m["result"]["schema"], &m["result"]["schema"], name);
        with_refs += m.to_string().matches("\"$ref\"").count();
    }
    assert!(with_refs > 0, "the check must meet at least one $ref");
}

#[test]
fn events_commands_are_listed_with_their_parameters() {
    let document = discover();
    let subscribe = method(&document, "events.subscribe");
    assert_eq!(subscribe["params"][0]["name"], "patterns");
    assert_eq!(subscribe["params"][0]["required"], true);
    let unsubscribe = method(&document, "events.unsubscribe");
    assert_eq!(unsubscribe["params"][0]["name"], "patterns");
    assert_eq!(unsubscribe["params"][0]["required"], false);
}
