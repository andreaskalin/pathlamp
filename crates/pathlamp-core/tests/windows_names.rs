//! The commands on Windows in a project whose path is plain and whose
//! files have names a plain path does not give: `a.`, which Windows
//! reads as `a`, `con`, the console, and long paths. Each is found, read
//! and reported as the one file it is. These tests only exist on
//! Windows, and run on the Windows CI job.
#![cfg(windows)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_platform::paths;
use serde_json::{Value, json};

/// How long a test waits: a file taken for the console is read until
/// somebody types.
const WAIT: Duration = Duration::from_secs(30);

/// A project, removed on drop.
struct Project {
    /// In the extended form, in which any file can be made.
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("cl-names-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap();
        fs::create_dir(root.join(".git")).unwrap();
        Project { root, _temp: temp }
    }

    /// Writes `file` and gives its canonical path.
    fn write(&self, file: &str, text: &str) -> String {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        canonical(&path)
    }

    /// The canonical path of the project: a plain one.
    fn plain(&self) -> String {
        let root = canonical(&self.root);
        assert!(!root.starts_with(r"\\?\"), "{root}");
        root
    }
}

fn canonical(path: &Path) -> String {
    paths::canonicalize(path).unwrap().to_str().unwrap().into()
}

/// A file whose plain path is too long for Windows.
fn long(name: &str) -> String {
    ["d".repeat(150), "e".repeat(150), name.to_owned()].join(r"\")
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// The result of the job `method` starts with `params`.
fn job(session: &mut Session, method: &str, params: Value) -> Value {
    let handle = call(session, method, params);
    let job = handle["job"].as_str().unwrap().to_owned();
    session
        .wait_job(&job, Some(WAIT))
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Runs `test`, which must end within [`WAIT`].
#[track_caller]
fn bounded(test: impl FnOnce() + Send + 'static) {
    let (sender, receiver) = mpsc::channel();
    let test = thread::spawn(move || {
        // Dropped, and so told, also when the test panics.
        let _sender: mpsc::Sender<()> = sender;
        test();
    });
    match receiver.recv_timeout(WAIT * 2) {
        Err(mpsc::RecvTimeoutError::Timeout) => panic!("it did not end in time"),
        _ => test.join().unwrap(),
    }
}

/// The path of the current document and its text.
fn shown(session: &mut Session) -> (String, String) {
    let info = call(session, "doc.info", json!({}));
    let text = call(session, "doc.text", json!({}));
    (
        info["path"].as_str().unwrap().to_owned(),
        text["text"].as_str().unwrap().trim_end().to_owned(),
    )
}

#[test]
fn a_typed_name_is_the_file_of_that_name() {
    bounded(|| {
        let project = Project::new();
        let document = project.write(r"docs\doc.md", "# Doc\n");
        project.write(r"docs\a", "the other\n");
        project.write("b", "the other\n");
        // Beside the document, and under the root.
        for (file, typed) in [
            (r"docs\a.", "a."),
            (r"docs\con", "con"),
            (r"docs\aux.md", "./aux.md"),
            ("b.", "b."),
            ("prn", "prn"),
        ] {
            let path = project.write(file, typed);
            let mut session = Session::new();
            call(&mut session, "doc.open", json!({"path": document}));
            call(&mut session, "nav.goto", json!({"path": typed}));
            assert_eq!(shown(&mut session), (path, typed.to_owned()));
        }
    });
}

#[test]
fn the_entries_of_a_directory_open_as_themselves() {
    bounded(|| {
        let project = Project::new();
        let files = ["a", "a.", "aux.md", "con"].map(|name| (project.write(name, name), name));
        let mut session = Session::new();
        for (line, (path, name)) in files.iter().enumerate() {
            call(&mut session, "dir.open", json!({"path": project.plain()}));
            call(&mut session, "nav.update", json!({"line": line + 1}));
            call(&mut session, "dir.enter", json!({}));
            assert_eq!(shown(&mut session), (path.clone(), (*name).to_owned()));
        }
        call(&mut session, "doc.open", json!({"path": files[0].0}));
        for (path, name) in &files[1..] {
            call(&mut session, "dir.sibling", json!({"direction": "next"}));
            assert_eq!(shown(&mut session), (path.clone(), (*name).to_owned()));
        }
    });
}

#[test]
fn a_directory_expanded_by_a_relative_path_is_the_one_listed() {
    let project = Project::new();
    project.write(r"sub\inner\in.md", "");
    project.write(r"sub\inner.\dot.md", "");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": project.plain()}));
    for (typed, names) in [
        ("sub", vec!["sub/", "  inner/", "  inner./"]),
        (
            "sub/inner",
            vec!["sub/", "  inner/", "    in.md", "  inner./"],
        ),
        (
            "sub/inner.",
            vec!["sub/", "  inner/", "    in.md", "  inner./", "    dot.md"],
        ),
    ] {
        call(&mut session, "dir.expand", json!({"path": typed}));
        for _ in 0..2 {
            let text = call(&mut session, "doc.text", json!({}));
            let shown: Vec<&str> = text["text"].as_str().unwrap().lines().collect();
            assert_eq!(shown, names, "{typed}");
            // Listed afresh, it is as it was.
            call(&mut session, "dir.sort", json!({"by": "name"}));
        }
    }
}

/// The open document and the index name a file alike.
#[test]
fn a_symbol_in_a_file_with_a_long_path_is_found_once() {
    let project = Project::new();
    let cache = tempfile::tempdir().unwrap();
    for file in [long("deep.rs"), "aux.rs".to_owned(), "plain.rs".to_owned()] {
        let path = project.write(&file, "fn dispatch() {}\n");
        let mut session = Session::new();
        session.set_cache_dir(Some(cache.path().join("pathlamp")));
        call(&mut session, "doc.open", json!({"path": path}));
        call(&mut session, "sym.outline", json!({"path": path}));
        job(&mut session, "sym.index", json!({"path": project.plain()}));
        let found = call(&mut session, "sym.search", json!({"name": "dispatch"}));
        let found: Vec<&str> = found["symbols"]
            .as_array()
            .unwrap()
            .iter()
            .map(|symbol| symbol["location"]["path"].as_str().unwrap())
            .collect();
        assert_eq!(found, [path.as_str()]);
        fs::remove_file(path).unwrap();
    }
}

/// The feed knows the changed file for the open document: it gives the
/// line its reload found.
#[test]
fn a_change_to_an_open_document_with_a_long_path_has_its_line() {
    let project = Project::new();
    let path = project.write(&long("deep.md"), "one\n\ntwo\n\nthree\n");
    let mut session = Session::new();
    let (woken, wakes) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = woken.send(());
    });
    call(&mut session, "doc.open", json!({"path": path}));
    let events = session.registry().bus().subscribe("user.changed");
    call(&mut session, "user.changes", json!({"state": "start"}));
    let give_up = Instant::now() + WAIT;
    loop {
        // `start` changes nothing in a feed that runs.
        let feed = call(&mut session, "user.changes", json!({"state": "start"}));
        if feed["scanning"] == false {
            assert_eq!(feed.get("unwatched"), None, "{feed}");
            break;
        }
        assert!(Instant::now() < give_up, "the walk did not end");
        thread::sleep(Duration::from_millis(5));
    }
    fs::write(&path, "one\n\ntwo\n\nthree, changed\n").unwrap();
    let event = loop {
        session.collect_jobs();
        if let Some(event) = events.try_iter().next() {
            break event.data;
        }
        assert!(Instant::now() < give_up, "no event of the change");
        let _ = wakes.recv_timeout(Duration::from_millis(50));
    };
    assert_eq!(event, json!({"path": path, "kind": "modified", "line": 5}));
}

#[test]
fn a_search_reads_every_file_by_its_own_name() {
    bounded(|| {
        let project = Project::new();
        for name in ["a", "a.", "aux.md", "con"] {
            project.write(name, &format!("needle in {name}\n"));
        }
        let mut session = Session::new();
        let result = job(
            &mut session,
            "search.tree",
            json!({"pattern": "needle in a.", "path": project.plain()}),
        );
        assert_eq!(
            result["files"],
            json!([{"path": "a.", "matches": 1}]),
            "{result}"
        );
        assert_eq!(result["searched"], 4, "{result}");
    });
}

#[test]
fn a_name_in_the_text_is_a_link_to_the_one_file_that_ends_with_it() {
    let project = Project::new();
    project.write(r"sub\x\aux.md", "# Aux\n");
    let notes = project.write("notes.md", "See x/aux.md.\n");
    let mut session = Session::new();
    let links = call(&mut session, "doc.links", json!({"path": notes}));
    assert_eq!(links["links"][0]["target"], "sub/x/aux.md", "{links}");
}

/// Nor is the console opened for a name that is nowhere.
#[test]
fn a_typed_name_that_is_nowhere_is_not_found() {
    bounded(|| {
        let project = Project::new();
        let document = project.write("doc.md", "# Doc\n");
        for open in [false, true] {
            for typed in ["con", "nul", "docs/con", "a."] {
                let mut session = Session::new();
                if open {
                    call(&mut session, "doc.open", json!({"path": document}));
                }
                let error = session
                    .dispatch("nav.goto", json!({"path": typed}))
                    .expect_err(typed);
                assert_eq!(error.code(), 1001, "{typed}: {error:?}");
            }
        }
    });
}

/// The directory of a file whose path is extended is the one that is
/// open, in its order.
#[test]
fn the_directory_of_a_file_with_an_extended_path_is_the_plain_one() {
    let project = Project::new();
    let largest = project.write("a.md", "# Largest\n");
    let file = project.write("aux.md", "# Aux\n");
    project.write("z.md", "#\n");
    let mut session = Session::new();
    call(&mut session, "dir.open", json!({"path": project.plain()}));
    call(&mut session, "dir.sort", json!({"by": "size"}));
    call(&mut session, "doc.open", json!({"path": file}));
    call(&mut session, "dir.sibling", json!({"direction": "next"}));
    assert_eq!(shown(&mut session).0, largest);
    call(&mut session, "doc.open", json!({"path": file}));
    call(&mut session, "dir.up", json!({}));
    let directory = (project.plain(), "z.md\naux.md\na.md".to_owned());
    assert_eq!(shown(&mut session), directory);
}

#[test]
fn a_typed_path_is_completed_in_the_directory_of_that_name() {
    bounded(|| {
        let project = Project::new();
        project.write(r"sub\other.md", "");
        project.write(r"sub.\in.md", "");
        project.write("con", "");
        let document = project.write("doc.md", "");
        let mut session = Session::new();
        call(&mut session, "doc.open", json!({"path": document}));
        for (typed, expected) in [
            ("su", vec!["sub./", "sub/"]),
            ("sub./", vec!["sub./in.md"]),
            ("co", vec!["con"]),
        ] {
            let line = format!("doc.open path={typed}");
            let cursor = line.len();
            let result = call(
                &mut session,
                "prompt.complete",
                json!({"line": line, "cursor": cursor}),
            );
            let mut found: Vec<&str> = result["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| word.as_str().unwrap().trim_start_matches("path="))
                .collect();
            found.sort_unstable();
            assert_eq!(found, expected, "{typed}");
        }
    });
}

#[test]
fn a_search_repeated_is_of_the_same_directory() {
    let project = Project::new();
    project.write(r"sub\other.md", "needle\n");
    project.write(r"sub.\in.md", "needle\n");
    let mut session = Session::new();
    let directory = canonical(&project.root.join("sub."));
    let params = json!({"pattern": "needle", "path": directory});
    let first = job(&mut session, "search.tree", params);
    assert_eq!(
        first["files"],
        json!([{"path": "sub./in.md", "matches": 1}])
    );
    // The project searched is the current document's.
    let document = project.write("doc.md", "");
    call(&mut session, "doc.open", json!({"path": document}));
    let again = job(&mut session, "search.recall", json!({"index": 0}));
    assert_eq!(again["files"], first["files"]);
}

#[test]
fn a_definition_beside_a_file_with_an_extended_path_comes_first() {
    let project = Project::new();
    let from = project.write("aux.rs", "fn main() { dispatch(); }\n");
    let elsewhere = project.write(r"b\b.rs", "fn dispatch() {}\n");
    let beside = project.write("zz.rs", "fn dispatch() {}\n");
    let mut session = Session::new();
    session.set_cache_dir(None);
    call(&mut session, "doc.open", json!({"path": from}));
    job(&mut session, "sym.index", json!({}));
    let found = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let found: Vec<&str> = found["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|symbol| symbol["location"]["path"].as_str().unwrap())
        .collect();
    assert_eq!(found, [beside, elsewhere]);
}

#[test]
fn a_configuration_file_is_the_one_of_its_name() {
    bounded(|| {
        let project = Project::new();
        let rules = project.write(r"rules\aux.toml", "");
        let queries = project.write(r"queries\rust.\tags.scm", "");
        project.write(r"profiles\b.toml", "");
        let loaded = load(ConfigSpec {
            file: Some(Path::new(&project.plain()).join("config.toml")),
            profiles: vec!["con".to_owned()],
            ..ConfigSpec::default()
        });
        let issues: Vec<(&str, &str)> = loaded
            .issues
            .iter()
            .map(|issue| (issue.file.to_str().unwrap(), issue.message.as_str()))
            .collect();
        let of = |path: &str| {
            issues
                .iter()
                .find(|(file, _)| *file == path)
                .unwrap_or_else(|| panic!("nothing of {path}: {issues:?}"))
                .1
        };
        assert!(of(&rules).contains("`aux`"), "{issues:?}");
        if pathlamp_index::READS_QUERIES {
            assert!(of(&queries).contains("`rust.`"), "{issues:?}");
        }
        let profile = format!(r"\\?\{}\profiles\con.toml", project.plain());
        assert!(of(&profile).contains("not found"), "{issues:?}");
    });
}

/// A drive letter for a directory, taken back on drop.
struct Drive(String);

impl Drive {
    /// The letter `subst` gives `directory`.
    fn of(directory: &str) -> Drive {
        let letter = ('G'..='Z')
            .rev()
            .map(|letter| format!("{letter}:"))
            .find(|drive| !Path::new(&format!(r"{drive}\")).exists())
            .expect("a free drive letter");
        let status = Command::new("subst").args([&letter, directory]).status();
        assert!(status.unwrap().success(), "subst {letter} {directory}");
        Drive(letter)
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        let _ = Command::new("subst").args([&self.0, "/D"]).status();
    }
}

/// `X:` alone is the current directory of that drive, not its root: the
/// canonical path is not looked for from there.
#[test]
fn a_file_is_inside_its_project_on_a_drive_that_stands_for_a_directory() {
    let project = Project::new();
    project.write(r"proj\.git\config", "");
    project.write(r"proj\doc.md", "# Doc\n");
    let other = project.write(r"proj\other.md", "# Other\n");
    let drive = Drive::of(&project.plain());
    let resolved = call(
        &mut Session::new(),
        "fs.resolve",
        json!({"target": other, "from": format!(r"{}\proj\doc.md", drive.0)}),
    );
    assert_eq!(resolved["exists"], true, "{resolved}");
    assert_eq!(resolved["outside_root"], false, "{resolved}");
}
