//! A name asked about in a results list is looked up in a project the
//! list is about, whatever project was indexed last.

mod sym_support;

use std::path::{Path, PathBuf};

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, write};

/// The list's project: `main` is not called and calls nothing.
const START_RS: &str = "fn main() {}\n";
const LIB_RS: &str = "\
fn helper() {
    one_leaf();
}

fn one_caller() {
    helper();
}
";

/// The project indexed afterwards, with the same names.
const OTHER_RS: &str = "\
fn main() {}

fn helper() {
    two_leaf();
}

fn two_caller() {
    helper();
}
";

/// The two projects in one scratch directory, and a session that shows a
/// file of the first and has indexed it.
fn projects(scratch: &Scratch) -> (Session, PathBuf) {
    let root = scratch.root();
    write(&root, "src/start.rs", START_RS);
    write(&root, "src/lib.rs", LIB_RS);
    write(&scratch.other_root(), "other.rs", OTHER_RS);
    let mut session = scratch.session();
    session.set_job_waker(|| {});
    index_root(&mut session, &root);
    call(
        &mut session,
        "doc.open",
        json!({"path": scratch.path("src/start.rs")}),
    );
    (session, root)
}

fn current(session: &mut Session) -> String {
    let info = call(session, "doc.info", json!({}));
    info["path"].as_str().unwrap().to_owned()
}

fn lines(session: &mut Session) -> Vec<String> {
    let text = call(session, "doc.text", json!({}));
    let text = text["text"].as_str().unwrap();
    text.lines().map(str::to_owned).collect()
}

/// The `sym.index` jobs so far, running or done.
fn index_jobs(session: &mut Session) -> Vec<String> {
    let jobs = call(session, "job.list", json!({}))["jobs"].clone();
    let jobs = jobs.as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "sym.index")
        .map(|job| job["job"].as_str().unwrap().to_owned())
        .collect()
}

/// Waits for the `sym.index` jobs started since `before` were all: whether
/// there is one. It may have ended by now, and then what was answered before
/// that is still not the whole answer.
fn waited_for_index(session: &mut Session, before: &[String]) -> bool {
    let mut started = index_jobs(session);
    started.retain(|job| !before.contains(job));
    for job in &started {
        session.wait_job(job, None).unwrap();
    }
    !started.is_empty()
}

/// What `method` with `params` answers once the project it asks in is
/// indexed: an index it started is waited for, and it is asked again, from
/// the list it made if it made one (without `line`, which was of the list
/// before).
fn answer(session: &mut Session, method: &str, mut params: Value) -> Value {
    let before = current(session);
    let jobs = index_jobs(session);
    let first = session.dispatch(method, params.clone());
    if !waited_for_index(session, &jobs) {
        return first.unwrap_or_else(|e| panic!("{method}: {e:?}"));
    }
    if current(session) != before {
        params.as_object_mut().unwrap().remove("line");
    }
    call(session, method, params)
}

/// Where the answer of `method` about `helper` points: `path:line` of each
/// candidate or entry, the path relative to its project.
fn places(session: &mut Session, root: &Path, method: &str, result: &Value) -> Vec<String> {
    if method == "sym.definition" {
        let candidates = result["candidates"].as_array().unwrap();
        return candidates
            .iter()
            .map(|symbol| {
                let path = Path::new(symbol["location"]["path"].as_str().unwrap());
                let path = path.strip_prefix(root).unwrap_or(path);
                format!("{}:{}", path.display(), symbol["location"]["pos"]["line"])
            })
            .collect();
    }
    lines(session)
        .iter()
        .map(|line| line.splitn(3, ':').take(2).collect::<Vec<_>>().join(":"))
        .collect()
}

/// What `method` about `helper` finds in the first project.
fn in_the_first(method: &str) -> &'static str {
    match method {
        "sym.definition" => "src/lib.rs:1",
        "sym.callees" => "src/lib.rs:2",
        _ => "src/lib.rs:6",
    }
}

/// A list of the first project, made and left current.
#[derive(Debug, Clone, Copy)]
enum List {
    /// A `sym.*` list with no entries.
    Empty(&'static str, &'static str),
    /// A search that matched nothing.
    EmptySearch,
    /// A `sym.*` list with entries and a notice line after them.
    Notice(&'static str),
}

/// Callers need the extents that only the tree-sitter grammars read, so
/// that list with a notice is made in a build with them.
const LISTS: &[List] = &[
    List::Empty("sym.callers", "main"),
    List::Empty("sym.callees", "main"),
    List::Empty("sym.references", "nosuch"),
    List::EmptySearch,
    List::Notice("sym.references"),
    #[cfg(feature = "tree-sitter")]
    List::Notice("sym.callers"),
];

/// Makes `list`, then indexes the other project; returns the parameters
/// that ask about `helper` there, on the notice line when it has one.
fn listed(session: &mut Session, scratch: &Scratch, list: List) -> Value {
    let mut params = json!({"name": "helper"});
    match list {
        List::Empty(method, name) => {
            let result = call(session, method, json!({"name": name}));
            assert_eq!(result["complete"], true, "{result}");
            let said = lines(session);
            assert!(
                said.len() == 1 && said[0].starts_with("no "),
                "{list:?}: {said:?}"
            );
        }
        List::EmptySearch => {
            let handle = call(
                session,
                "search.tree",
                json!({"pattern": "zzz", "path": scratch.root()}),
            );
            let job = handle["job"].as_str().unwrap();
            let result = session.wait_job(job, None).unwrap();
            assert_eq!(result["files"], json!([]), "{result}");
        }
        List::Notice(method) => {
            // More calls than a list holds: its last line says so.
            let calls = "    many();\n".repeat(201);
            let text = format!("fn lots() {{\n{calls}}}\n");
            write(&scratch.root(), "src/many.rs", &text);
            index_root(session, &scratch.root());
            call(session, method, json!({"name": "many"}));
            let said = lines(session);
            let last = said.last().unwrap();
            assert!(last.starts_with("not listed:"), "{list:?}: {last}");
            params["line"] = said.len().into();
        }
    }
    index_root(session, &scratch.other_root());
    params
}

fn asks_in_the_list_s_project(method: &str) {
    for &list in LISTS {
        let scratch = Scratch::new("list-project");
        let (mut session, root) = projects(&scratch);
        let params = listed(&mut session, &scratch, list);

        let result = answer(&mut session, method, params);

        let found = places(&mut session, &root, method, &result);
        assert_eq!(found, [in_the_first(method)], "{method} in {list:?}");
    }
}

#[test]
fn definition_in_a_list_with_no_link_on_the_line_asks_in_the_list_s_project() {
    asks_in_the_list_s_project("sym.definition");
}

#[test]
fn references_in_a_list_with_no_link_on_the_line_asks_in_the_list_s_project() {
    asks_in_the_list_s_project("sym.references");
}

#[cfg(feature = "tree-sitter")]
#[test]
fn callers_in_a_list_with_no_link_on_the_line_asks_in_the_list_s_project() {
    asks_in_the_list_s_project("sym.callers");
}

#[cfg(feature = "tree-sitter")]
#[test]
fn callees_in_a_list_with_no_link_on_the_line_asks_in_the_list_s_project() {
    asks_in_the_list_s_project("sym.callees");
}

/// As a key asks: no name and no line, the cursor on a word of the notice.
#[test]
fn the_word_under_the_cursor_in_an_empty_list_is_looked_up_in_the_list_s_project() {
    let scratch = Scratch::new("list-cursor");
    let (mut session, root) = projects(&scratch);
    call(&mut session, "sym.callers", json!({"name": "main"}));
    index_root(&mut session, &scratch.other_root());
    let col = lines(&mut session)[0].find("main").unwrap() + 1;
    call(
        &mut session,
        "nav.goto",
        json!({"path": "results:sym.callers:main", "line": 1, "col": col}),
    );

    let result = answer(&mut session, "sym.definition", json!({}));

    let found = places(&mut session, &root, "sym.definition", &result);
    assert_eq!(found, ["src/start.rs:1"]);
}

/// A project inside the first, which a question about a file of it is
/// asked in: the list is of that one.
#[test]
fn a_list_made_for_a_project_of_its_own_keeps_that_root() {
    let scratch = Scratch::new("list-own-root");
    let (mut session, root) = projects(&scratch);
    let nested = root.join("vendor");
    std::fs::create_dir_all(nested.join(".git")).unwrap();
    write(&nested, "v.rs", "fn vendored() {}\n");
    let file = nested.join("v.rs");
    call(
        &mut session,
        "sym.references",
        json!({"name": "nosuch", "path": file}),
    );
    index_root(&mut session, &scratch.other_root());
    let list = current(&mut session);

    assert_eq!(session.project_in_list(&list, 1), Some(nested));
}

/// A search in a folder of the first project that found nothing, then an
/// index of the other one. What `helper` is found in lies outside the
/// folder.
fn searched_a_subfolder(session: &mut Session, scratch: &Scratch) {
    write(&scratch.root(), "docs/note.md", "words\n");
    let handle = call(
        session,
        "search.tree",
        json!({"pattern": "zzz", "path": scratch.path("docs")}),
    );
    let job = handle["job"].as_str().unwrap();
    let result = session.wait_job(job, None).unwrap();
    assert_eq!(result["files"], json!([]), "{result}");
    index_root(session, &scratch.other_root());
}

fn asks_in_the_project_of_the_searched_folder(method: &str) {
    let scratch = Scratch::new("list-subfolder");
    let (mut session, root) = projects(&scratch);
    searched_a_subfolder(&mut session, &scratch);

    let result = answer(&mut session, method, json!({"name": "helper"}));

    let found = places(&mut session, &root, method, &result);
    assert_eq!(found, [in_the_first(method)], "{method}");
}

#[test]
fn definition_in_the_list_of_a_subfolder_search_asks_in_the_project() {
    asks_in_the_project_of_the_searched_folder("sym.definition");
}

#[test]
fn references_in_the_list_of_a_subfolder_search_asks_in_the_project() {
    asks_in_the_project_of_the_searched_folder("sym.references");
}

#[cfg(feature = "tree-sitter")]
#[test]
fn callers_in_the_list_of_a_subfolder_search_asks_in_the_project() {
    asks_in_the_project_of_the_searched_folder("sym.callers");
}

#[cfg(feature = "tree-sitter")]
#[test]
fn callees_in_the_list_of_a_subfolder_search_asks_in_the_project() {
    asks_in_the_project_of_the_searched_folder("sym.callees");
}

#[test]
fn the_project_in_the_list_of_a_subfolder_search_is_that_of_the_folder() {
    let scratch = Scratch::new("list-subfolder-project");
    let (mut session, root) = projects(&scratch);
    searched_a_subfolder(&mut session, &scratch);
    let list = current(&mut session);

    assert_eq!(session.project_in_list(&list, 1), Some(root));
}

/// The list of a question about a file of the other project, from a
/// document of the first, which is indexed last.
#[test]
fn a_name_asked_in_a_list_made_for_another_project_is_looked_up_there() {
    let scratch = Scratch::new("list-other-root");
    let (mut session, root) = projects(&scratch);
    let other = scratch.other_root();
    let jobs = index_jobs(&mut session);
    call(
        &mut session,
        "sym.references",
        json!({"name": "nosuch", "path": other.join("other.rs")}),
    );
    waited_for_index(&mut session, &jobs);
    index_root(&mut session, &root);

    let result = answer(&mut session, "sym.definition", json!({"name": "helper"}));

    let found = places(&mut session, &other, "sym.definition", &result);
    assert_eq!(found, ["other.rs:3"]);
}

/// A list of the matching lines of a file says that it is of the file's
/// directory, which is no project.
#[test]
fn the_project_in_a_list_of_the_matching_lines_of_a_file_is_that_of_the_file() {
    let scratch = Scratch::new("list-filter");
    let (mut session, root) = projects(&scratch);
    call(
        &mut session,
        "search.filter_lines",
        json!({"pattern": "zzz"}),
    );
    index_root(&mut session, &scratch.other_root());
    let list = current(&mut session);

    assert_eq!(session.project_in_list(&list, 1), Some(root.clone()));
    let result = answer(&mut session, "sym.definition", json!({"name": "helper"}));
    let found = places(&mut session, &root, "sym.definition", &result);
    assert_eq!(found, [in_the_first("sym.definition")]);
}
