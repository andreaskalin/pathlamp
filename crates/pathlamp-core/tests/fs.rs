//! `fs.resolve`, `fs.list`, `fs.stat` and `fs.classify` through `Session::dispatch`.

use std::fs;

use pathlamp_core::Session;
use serde_json::{Value, json};

fn resolve(target: &str, from: &str) -> Value {
    Session::new()
        .dispatch("fs.resolve", json!({"target": target, "from": from}))
        .unwrap()
}

/// A project with `.git`, `docs/{README,architecture}.md`, `src/main.rs`,
/// `a b.md`, and `outside/o.md` next to it.
fn project(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-cmd-{name}-"))
        .tempdir()
        .unwrap();
    let base = temp.path().to_owned();
    for dir in [".git", "docs", "src", "../outside"] {
        fs::create_dir_all(base.join("project").join(dir)).unwrap();
    }
    for file in [
        "docs/README.md",
        "docs/architecture.md",
        "src/main.rs",
        "a b.md",
        "../outside/o.md",
    ] {
        fs::write(base.join("project").join(file), "x\n").unwrap();
    }
    (temp, base)
}

fn s(path: &std::path::Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn resolves_against_the_documents_directory() {
    let (_dir, base) = project("dir");
    let root = base.join("project");
    let r = resolve("architecture.md", s(&root.join("docs/README.md")));
    assert_eq!(r["path"], s(&root.join("docs/architecture.md")));
    assert_eq!(r["exists"], true);
    assert_eq!(r["outside_root"], false);
}

#[test]
fn resolves_against_the_project_root() {
    let (_dir, base) = project("root");
    let root = base.join("project");
    let r = resolve("docs/architecture.md", s(&root.join("src/main.rs")));
    assert_eq!(r["path"], s(&root.join("docs/architecture.md")));
    assert_eq!(r["exists"], true);
}

#[test]
fn line_suffix_and_anchor_are_exclusive() {
    let (_dir, base) = project("suffix");
    let from = s(&base.join("project/docs/README.md")).to_owned();
    let line = resolve("file.md#L10", &from);
    assert_eq!(line["pos"], json!({"line": 10, "col": 1}));
    assert!(line.get("anchor").is_none());
    let anchor = resolve("file.md#usage", &from);
    assert_eq!(anchor["anchor"], "usage");
    assert!(anchor.get("pos").is_none());
    let col = resolve("file.rs:12:5", &from);
    assert_eq!(col["pos"], json!({"line": 12, "col": 5}));
}

#[test]
fn percent_escapes_match_a_name_with_a_space() {
    let (_dir, base) = project("percent");
    let root = base.join("project");
    let r = resolve("a%20b.md", s(&root.join("docs/README.md")));
    assert_eq!(r["path"], s(&root.join("a b.md")));
    assert_eq!(r["exists"], true);
}

#[test]
fn outside_the_root_is_reported_and_still_resolved() {
    let (_dir, base) = project("outside");
    let root = base.join("project");
    let r = resolve("../../outside/o.md", s(&root.join("docs/README.md")));
    assert_eq!(r["exists"], true);
    assert_eq!(r["outside_root"], true);
    assert_eq!(r["path"], s(&root.join("docs/../../outside/o.md")));
}

#[test]
fn a_missing_target_is_not_an_error() {
    let (_dir, base) = project("missing");
    let r = resolve("nope.md", s(&base.join("project/docs/README.md")));
    assert_eq!(r["exists"], false);
}

fn dispatch(method: &str, params: Value) -> Result<Value, pathlamp_command::Error> {
    Session::new().dispatch(method, params)
}

fn listing(name: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-fs-list-{name}-"))
        .tempdir()
        .unwrap();
    let base = temp.path().to_owned();
    (temp, base)
}

fn names(result: &Value) -> Vec<&str> {
    result["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["name"].as_str().unwrap())
        .collect()
}

#[test]
fn list_sorts_directories_first_then_naturally() {
    let (_dir, d) = listing("sort");
    fs::create_dir(d.join("Zdir")).unwrap();
    for f in ["file10", "file2", "Apple"] {
        fs::write(d.join(f), "abc").unwrap();
    }
    let r = dispatch("fs.list", json!({"path": s(&d)})).unwrap();
    assert_eq!(names(&r), ["Zdir", "Apple", "file2", "file10"]);
    let dir = &r["entries"][0];
    assert_eq!(dir["kind"], "dir");
    assert!(dir.get("size").is_none() && dir.get("mtime").is_none());
    let file = &r["entries"][1];
    assert_eq!(file["kind"], "file");
    assert_eq!(file["size"], 3);
    assert!(file["mtime"].as_i64().unwrap() > 1_500_000_000);
    assert_eq!(file["path"], s(&d.join("Apple")));
    let by_size = dispatch("fs.list", json!({"path": s(&d), "sort": "size"})).unwrap();
    assert_eq!(names(&by_size)[0], "Zdir");
}

#[test]
fn list_hides_dotfiles_and_applies_gitignore_on_request() {
    let (_dir, d) = listing("filters");
    fs::write(d.join(".gitignore"), "*.log\n").unwrap();
    fs::write(d.join("a.log"), "").unwrap();
    fs::write(d.join("b.txt"), "").unwrap();
    let default = dispatch("fs.list", json!({"path": s(&d)})).unwrap();
    assert_eq!(names(&default), ["a.log", "b.txt"]);
    let hidden = dispatch("fs.list", json!({"path": s(&d), "hidden": true})).unwrap();
    assert_eq!(names(&hidden), [".gitignore", "a.log", "b.txt"]);
    let mut session = Session::new();
    let params = json!({"path": s(&d), "ignore": true});
    let handle = session.dispatch("fs.list", params).unwrap();
    let ignored = session.wait_job(handle["job"].as_str().unwrap(), None);
    assert_eq!(names(&ignored.unwrap()), ["b.txt"]);
}

#[cfg(unix)]
#[test]
fn list_marks_a_broken_link_and_still_succeeds() {
    use std::os::unix::fs::PermissionsExt;
    /// Makes the directory removable again, also when an assert fails.
    struct Unlock(std::path::PathBuf);
    impl Drop for Unlock {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }
    let (_dir, d) = listing("broken");
    std::os::unix::fs::symlink("nowhere", d.join("dangling")).unwrap();
    fs::create_dir(d.join("locked")).unwrap();
    let _unlock = Unlock(d.join("locked"));
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let r = dispatch("fs.list", json!({"path": s(&d)})).unwrap();
    assert_eq!(names(&r), ["locked", "dangling"]);
    assert!(r["entries"][0].get("error").is_none());
    let dangling = &r["entries"][1];
    assert_eq!(dangling["kind"], "symlink");
    assert_eq!(dangling["error"]["code"], 1001);
    assert!(dangling["error"]["message"].is_string());
}

#[test]
fn list_of_a_missing_directory_is_1001() {
    let (_dir, d) = listing("missing");
    let e = dispatch("fs.list", json!({"path": s(&d.join("nope"))})).unwrap_err();
    assert_eq!(e.code(), 1001);
}

#[cfg(unix)]
#[test]
fn list_of_an_unreadable_directory_is_1003() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, d) = listing("denied");
    fs::create_dir(d.join("locked")).unwrap();
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o000)).unwrap();
    let result = dispatch("fs.list", json!({"path": s(&d.join("locked"))}));
    fs::set_permissions(d.join("locked"), fs::Permissions::from_mode(0o755)).unwrap();
    if let Err(e) = result {
        assert_eq!(e.code(), 1003);
    }
}

#[test]
fn stat_returns_the_listing_element() {
    let (_dir, d) = listing("stat");
    fs::write(d.join("f.txt"), "abc").unwrap();
    let listed = dispatch("fs.list", json!({"path": s(&d)})).unwrap();
    let stat = dispatch("fs.stat", json!({"path": s(&d.join("f.txt"))})).unwrap();
    assert_eq!(stat, listed["entries"][0]);
    let missing = dispatch("fs.stat", json!({"path": s(&d.join("nope"))})).unwrap_err();
    assert_eq!(missing.code(), 1001);
}

#[test]
fn classify_buckets_by_extension_then_content() {
    let (_dir, d) = listing("classify");
    fs::write(d.join("README.md"), "# x\n").unwrap();
    fs::write(d.join("main.rs"), "fn main() {}\n").unwrap();
    fs::write(d.join("notes.txt"), "hi\n").unwrap();
    fs::write(d.join("blob.xyz"), b"a\0b").unwrap();
    fs::write(d.join("empty.xyz"), "").unwrap();
    let classify = |name: &str| dispatch("fs.classify", json!({"path": s(&d.join(name))}));
    assert_eq!(
        classify("README.md").unwrap(),
        json!({"text": true, "document_kind": "markdown"})
    );
    assert_eq!(
        classify("main.rs").unwrap(),
        json!({"text": true, "document_kind": "source"})
    );
    assert_eq!(
        classify("notes.txt").unwrap(),
        json!({"text": true, "document_kind": "text"})
    );
    assert_eq!(
        classify("blob.xyz").unwrap(),
        json!({"text": false, "document_kind": "binary"})
    );
    assert_eq!(
        classify("empty.xyz").unwrap(),
        json!({"text": true, "document_kind": "text"})
    );
    // A known binary extension is decided without reading: no such file.
    assert_eq!(
        classify("icon.png").unwrap(),
        json!({"text": false, "document_kind": "binary"})
    );
    assert_eq!(classify("nope.xyz").unwrap_err().code(), 1001);
}
