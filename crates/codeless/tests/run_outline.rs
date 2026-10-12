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
fn doc_outline_of_the_rust_fixture_lists_its_definitions_as_headings() {
    let (path, text) = fixture();
    let listed = listed(&text);
    assert_eq!(listed.len(), 11, "the fixture's header");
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
    assert_eq!(headings[10]["location"]["pos"]["offset"], main);
}

#[test]
fn sym_outline_of_the_rust_fixture_gives_the_same_definitions_as_symbols() {
    let (path, _) = fixture();
    let result = run("sym.outline", &path);
    assert_eq!(result["source"], "scopes");
    assert_eq!(result["complete"], true);
    let symbols = result["symbols"].as_array().unwrap();
    let outline = run("doc.outline", &path);
    let headings = outline["headings"].as_array().unwrap();
    assert_eq!(symbols.len(), 11);
    assert_eq!(headings.len(), 11);
    for (symbol, heading) in symbols.iter().zip(headings) {
        assert_eq!(symbol["name"], heading["text"]);
        assert_eq!(symbol["kind"], heading["kind"], "{symbol}");
        assert_eq!(symbol["level"], heading["level"], "{symbol}");
        assert_eq!(symbol["location"], heading["location"], "{symbol}");
        assert!(symbol.get("extent").is_none(), "{symbol}");
    }
}
