//! A hit opens its file, whatever the file is called: names that a link
//! target reads something into (`#`, `%XX`, `:LINE`), each with a file
//! of the shortened name beside it.

#![cfg(unix)]

use std::fs;
use std::path::PathBuf;

use pathlamp_core::Session;
use serde_json::{Value, json};

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A project (with `.git`) removed on drop.
struct Project {
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Project {
    fn new() -> Project {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-hit-")
            .tempdir()
            .unwrap();
        fs::create_dir_all(temp.path().join(".git")).unwrap();
        Project {
            root: fs::canonicalize(temp.path()).unwrap(),
            _temp: temp,
        }
    }

    fn write(&self, file: &str, content: &str) {
        let path = self.root.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, file: &str) -> String {
        self.root.join(file).to_string_lossy().into_owned()
    }
}

#[test]
fn a_markdown_link_with_an_escaped_hash_sign_goes_to_the_heading() {
    let project = Project::new();
    project.write("index.md", "[go](c%23/a.md#my%2Dpart)\n");
    project.write("c#/a.md", "# A\n\ntext\n\n## My part\n");
    project.write("c", "shortened\n");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("index.md")}),
    );

    let links = call(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(links["links"][0]["broken"], false, "{links}");
    let followed = call(
        &mut session,
        "nav.follow",
        json!({"link": links["links"][0]["id"]}),
    );

    assert_eq!(followed["location"]["path"], project.path("c#/a.md"));
    assert_eq!(followed["location"]["pos"]["line"], 5);
}

/// What a link target could read something into, and the file of the
/// shortened name that lies beside it.
const NAMES: [(&str, &[&str]); 5] = [
    ("c#", &["c"]),
    ("a%20b.txt", &["a b.txt"]),
    ("a%23b", &["a", "a#b"]),
    ("app:8080", &["app"]),
    ("#L3", &["L3"]),
];

/// The files of [`NAMES`], each as a file under `files` and as a
/// directory under `dirs`, and the decoys. Line 3 of each file defines
/// `needle`.
fn hard_names() -> (Project, Vec<String>) {
    let project = Project::new();
    let mut wanted = Vec::new();
    for (name, decoys) in NAMES {
        for file in [format!("files/{name}"), format!("dirs/{name}/in.txt")] {
            project.write(&file, "x\ny\nfn needle() {}\n");
            wanted.push(file);
        }
        for decoy in decoys {
            project.write(&format!("files/{decoy}"), "x\ny\nz\n");
            project.write(&format!("dirs/{decoy}/in.txt"), "x\ny\nz\n");
        }
    }
    (project, wanted)
}

/// The id and the target of the first link on each line of the current
/// document, by the line's text.
fn links_by_line(session: &mut Session) -> Vec<(String, String)> {
    let text = call(session, "doc.text", json!({}))["text"]
        .as_str()
        .unwrap()
        .to_owned();
    let lines: Vec<&str> = text.split('\n').collect();
    call(session, "doc.links", json!({}))["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            let line = link["source"]["start"]["line"].as_u64().unwrap() as usize;
            (
                lines[line - 1].to_owned(),
                link["id"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// Follows `link`, checks where that went, and goes back to the list.
fn hit(session: &mut Session, link: &str, path: &str, line: Option<u64>) {
    let followed = call(session, "nav.follow", json!({"link": link}));
    assert_eq!(followed["location"]["path"], path, "{followed}");
    if let Some(line) = line {
        assert_eq!(followed["location"]["pos"]["line"], line, "{followed}");
    }
    call(session, "nav.back", json!({}));
}

/// The link of the line of the current document that `wanted` picks.
fn link_where(session: &mut Session, wanted: impl Fn(&str) -> bool) -> String {
    let links = links_by_line(session);
    links
        .iter()
        .find(|(line, _)| wanted(line))
        .unwrap_or_else(|| panic!("no such line: {links:?}"))
        .1
        .clone()
}

#[test]
fn enter_on_a_filtered_line_opens_the_file_at_the_line() {
    let (project, wanted) = hard_names();
    for file in wanted {
        let mut session = Session::new();
        let path = project.path(&file);
        call(
            &mut session,
            "search.filter_lines",
            json!({"path": path, "pattern": "needle"}),
        );
        let link = link_where(&mut session, |line| line.contains("needle"));
        hit(&mut session, &link, &path, Some(3));
    }
}

#[test]
fn enter_on_a_hit_of_a_project_search_opens_the_file_at_the_line() {
    let (project, wanted) = hard_names();
    let mut session = Session::new();
    let handle = call(
        &mut session,
        "search.tree",
        json!({"pattern": "needle", "path": project.root.to_str().unwrap()}),
    );
    session
        .wait_job(handle["job"].as_str().unwrap(), None)
        .unwrap();
    for file in &wanted {
        let path = project.path(file);
        // The file's line, then the line of its hit below it.
        let links = links_by_line(&mut session);
        let at = links
            .iter()
            .position(|(line, _)| line == file)
            .unwrap_or_else(|| panic!("{file}: {links:?}"));
        hit(&mut session, &links[at].1, &path, None);
        hit(&mut session, &links[at + 1].1, &path, Some(3));
    }
}

// The list of `sym.definition`; those of `sym.references`, `sym.callers`
// and `sym.callees` are made by the same function.
#[test]
fn enter_on_a_symbol_opens_the_file_at_the_line() {
    let (project, wanted) = hard_names();
    let tags: String = wanted
        .iter()
        .map(|file| format!("needle\t{file}\t3;\"\tf\n"))
        .collect();
    project.write("tags", &tags);
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("files/c")}),
    );
    let handle = call(&mut session, "sym.index", json!({}));
    session
        .wait_job(handle["job"].as_str().unwrap(), None)
        .unwrap();
    call(&mut session, "sym.definition", json!({"name": "needle"}));
    for file in &wanted {
        let link = link_where(&mut session, |line| {
            line.starts_with(&format!("{file}:3: "))
        });
        hit(&mut session, &link, &project.path(file), Some(3));
    }
}

#[test]
fn enter_on_an_entry_of_a_directory_listing_opens_that_entry() {
    let (project, _) = hard_names();
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("files")}),
    );
    for (name, _) in NAMES {
        let link = link_where(&mut session, |line| line == name);
        hit(
            &mut session,
            &link,
            &project.path(&format!("files/{name}")),
            None,
        );
    }
}

#[test]
fn enter_in_the_list_of_a_name_that_is_several_files_opens_the_file() {
    let (project, _) = hard_names();
    project.write("index.md", "see in.txt:3\n");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("index.md")}),
    );
    let link = link_where(&mut session, |line| line.contains("in.txt"));
    call(&mut session, "nav.follow", json!({"link": link}));
    for (name, _) in NAMES {
        let file = format!("dirs/{name}/in.txt");
        let link = link_where(&mut session, |line| line == file);
        hit(&mut session, &link, &project.path(&file), Some(3));
    }
}

// The list of several files on the command line: each as typed, and
// absolute.
#[test]
fn enter_on_a_file_of_the_command_lines_list_opens_it() {
    let (project, wanted) = hard_names();
    project.write("files/heading.md", "# A\n\n## Part\n");
    let mut session = Session::new();
    let mut entries: Vec<(String, String)> = wanted
        .iter()
        .flat_map(|file| {
            [(file.clone(), project.path(file)), {
                let typed = format!("{file}:3");
                let target = project.path(&typed);
                (typed, target)
            }]
        })
        .collect();
    entries.push(("part".to_owned(), project.path("files/heading.md#part")));
    session.open_list("results:args", &entries);
    for file in &wanted {
        let link = link_where(&mut session, |line| line == file);
        hit(&mut session, &link, &project.path(file), Some(1));
        let link = link_where(&mut session, |line| line == format!("{file}:3"));
        hit(&mut session, &link, &project.path(file), Some(3));
    }
    let link = link_where(&mut session, |line| line == "part");
    hit(
        &mut session,
        &link,
        &project.path("files/heading.md"),
        Some(3),
    );
}

// A directory whose name starts a path found by its end must not make
// the link a URL, or anything but a file.
#[test]
fn a_file_found_by_its_end_below_a_directory_with_a_colon_is_a_file() {
    let project = Project::new();
    let files = [
        ("x.md", "https:/evil.example/x.md"),
        ("y.md", "mailto:x.md/y.md"),
        ("z.md", "C:/z.md"),
    ];
    for (_, file) in files {
        project.write(file, "# found\n");
    }
    project.write("notes.md", "See x.md, y.md and z.md.\n");
    let mut session = Session::new();
    call(
        &mut session,
        "doc.open",
        json!({"path": project.path("notes.md")}),
    );

    let links = call(&mut session, "doc.links", json!({"check": true}));
    let links = links["links"].as_array().unwrap().clone();

    assert_eq!(links.len(), files.len(), "{links:?}");
    for (link, (_, file)) in links.iter().zip(files) {
        assert_eq!(link["target"], format!("./{file}"), "{link}");
        assert_eq!(link["broken"], false, "{link}");
        let followed = call(&mut session, "nav.follow", json!({"link": link["id"]}));
        assert_eq!(followed["kind"], "location", "{followed}");
        assert_eq!(followed["location"]["path"], project.path(file));
        call(&mut session, "nav.back", json!({}));
    }
}

#[test]
fn a_file_of_the_command_lines_list_that_is_not_there_keeps_its_line() {
    let project = Project::new();
    project.write("there.rs", "x\n");
    let mut session = Session::new();
    let entries: Vec<(String, String)> = ["missing.rs:3", "there.rs"]
        .map(|typed| (typed.to_owned(), project.path(typed)))
        .into();
    session.open_list("results:args", &entries);
    let links = call(&mut session, "doc.links", json!({}));
    assert_eq!(links["links"][0]["target"], project.path("missing.rs:3"));

    project.write("missing.rs", "1\n2\n3\n");

    let link = link_where(&mut session, |line| line == "missing.rs:3");
    hit(&mut session, &link, &project.path("missing.rs"), Some(3));
}

// A `#` before a separator is in the name of a directory, not a fragment.
#[test]
fn a_file_of_the_command_lines_list_that_is_not_there_is_not_cut_at_a_directory() {
    let project = Project::new();
    project.write("c", "shortened\n");
    let mut session = Session::new();
    let entries: Vec<(String, String)> = ["c#/gone.txt", "c"]
        .map(|typed| (typed.to_owned(), project.path(typed)))
        .into();
    session.open_list("results:args", &entries);

    let link = link_where(&mut session, |line| line == "c#/gone.txt");
    let error = session
        .dispatch("nav.follow", json!({"link": link}))
        .expect_err("there is no such file");

    assert_eq!(error.kind(), "nav.no_target");
    assert_eq!(
        error.message(),
        format!(
            "the target `{}` does not exist",
            project.path("c#/gone.txt")
        )
    );
}
