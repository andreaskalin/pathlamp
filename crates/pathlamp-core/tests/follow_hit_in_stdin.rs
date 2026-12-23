//! `nav.follow` on a hit in standard input, in a results document made
//! from it, goes to that line of the `-` document: open, or closed since
//! (then opened again, as `doc.open` does), and whatever the working
//! directory holds under the name `-`.
//!
//! Each case runs in a child process: its standard input is a pipe (a
//! terminal is refused) and its working directory holds nothing, a file
//! or a directory named `-`.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_core::Session;
use serde_json::{Value, json};

const CHILD: &str = "PATHLAMP_TEST_STDIN_CHILD";
const LIMIT: Duration = Duration::from_secs(60);

/// Line 3 and line 40 hold `hit`.
fn lines() -> String {
    (1..=50)
        .map(|n| match n {
            3 | 40 => format!("row {n} hit\n"),
            _ => format!("row {n}\n"),
        })
        .collect()
}

/// A script with two definitions of `greet` and two calls of it, one of
/// them in `main`.
const SCRIPT: &str = "#!/usr/bin/env node\n\
    function greet() {}\n\n\
    function greet() {}\n\n\
    function main() {\n    greet();\n    greet();\n}\n";

/// What the working directory holds under the name `-`.
#[derive(Clone, Copy, Debug)]
enum Named {
    Nothing,
    File,
    Directory,
}

const ALL: [Named; 3] = [Named::Nothing, Named::File, Named::Directory];

/// What a file `-` holds: as long as the input, so that a line of it can
/// be gone to by mistake.
fn in_file() -> String {
    (1..=50).map(|n| format!("file {n}\n")).collect()
}

/// Runs the test `name` again, once for each of `named`, in a process
/// whose standard input is `input`, ended, and whose working directory
/// is a new one holding that; `body` runs there. All failures at once.
fn in_child(name: &str, input: &str, named: &[Named], body: impl FnOnce()) {
    if std::env::var_os(CHILD).is_some() {
        return body();
    }
    let mut failures = String::new();
    for &named in named {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-follow-stdin-")
            .tempdir()
            .unwrap();
        let work = std::fs::canonicalize(dir.path()).unwrap();
        match named {
            Named::Nothing => {}
            Named::File => std::fs::write(work.join("-"), in_file()).unwrap(),
            Named::Directory => {
                std::fs::create_dir(work.join("-")).unwrap();
                std::fs::write(work.join("-/inside.txt"), "inside\n").unwrap();
            }
        }
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .current_dir(&work)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // Smaller than a pipe holds; dropped, so the stream ends.
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let give_up = Instant::now() + LIMIT;
        // What a failing child prints is smaller than a pipe holds.
        while child.try_wait().unwrap().is_none() {
            if Instant::now() >= give_up {
                child.kill().unwrap();
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let status = child.wait().unwrap();
        let mut said = String::new();
        let mut out = child.stdout.take().unwrap();
        out.read_to_string(&mut said).unwrap();
        let mut err = child.stderr.take().unwrap();
        err.read_to_string(&mut said).unwrap();
        if !status.success() || !said.contains("1 passed") {
            failures.push_str(&format!("--- with {named:?} `-`: {status}\n{said}\n"));
        }
    }
    assert!(failures.is_empty(), "\n{failures}");
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params.clone())
        .unwrap_or_else(|e| panic!("{method} {params}: {e:?}"))
}

/// Asks `ask` until it says yes, for at most `LIMIT`.
fn until(session: &mut Session, what: &str, ask: impl Fn(&mut Session) -> bool) {
    let give_up = Instant::now() + LIMIT;
    while !ask(session) {
        assert!(Instant::now() < give_up, "{what} never happened");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A session that streams standard input, with `-` open and all of its
/// input in the document.
fn opened() -> Session {
    let mut session = Session::new();
    session.set_change_poster(|_| {});
    call(&mut session, "doc.open", json!({"path": "-"}));
    until(&mut session, "the end of the input", |s| {
        call(s, "doc.info", json!({"path": "-"}))["complete"] == true
    });
    call(&mut session, "doc.reload", json!({"path": "-"}));
    session
}

/// The id and target of each link of the current document.
fn links(session: &mut Session) -> Vec<(String, String)> {
    call(session, "doc.links", json!({}))["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            (
                link["id"].as_str().unwrap().to_owned(),
                link["target"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn current(session: &mut Session) -> String {
    session.current_document().unwrap().path.clone()
}

/// Follows the link number `n` of the current results document and
/// checks that this is line `line` of standard input, holding `text`.
fn follows_to_stdin(session: &mut Session, n: usize, line: u64, text: &str) {
    let id = links(session)[n].0.clone();
    let followed = call(session, "nav.follow", json!({"link": id}));

    assert_eq!(followed["kind"], "location", "{followed}");
    assert_eq!(followed["location"]["path"], "-", "{followed}");
    assert_eq!(followed["location"]["pos"]["line"], line, "{followed}");
    assert_eq!(current(session), "-");
    let shown = call(session, "doc.text", json!({"path": "-"}));
    let shown = shown["text"].as_str().unwrap();
    let at = shown.lines().nth(line as usize - 1);
    assert_eq!(at, Some(text), "{shown}");
}

#[test]
fn a_hit_in_open_standard_input_is_followed_to_its_line() {
    in_child(
        "a_hit_in_open_standard_input_is_followed_to_its_line",
        &lines(),
        &ALL,
        || {
            // With `path=-`, and with `-` the current document.
            let mut session = opened();
            for params in [
                json!({"path": "-", "pattern": "hit"}),
                json!({"pattern": "hit"}),
            ] {
                call(&mut session, "doc.open", json!({"path": "-"}));
                call(&mut session, "search.filter_lines", params);
                follows_to_stdin(&mut session, 1, 40, "row 40 hit");
            }
        },
    );
}

#[test]
fn a_hit_in_standard_input_closed_since_opens_it_again_at_the_line() {
    in_child(
        "a_hit_in_standard_input_closed_since_opens_it_again_at_the_line",
        &lines(),
        &ALL,
        || {
            let mut session = opened();
            call(
                &mut session,
                "search.filter_lines",
                json!({"path": "-", "pattern": "hit"}),
            );
            call(&mut session, "doc.close", json!({"path": "-"}));

            follows_to_stdin(&mut session, 1, 40, "row 40 hit");

            // Opened as `doc.open` does: everything that arrived.
            let shown = call(&mut session, "doc.text", json!({"path": "-"}));
            assert_eq!(
                shown["text"].as_str().unwrap().trim_end(),
                lines().trim_end()
            );
        },
    );
}

#[test]
fn a_hit_in_standard_input_is_no_broken_link() {
    in_child(
        "a_hit_in_standard_input_is_no_broken_link",
        &lines(),
        &ALL,
        || {
            let mut session = opened();
            call(
                &mut session,
                "search.filter_lines",
                json!({"path": "-", "pattern": "hit"}),
            );
            let checked = call(&mut session, "doc.links", json!({"check": true}));
            for link in checked["links"].as_array().unwrap() {
                assert_ne!(link["broken"], true, "{checked}");
            }
        },
    );
}

/// Has the symbols of the current document extracted, as its
/// highlighting job does.
fn extracted(session: &mut Session) {
    session.set_job_waker(|| {});
    let highlighting = session.highlight(None, None).unwrap();
    session.wait_job(&highlighting.job, Some(LIMIT)).unwrap();
    let outline = call(session, "sym.outline", json!({}));
    assert_eq!(outline["complete"], true, "{outline}");
}

/// A command that lists symbols, and the line of each of its links with
/// that line's text.
type SymbolList = (&'static str, Value, Vec<(u64, &'static str)>);

/// Each symbol list made from standard input: the command, and the line
/// of each of its links with that line's text. Calls are found by
/// tree-sitter only, so the call lists are asked for with that feature.
fn symbol_lists() -> Vec<SymbolList> {
    let definitions = vec![(2, "function greet() {}"), (4, "function greet() {}")];
    let calls = vec![(7, "    greet();"), (8, "    greet();")];
    let mut lists = vec![
        ("sym.definition", json!({"name": "greet"}), definitions),
        ("sym.references", json!({"name": "greet"}), calls.clone()),
    ];
    if cfg!(feature = "tree-sitter") {
        lists.push(("sym.callers", json!({"name": "greet"}), calls.clone()));
        lists.push(("sym.callees", json!({"name": "main"}), calls));
    }
    lists
}

fn follows_symbol_hits(close: bool) {
    // One session: the input can be read once.
    let mut session = opened();
    for (command, params, hits) in symbol_lists() {
        for (n, (line, text)) in hits.iter().enumerate() {
            call(&mut session, "doc.open", json!({"path": "-"}));
            extracted(&mut session);
            call(&mut session, command, params.clone());
            assert!(
                current(&mut session).starts_with("results:"),
                "{command}: {}",
                current(&mut session)
            );
            assert_eq!(links(&mut session).len(), hits.len(), "{command}");
            if close {
                call(&mut session, "doc.close", json!({"path": "-"}));
            }
            follows_to_stdin(&mut session, n, *line, text);
        }
    }
}

#[test]
fn a_symbol_hit_in_open_standard_input_is_followed_to_its_line() {
    in_child(
        "a_symbol_hit_in_open_standard_input_is_followed_to_its_line",
        SCRIPT,
        &ALL,
        || follows_symbol_hits(false),
    );
}

#[test]
fn a_symbol_hit_in_standard_input_closed_since_opens_it_again_at_the_line() {
    in_child(
        "a_symbol_hit_in_standard_input_closed_since_opens_it_again_at_the_line",
        SCRIPT,
        &ALL,
        || follows_symbol_hits(true),
    );
}

// Guards: these hold before the change and must hold after it. `-` is
// open beside them, so that standard input is there to be mistaken for
// the file.

const BESIDE: [Named; 1] = [Named::File];

/// Follows the link number `n` of the current document and checks that
/// this is line `line` of the file `-` of the working directory.
fn follows_to_the_file(session: &mut Session, n: usize, line: u64) {
    let file = std::env::current_dir().unwrap().join("-");
    let id = links(session)[n].0.clone();
    let followed = call(session, "nav.follow", json!({"link": id}));

    assert_eq!(
        followed["location"]["path"],
        file.to_str().unwrap(),
        "{followed}"
    );
    assert_eq!(followed["location"]["pos"]["line"], line, "{followed}");
}

#[test]
fn a_link_to_dash_in_a_markdown_document_leads_to_the_file() {
    in_child(
        "a_link_to_dash_in_a_markdown_document_leads_to_the_file",
        &lines(),
        &BESIDE,
        || {
            let mut session = opened();
            std::fs::write("links.md", "[a](-) [b](-:40) [c](./-)\n").unwrap();
            for (n, line) in [(0, 1), (1, 40), (2, 1)] {
                call(&mut session, "doc.open", json!({"path": "links.md"}));
                follows_to_the_file(&mut session, n, line);
            }
        },
    );
}

#[test]
fn a_hit_in_a_file_named_dot_slash_dash_leads_to_the_file() {
    in_child(
        "a_hit_in_a_file_named_dot_slash_dash_leads_to_the_file",
        &lines(),
        &BESIDE,
        || {
            let mut session = opened();
            call(
                &mut session,
                "search.filter_lines",
                json!({"path": "./-", "pattern": "file 40"}),
            );
            follows_to_the_file(&mut session, 0, 40);
        },
    );
}

#[test]
fn a_hit_of_a_tree_search_in_a_file_named_dash_leads_to_the_file() {
    in_child(
        "a_hit_of_a_tree_search_in_a_file_named_dash_leads_to_the_file",
        &lines(),
        &BESIDE,
        || {
            let mut session = opened();
            let job = call(
                &mut session,
                "search.tree",
                json!({"pattern": "file 40", "path": "."}),
            );
            session
                .wait_job(job["job"].as_str().unwrap(), Some(LIMIT))
                .unwrap();
            call(
                &mut session,
                "doc.open",
                json!({"path": "results:search.tree"}),
            );
            // The line naming the file, then its match.
            follows_to_the_file(&mut session, 1, 40);
        },
    );
}
