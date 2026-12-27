//! `search.tree` from a document in a directory the ignore rules leave
//! out: with the default `path` and `ignore` that directory is searched
//! too, named in the job's result as `also` and in the notice line.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(60);

/// A project with a `.git`, a tracked file, an `untracked/` folder
/// ignoring itself (`*`), a `node_modules` ignored by the root, and a
/// binary file in `untracked/`; each holds the word `needle`.
struct Project {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-search-reading-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        fs::create_dir_all(dir.join(".git")).unwrap();
        let project = Project {
            root: fs::canonicalize(&dir).unwrap(),
            _temp: temp,
        };
        project.write(".gitignore", "node_modules/\n");
        project.write("tracked.md", "needle in tracked\n");
        project.write("untracked/.gitignore", "*\n");
        project.write("untracked/notes.md", "needle in notes\n");
        project.write("untracked/sub/more.md", "needle in more\n");
        project.write("node_modules/pkg/index.js", "needle in module\n");
        fs::write(
            project.root.join("untracked/blob.bin"),
            b"needle\0\0\x01\x02",
        )
        .unwrap();
        project
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn path(&self, name: &str) -> String {
        self.root.join(name).to_string_lossy().into_owned()
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Opens `reading`, searches for `needle` with `extra` parameters, and
/// gives the job's result and the paths of the files found.
fn search(project: &Project, reading: &str, extra: Value) -> (Value, Vec<String>, String) {
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path(reading)}),
    );
    let mut params = json!({"pattern": "needle"});
    for (key, value) in extra.as_object().unwrap() {
        params[key] = value.clone();
    }
    let handle = call(&mut session, "search.tree", params);
    let job = handle_job(&handle).unwrap().to_owned();
    let result = session.wait_job(&job, Some(TIMEOUT)).unwrap();
    let files = result["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["path"].as_str().unwrap().to_owned())
        .collect();
    let text = call(&mut session, "doc.text", json!({}));
    (result, files, text["text"].as_str().unwrap().to_owned())
}

#[test]
fn reading_an_ignored_folder_a_project_search_finds_it_and_the_tracked_files() {
    let project = Project::new();
    let (result, files, text) = search(&project, "untracked/notes.md", json!({}));
    assert_eq!(
        files,
        ["tracked.md", "untracked/notes.md", "untracked/sub/more.md"]
    );
    assert_eq!(result["also"], "untracked");
    assert!(text.contains("untracked"), "the notice names it: {text}");
    assert!(text.contains("also searched"), "the notice says so: {text}");
}

#[test]
fn reading_a_tracked_file_the_ignored_folder_is_not_searched() {
    let project = Project::new();
    let (result, files, text) = search(&project, "tracked.md", json!({}));
    assert_eq!(files, ["tracked.md"]);
    assert!(result.get("also").is_none(), "{result}");
    assert!(!text.contains("also searched"), "{text}");
}

#[test]
fn an_explicit_path_or_ignore_adds_nothing() {
    let project = Project::new();
    let (result, files, _) = search(
        &project,
        "untracked/notes.md",
        json!({"path": project.path("")}),
    );
    assert_eq!(files, ["tracked.md"]);
    assert!(result.get("also").is_none());
    let (result, files, _) = search(&project, "untracked/notes.md", json!({"ignore": true}));
    assert_eq!(files, ["tracked.md"]);
    assert!(result.get("also").is_none());
}

#[test]
fn a_sibling_ignored_folder_and_binary_files_are_not_searched() {
    let project = Project::new();
    let (_, files, _) = search(&project, "untracked/notes.md", json!({}));
    assert!(files.contains(&"untracked/notes.md".to_owned()));
    assert!(!files.iter().any(|f| f.starts_with("node_modules")));
    assert!(!files.iter().any(|f| f.ends_with("blob.bin")));
}

/// Rules that are more than the library makes one set of are held in
/// several, here too, where the rules of the three files are together.
/// Story tags-and-ignores-in-bounds.
#[test]
fn a_folder_is_ignored_whatever_else_the_ignore_files_have() {
    let many: String = (0..12_000).map(|n| format!("*x{n}*\n")).collect();
    let rule = "untracked/\n";
    for files in [
        vec![(".gitignore", format!("{rule}{many}"))],
        vec![(".ignore", format!("{many}{rule}"))],
        vec![
            (".git/info/exclude", many.clone()),
            (".gitignore", rule.to_owned()),
        ],
    ] {
        let project = Project::new();
        for (name, text) in &files {
            project.write(name, text);
        }
        // What makes the folder ignored is the rule alone.
        fs::remove_file(project.root.join("untracked/.gitignore")).unwrap();
        let (result, files_found, _) = search(&project, "untracked/notes.md", json!({}));
        let first = files[0].0;
        assert_eq!(result["also"], "untracked", "{first}");
        assert!(files_found.contains(&"untracked/sub/more.md".to_owned()));
    }
}
