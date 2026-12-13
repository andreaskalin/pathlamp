//! A directory document's entries say what they are (tui 12,
//! dir-entry-roles): each `line` block carries `entry`, and the link
//! covers the name only, through `Session::dispatch`.

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// `sub/` (with `inner/`, `a.txt`, `b.txt`), `other/`, `big.txt`, the
/// dotfile `.gitignore` and a file whose name imitates a failed folder.
fn project(name: &str) -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-dir-roles-{name}-"))
        .tempdir()
        .unwrap();
    let base = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir_all(base.join("sub").join("inner")).unwrap();
    fs::create_dir_all(base.join("other")).unwrap();
    fs::write(base.join("sub").join("a.txt"), "a").unwrap();
    fs::write(base.join("sub").join("b.txt"), "b").unwrap();
    fs::write(base.join("big.txt"), "x").unwrap();
    fs::write(base.join(".gitignore"), "target/\n").unwrap();
    (temp, base)
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

fn opened(name: &str) -> (tempfile::TempDir, Session, PathBuf) {
    let (dir, base) = project(name);
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    (dir, session, base)
}

/// Every block of the current document in line order, nested ones
/// after their parent.
fn flat_blocks(session: &mut Session) -> Vec<Value> {
    fn walk(blocks: &[Value], out: &mut Vec<Value>) {
        for block in blocks {
            out.push(block.clone());
            if let Some(children) = block["children"].as_array() {
                walk(children, out);
            }
        }
    }
    let blocks = call(session, "doc.blocks", json!({}));
    let mut out = Vec::new();
    walk(blocks["blocks"].as_array().unwrap(), &mut out);
    out
}

fn text(session: &mut Session) -> String {
    call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The `entry` of the block whose line is `line` in the document text.
fn entry_of(session: &mut Session, line: &str) -> Value {
    let lines: Vec<String> = text(session).split('\n').map(str::to_owned).collect();
    let index = lines
        .iter()
        .position(|l| l == line)
        .unwrap_or_else(|| panic!("no line {line:?} in {lines:?}"));
    flat_blocks(session)[index]["entry"].clone()
}

#[test]
fn each_entry_has_its_role_and_depth_and_an_open_folder_is_expanded() {
    let (_dir, mut session, base) = opened("roles");
    fs::write(base.join("sub").join("inner").join("deep.md"), "d").unwrap();
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub").join("inner")}),
    );
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("other")}),
    );
    assert_eq!(
        entry_of(&mut session, "sub/"),
        json!({"role": "directory", "depth": 0, "expanded": true})
    );
    assert_eq!(
        entry_of(&mut session, "other/"),
        json!({"role": "directory", "depth": 0, "expanded": true}),
        "an open folder with nothing in it is open"
    );
    assert_eq!(
        entry_of(&mut session, "  inner/"),
        json!({"role": "directory", "depth": 1, "expanded": true})
    );
    assert_eq!(
        entry_of(&mut session, "    deep.md"),
        json!({"role": "file", "depth": 2})
    );
    assert_eq!(
        entry_of(&mut session, "  a.txt"),
        json!({"role": "file", "depth": 1})
    );
    assert_eq!(
        entry_of(&mut session, "big.txt"),
        json!({"role": "file", "depth": 0})
    );
}

#[test]
fn a_dotfile_is_hidden() {
    let (_dir, mut session, _) = opened("hidden");
    call(&mut session, "dir.toggle_hidden", json!({"enabled": true}));
    assert_eq!(
        entry_of(&mut session, ".gitignore"),
        json!({"role": "file", "depth": 0, "hidden": true})
    );
}

#[test]
fn a_folder_that_cannot_be_listed_has_the_error_message() {
    let (_dir, mut session, base) = opened("error");
    fs::remove_dir_all(base.join("sub")).unwrap();
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    let line = text(&mut session)
        .split('\n')
        .find(|l| l.starts_with("sub/"))
        .unwrap()
        .to_owned();
    let entry = entry_of(&mut session, &line);
    assert_eq!(entry["role"], "directory");
    assert_eq!(entry["depth"], 0);
    assert!(entry.get("expanded").is_none(), "{entry}");
    let message = entry["error"].as_str().unwrap();
    assert!(!message.is_empty());
    assert_eq!(line, format!("sub/ [error: {message}]"));
}

/// Linux allows no `/` in a name: the name ends in U+2215 DIVISION
/// SLASH, which looks like the folder mark, and carries the text of an
/// error.
#[test]
fn a_file_named_like_a_failed_folder_is_a_file() {
    let (_dir, base) = project("odd");
    let odd = "odd\u{2215} [error: x]";
    fs::write(base.join(odd), "o").unwrap();
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": base}));
    assert_eq!(
        entry_of(&mut session, odd),
        json!({"role": "file", "depth": 0})
    );
    let links = call(&mut session, "doc.links", json!({}));
    let all = text(&mut session);
    let names: Vec<&str> = links["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|l| {
            let source = &l["source"];
            let start = source["start"]["offset"].as_u64().unwrap() as usize;
            let end = source["end"]["offset"].as_u64().unwrap() as usize;
            &all[start..end]
        })
        .collect();
    assert!(names.contains(&odd), "{names:?}");
}

#[test]
fn each_link_covers_the_name_only_and_the_text_is_as_before() {
    let (_dir, mut session, base) = opened("links");
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("sub")}),
    );
    fs::remove_dir_all(base.join("other")).unwrap();
    call(
        &mut session,
        "dir.expand",
        json!({"path": base.join("other")}),
    );
    let all = text(&mut session);
    let lines: Vec<&str> = all.split('\n').collect();
    let error = flat_blocks(&mut session)[0]["entry"]["error"].clone();
    let error = error.as_str().expect("other/ has an error");
    assert_eq!(lines[0], format!("other/ [error: {error}]"));
    assert_eq!(
        &lines[1..],
        ["sub/", "  inner/", "  a.txt", "  b.txt", "big.txt"]
    );
    let links = call(&mut session, "doc.links", json!({}));
    let links = links["links"].as_array().unwrap();
    assert_eq!(links.len(), lines.len(), "one link per entry");
    let covered: Vec<&str> = links
        .iter()
        .map(|l| {
            let source = &l["source"];
            let start = source["start"]["offset"].as_u64().unwrap() as usize;
            let end = source["end"]["offset"].as_u64().unwrap() as usize;
            &all[start..end]
        })
        .collect();
    assert_eq!(
        covered,
        ["other/", "sub/", "inner/", "a.txt", "b.txt", "big.txt"]
    );
    let targets: Vec<&str> = links
        .iter()
        .map(|l| l["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets[2], base.join("sub").join("inner").to_str().unwrap());
}
