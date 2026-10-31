//! `codeless run doc.outline` and `codeless run sym.outline` on a source
//! file, as a black box: the Rust fixture's definitions, as headings and
//! as symbols.

use std::process::Command;

use serde_json::Value;

/// The Rust fixture of `scope-symbols`: its absolute path and its text.
fn fixture() -> (String, String) {
    let path = std::fs::canonicalize(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/code/symbols.rs"
    ))
    .unwrap()
    .to_string_lossy()
    .into_owned();
    let text = std::fs::read_to_string(&path).unwrap();
    (path, text)
}

/// `codeless run <method> path=<path>`: its result.
fn run(method: &str, path: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_codeless"))
        .arg("run")
        .arg(method)
        .arg(format!("path={path}"))
        .env_remove("CODELESS")
        .output()
        .unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{method}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

/// The `kind name` lines the fixture's comment header lists under
/// `Definitions:`, in source order.
fn listed(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map_while(|line| Some(line.strip_prefix("//")?.trim()))
        .skip_while(|line| *line != "Definitions:")
        .skip(1)
        .map_while(|line| {
            let (kind, name) = line.split_once(' ')?;
            Some((kind.to_owned(), name.to_owned()))
        })
        .collect()
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn doc_outline_of_the_rust_fixture_lists_its_definitions_as_headings() {
    let (path, text) = fixture();
    let listed = listed(&text);
    assert_eq!(listed.len(), 12, "the fixture's header");
    let result = run("doc.outline", &path);
    assert_eq!(result["complete"], true);
    let headings = result["headings"].as_array().unwrap();
    let found: Vec<(String, String)> = headings
        .iter()
        .map(|h| {
            (
                h["kind"].as_str().unwrap_or_default().to_owned(),
                h["text"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(found, listed, "the definitions, in source order");

    let mut after = 0;
    for heading in headings {
        let name = heading["text"].as_str().unwrap();
        assert_eq!(heading["level"], 1, "{name}");
        assert_eq!(heading["slug"], name, "no two definitions share a name");
        assert_eq!(heading["location"]["path"], path.as_str(), "{name}");
        let pos = &heading["location"]["pos"];
        let offset = pos["offset"].as_u64().unwrap() as usize;
        assert!(text[offset..].starts_with(name), "{name} at {offset}");
        assert!(offset >= after, "{name} is out of source order");
        after = offset + name.len();
        let line_start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
        assert_eq!(pos["line"], text[..offset].matches('\n').count() + 1);
        assert_eq!(pos["col"], offset - line_start + 1, "{name}");
    }
    let geometry = text.find("mod geometry").unwrap() + "mod ".len();
    assert_eq!(headings[0]["location"]["pos"]["offset"], geometry);
    let main = text.find("fn main").unwrap() + "fn ".len();
    assert_eq!(headings[11]["location"]["pos"]["offset"], main);
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn sym_outline_of_the_rust_fixture_gives_the_same_definitions_as_symbols() {
    let (path, _) = fixture();
    let result = run("sym.outline", &path);
    assert_eq!(result["source"], "scopes");
    assert_eq!(result["complete"], true);
    let symbols = result["symbols"].as_array().unwrap();
    let outline = run("doc.outline", &path);
    let headings = outline["headings"].as_array().unwrap();
    assert_eq!(symbols.len(), 12);
    assert_eq!(headings.len(), 12);
    for (symbol, heading) in symbols.iter().zip(headings) {
        assert_eq!(symbol["name"], heading["text"]);
        assert_eq!(symbol["kind"], heading["kind"], "{symbol}");
        assert_eq!(symbol["level"], heading["level"], "{symbol}");
        assert_eq!(symbol["location"], heading["location"], "{symbol}");
        assert!(symbol.get("extent").is_none(), "{symbol}");
    }
}

/// A fixture of `fixtures/code/`: its absolute path.
fn code(name: &str) -> String {
    std::fs::canonicalize(format!(
        "{}/../../fixtures/code/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
    .to_string_lossy()
    .into_owned()
}

/// `kind name level` of each entry of `entries`, named by `name`.
fn entries(entries: &Value, name: &str) -> Vec<String> {
    entries
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            format!(
                "{} {} {}",
                e["kind"].as_str().unwrap(),
                e[name].as_str().unwrap(),
                e["level"]
            )
        })
        .collect()
}

#[cfg(feature = "tree-sitter")]
#[test]
fn with_tree_sitter_a_python_files_methods_are_one_level_inside_their_classes() {
    let path = code("nested.py");
    let result = run("sym.outline", &path);
    assert_eq!(result["source"], "tree-sitter");
    let symbols = &result["symbols"];
    assert_eq!(
        entries(symbols, "name"),
        [
            "class Reader 1",
            "method __init__ 2",
            "method read 2",
            "class Writer 1",
            "method __init__ 2",
            "method write 2",
            "method close 2",
            "function main 1",
        ]
    );
    assert!(
        symbols
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s["extent"].is_object()),
        "{symbols}"
    );
    let outline = run("doc.outline", &path);
    assert_eq!(
        entries(&outline["headings"], "text"),
        entries(symbols, "name")
    );
}

#[cfg(feature = "tree-sitter")]
#[test]
fn with_tree_sitter_a_julia_file_is_read_by_the_scopes() {
    let result = run("sym.outline", &code("symbols.jl"));
    assert_eq!(result["source"], "scopes");
    assert_eq!(
        entries(&result["symbols"], "name"),
        [
            "constant UNIT 1",
            "type Shape 1",
            "class Point 1",
            "function norm 1",
            "macro twice 1",
        ]
    );
}

#[cfg(not(feature = "tree-sitter"))]
#[test]
fn without_tree_sitter_a_python_file_is_a_flat_list_read_by_the_scopes() {
    let result = run("sym.outline", &code("nested.py"));
    assert_eq!(result["source"], "scopes");
    let listed = entries(&result["symbols"], "name");
    assert_eq!(listed.len(), 8, "{listed:?}");
    assert!(
        listed.iter().all(|entry| entry.ends_with(" 1")),
        "{listed:?}"
    );
    let symbols = result["symbols"].as_array().unwrap();
    assert!(symbols.iter().all(|s| s.get("extent").is_none()));
}

/// The default build has tree-sitter: the feature is in the binary
/// crate's `default` list (P81).
#[test]
fn tree_sitter_is_a_default_feature_of_the_binary_crate() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let default = manifest
        .lines()
        .find(|line| line.trim_start().starts_with("default"))
        .unwrap_or("");
    assert_eq!(default.replace(' ', ""), r#"default=["tree-sitter"]"#);
}

#[cfg(feature = "tree-sitter")]
#[test]
fn with_tree_sitter_a_rust_file_is_read_by_tree_sitter() {
    let (path, _) = fixture();
    let result = run("sym.outline", &path);
    assert_eq!(result["source"], "tree-sitter");
}

#[cfg(not(feature = "tree-sitter"))]
#[test]
fn without_tree_sitter_a_rust_file_is_read_by_the_scopes() {
    let (path, _) = fixture();
    let result = run("sym.outline", &path);
    assert_eq!(result["source"], "scopes");
}
