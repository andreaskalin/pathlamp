//! The outline of a source file: `sym.outline` gives its definitions
//! as symbols, `doc.outline` the same definitions as headings. A file
//! that is not open is extracted in the calling thread; an open
//! document answers from what its highlighting job extracted, and has
//! an empty outline with `complete: false` until the job is collected,
//! when `sym.upgraded` carries the outline.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

use pathlamp_command::Event;
use pathlamp_core::Session;
use pathlamp_highlight::{
    Highlighter, SymbolRole, SyntectHighlighter, resolve_language, shipped_rule_files,
    shipped_rules,
};
use serde_json::{Value, json};

/// A file of its own directory per test, so that no two tests share a
/// path: the directory (removed when dropped, so keep it while the
/// file is used) and the file's absolute path, symlinks resolved.
fn write(test: &str, name: &str, content: &str) -> (tempfile::TempDir, String) {
    let temp = tempfile::Builder::new()
        .prefix(&format!("pathlamp-source-outline-{test}-"))
        .tempdir()
        .unwrap();
    let path = temp.path().join(name);
    std::fs::write(&path, content).unwrap();
    let path = std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned();
    (temp, path)
}

fn fixture(name: &str) -> String {
    let path = format!("{}/../../fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(path)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// The Rust fixture of `scope-symbols`: its path and its text.
fn rust_fixture() -> (String, String) {
    let path = fixture("code/symbols.rs");
    let text = std::fs::read_to_string(&path).unwrap();
    (path, text)
}

/// What the scope tier finds in `text` with the shipped rules, asked of
/// the highlighter itself: each definition's kind, name and the byte
/// offset of its name, in source order.
fn definitions(language: &str, text: &str) -> Vec<(&'static str, String, usize)> {
    static HIGHLIGHTER: OnceLock<SyntectHighlighter> = OnceLock::new();
    let highlighter =
        HIGHLIGHTER.get_or_init(|| SyntectHighlighter::new().with_rules(shipped_rules()));
    let language = resolve_language(language).unwrap();
    highlighter
        .highlight(language, text, None)
        .symbols
        .into_iter()
        .filter(|s| s.role == SymbolRole::Definition)
        .map(|s| (s.kind.name(), s.name, s.range.start))
        .collect()
}

/// The position of byte `offset` of `text`, as a command gives it.
fn pos(text: &str, offset: usize) -> Value {
    let line_start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    json!({
        "offset": offset,
        "line": text[..offset].matches('\n').count() + 1,
        "col": text[line_start..offset].chars().count() + 1,
    })
}

/// The headings `doc.outline` gives for `definitions` of the file at
/// `path`, none of which share a name.
fn headings_of(path: &str, text: &str, definitions: &[(&str, String, usize)]) -> Value {
    definitions
        .iter()
        .map(|(kind, name, offset)| {
            json!({
                "level": 1,
                "slug": name,
                "text": name,
                "location": {"path": path, "pos": pos(text, *offset)},
                "kind": kind,
            })
        })
        .collect()
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// A command on a file that no session has open.
fn cold(method: &str, path: &str) -> Value {
    call(&mut Session::new(), method, json!({ "path": path }))
}

fn open(session: &mut Session, path: &str) {
    call(session, "doc.open", json!({ "path": path }));
}

/// Highlights the current document and waits for its job.
fn highlight(session: &mut Session) {
    let handle = session.highlight(None, None).unwrap();
    session.wait_job(&handle.job, None).unwrap();
}

/// A session with `path` open and its highlighting job finished and
/// collected.
fn highlighted(path: &str) -> Session {
    let mut session = Session::new();
    open(&mut session, path);
    highlight(&mut session);
    session
}

fn texts(headings: &Value) -> Vec<&str> {
    headings
        .as_array()
        .unwrap()
        .iter()
        .map(|h| h["text"].as_str().unwrap())
        .collect()
}

fn names(symbols: &Value) -> Vec<&str> {
    symbols
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect()
}

/// The `sym.upgraded` events published since the subscription.
fn upgrades(events: &Receiver<Event>) -> Vec<Value> {
    events
        .try_iter()
        .filter(|e| e.name == "sym.upgraded")
        .map(|e| e.data)
        .collect()
}

/// Holds every highlighting job of a session at its start, until the
/// gate is opened or dropped.
struct Gate {
    open: Option<Sender<()>>,
    entered: Arc<AtomicUsize>,
}

impl Gate {
    /// Lets the held workers, and every later one, go on.
    fn open(&mut self) {
        self.open.take();
    }

    /// How many workers have reached the gate.
    fn entered(&self) -> usize {
        self.entered.load(Ordering::SeqCst)
    }
}

/// Makes the highlighting workers of `session` wait at a gate before
/// they highlight anything. A worker waits on the channel, never on the
/// clock: it goes on when the gate's sender is dropped.
fn hold(session: &mut Session) -> Gate {
    let (open, opened) = mpsc::channel::<()>();
    let opened = Mutex::new(opened);
    let entered = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&entered);
    session.hold_highlighting(move || {
        count.fetch_add(1, Ordering::SeqCst);
        let _ = opened.lock().unwrap_or_else(|e| e.into_inner()).recv();
    });
    Gate {
        open: Some(open),
        entered,
    }
}

/// Makes `session` report each finished worker on the channel returned,
/// as the main loop is told: a `recv` returns once a worker has sent
/// its outcome, which is then there to collect.
fn woken(session: &mut Session) -> Receiver<()> {
    let (wake, woken) = mpsc::channel();
    session.set_job_waker(move || {
        let _ = wake.send(());
    });
    woken
}

// A file that is not open: extracted in the calling thread.

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn doc_outline_of_a_rust_file_that_is_not_open_gives_its_definitions_as_headings() {
    let (path, text) = rust_fixture();
    let definitions = definitions("rust", &text);
    assert_eq!(definitions.len(), 12, "the fixture's header");
    let result = cold("doc.outline", &path);
    assert_eq!(
        result,
        json!({
            "headings": headings_of(&path, &text, &definitions),
            "complete": true,
        })
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn sym_outline_of_a_rust_file_that_is_not_open_gives_its_definitions_as_symbols() {
    let (path, text) = rust_fixture();
    let definitions = definitions("rust", &text);
    let result = cold("sym.outline", &path);
    assert_eq!(result["source"], "scopes");
    assert_eq!(result["complete"], true);
    let symbols = result["symbols"].as_array().unwrap();
    assert_eq!(symbols.len(), definitions.len(), "{symbols:?}");
    for (symbol, (kind, name, offset)) in symbols.iter().zip(&definitions) {
        assert_eq!(symbol["name"], *name);
        assert_eq!(symbol["kind"], *kind, "{name}");
        assert_eq!(symbol["level"], 1, "{name}");
        assert_eq!(
            symbol["location"],
            json!({"path": path, "pos": pos(&text, *offset)}),
            "{name}"
        );
        assert!(
            symbol.get("extent").is_none(),
            "the scope tier knows no extent: {symbol}"
        );
    }
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn doc_outline_and_sym_outline_agree_entry_by_entry() {
    let (path, _) = rust_fixture();
    let outline = cold("doc.outline", &path);
    let symbols = cold("sym.outline", &path);
    assert_eq!(outline["complete"], symbols["complete"]);
    let headings = outline["headings"].as_array().unwrap();
    let symbols = symbols["symbols"].as_array().unwrap();
    assert_eq!(headings.len(), 12);
    assert_eq!(symbols.len(), 12);
    for (heading, symbol) in headings.iter().zip(symbols) {
        assert_eq!(heading["text"], symbol["name"]);
        assert_eq!(heading["kind"], symbol["kind"], "{heading}");
        assert_eq!(heading["level"], symbol["level"], "{heading}");
        assert_eq!(heading["location"], symbol["location"], "{heading}");
    }
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn definitions_of_one_name_get_slugs_made_unique_as_heading_slugs_are() {
    let text = "struct A {\n    x: u8,\n}\n\nstruct B {\n    x: u8,\n}\n\n\
                impl A {\n    fn new() -> Self {\n        A { x: 0 }\n    }\n}\n\n\
                impl B {\n    fn new() -> Self {\n        B { x: 0 }\n    }\n}\n\n\
                fn new() {}\n";
    let (_dir, path) = write("slugs", "twice.rs", text);
    let result = cold("doc.outline", &path);
    let headings = result["headings"].as_array().unwrap();
    assert_eq!(texts(&result["headings"]), ["A", "B", "new", "new", "new"]);
    let slugs: Vec<&str> = headings
        .iter()
        .map(|h| h["slug"].as_str().unwrap())
        .collect();
    assert_eq!(slugs, ["A", "B", "new", "new-1", "new-2"]);
    assert_eq!(
        names(&cold("sym.outline", &path)["symbols"]),
        ["A", "B", "new", "new", "new"],
        "a symbol has a name and no slug"
    );
}

#[test]
fn a_comment_line_of_a_source_file_is_not_a_heading() {
    let text = "#!/bin/sh\n# Usage\n\n## Options\n\ngreet() {\n    echo hi\n}\n";
    let (_dir, path) = write("comment", "greet.sh", text);
    let expected = json!({
        "headings": headings_of(&path, text, &definitions("shell", text)),
        "complete": true,
    });
    assert_eq!(texts(&expected["headings"]), ["greet"]);
    assert_eq!(cold("doc.outline", &path), expected);
    let mut session = highlighted(&path);
    assert_eq!(call(&mut session, "doc.outline", json!({})), expected);
}

#[test]
fn a_text_file_has_no_outline_and_no_symbol_source() {
    let (_dir, path) = write("text", "notes.txt", "fn main() {}\n\nstruct Point;\n");
    let no_headings = json!({"headings": [], "complete": true});
    let no_symbols = json!({"symbols": [], "source": "none", "complete": true});
    assert_eq!(cold("doc.outline", &path), no_headings);
    assert_eq!(cold("sym.outline", &path), no_symbols);
    let mut session = highlighted(&path);
    assert_eq!(call(&mut session, "doc.outline", json!({})), no_headings);
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols);
}

#[test]
fn a_language_without_a_rule_file_has_no_outline_and_no_symbol_source() {
    assert!(
        resolve_language("kotlin").is_some(),
        "the highlighter knows the language"
    );
    assert!(
        shipped_rule_files().iter().all(|(id, _)| *id != "kotlin"),
        "and it has no rule file"
    );
    let path = fixture("code/hello.kt");
    let no_headings = json!({"headings": [], "complete": true});
    let no_symbols = json!({"symbols": [], "source": "none", "complete": true});
    assert_eq!(cold("doc.outline", &path), no_headings);
    assert_eq!(cold("sym.outline", &path), no_symbols);
    let mut session = highlighted(&path);
    assert_eq!(call(&mut session, "doc.outline", json!({})), no_headings);
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols);
}

#[test]
fn a_source_file_with_no_language_has_no_outline_and_no_symbol_source() {
    let (_dir, path) = write("no-language", "data.frobnicate", "fn main() {}\n");
    let no_headings = json!({"headings": [], "complete": true});
    let no_symbols = json!({"symbols": [], "source": "none", "complete": true});
    assert_eq!(cold("doc.outline", &path), no_headings);
    assert_eq!(cold("sym.outline", &path), no_symbols);
    let mut session = highlighted(&path);
    assert_eq!(call(&mut session, "doc.outline", json!({})), no_headings);
    assert_eq!(call(&mut session, "sym.outline", json!({})), no_symbols);
}

/// Three functions, the second on a line longer than 100 bytes.
fn with_a_long_line() -> String {
    format!(
        "fn before() {{}}\nfn long_one() {{ let s = \"{}\"; }}\nfn after() {{}}\n",
        "a".repeat(100)
    )
}

fn set_threshold(session: &mut Session, bytes: u64) {
    call(
        session,
        "config.set",
        json!({"name": "source.long_line_threshold", "value": bytes}),
    );
}

#[test]
fn a_guarded_line_holding_a_definition_yields_no_symbol_in_a_file_that_is_not_open() {
    let (_dir, path) = write("guarded-cold", "long.rs", &with_a_long_line());
    let mut session = Session::new();
    let all = call(&mut session, "sym.outline", json!({ "path": path }));
    assert_eq!(names(&all["symbols"]), ["before", "long_one", "after"]);
    set_threshold(&mut session, 100);
    let result = call(&mut session, "sym.outline", json!({ "path": path }));
    assert_eq!(names(&result["symbols"]), ["before", "after"]);
    assert_eq!(result["complete"], true);
    let outline = call(&mut session, "doc.outline", json!({ "path": path }));
    assert_eq!(texts(&outline["headings"]), ["before", "after"]);
}

#[test]
fn a_guarded_line_holding_a_definition_yields_no_symbol_in_an_open_document() {
    let (_dir, path) = write("guarded-open", "long.rs", &with_a_long_line());
    let mut session = Session::new();
    set_threshold(&mut session, 100);
    open(&mut session, &path);
    highlight(&mut session);
    let result = call(&mut session, "sym.outline", json!({}));
    assert_eq!(names(&result["symbols"]), ["before", "after"]);
    assert_eq!(result["complete"], true);
    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(texts(&outline["headings"]), ["before", "after"]);
    assert_eq!(outline["complete"], true);
}

// A markdown document: as before, and complete.

#[test]
fn doc_outline_of_a_markdown_file_is_its_headings_and_complete() {
    let path = fixture("markdown/outline.md");
    let result = cold("doc.outline", &path);
    assert_eq!(result["complete"], true);
    let headings = result["headings"].as_array().unwrap();
    assert_eq!(headings.len(), 20);
    assert_eq!(
        headings[0],
        json!({
            "level": 1,
            "slug": "outline-fixture",
            "text": "Outline fixture",
            "location": {"path": path, "pos": {"offset": 0, "line": 1, "col": 1}},
        }),
        "a heading of a markdown document has no kind"
    );
    assert_eq!(
        result.as_object().unwrap().keys().collect::<Vec<_>>(),
        ["complete", "headings"]
    );
}

#[test]
fn doc_outline_of_an_open_markdown_document_is_complete_with_no_highlighting() {
    let path = fixture("markdown/outline.md");
    let mut session = Session::new();
    open(&mut session, &path);
    let result = call(&mut session, "doc.outline", json!({}));
    assert_eq!(result["complete"], true);
    assert_eq!(result["headings"].as_array().unwrap().len(), 20);
    assert_eq!(result, cold("doc.outline", &path));
}

// An open source document: from its highlighting job.

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn an_open_source_document_has_an_empty_incomplete_outline_until_its_job_finishes() {
    let (path, text) = rust_fixture();
    let definitions = definitions("rust", &text);
    let mut session = Session::new();
    let mut gate = hold(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    let nothing_yet = json!({"headings": [], "complete": false});

    open(&mut session, &path);
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        nothing_yet,
        "right after doc.open"
    );

    let handle = session.highlight(None, None).unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        nothing_yet,
        "while the job runs"
    );
    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["symbols"], json!([]));
    assert_eq!(symbols["complete"], false);
    assert_eq!(upgrades(&events), Vec::<Value>::new());

    gate.open();
    session.wait_job(&handle.job, None).unwrap();
    assert_eq!(
        gate.entered(),
        2,
        "the worker of the job the first outline started, cancelled since, and this job's waited at the gate"
    );

    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["source"], "scopes");
    assert_eq!(symbols["complete"], true);
    assert_eq!(
        names(&symbols["symbols"]),
        definitions
            .iter()
            .map(|(_, name, _)| name.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        upgrades(&events),
        [json!({
            "command": "sym.outline",
            "query": {"path": path},
            "result": symbols,
        })],
        "sym.upgraded is published once, with the full result"
    );
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        json!({
            "headings": headings_of(&path, &text, &definitions),
            "complete": true,
        })
    );
}

#[test]
fn an_open_documents_outline_by_its_path_is_the_sessions_not_a_second_extraction() {
    let (path, _) = rust_fixture();
    let mut session = Session::new();
    open(&mut session, &path);
    let by_path = call(&mut session, "sym.outline", json!({ "path": path }));
    assert_eq!(by_path["symbols"], json!([]));
    assert_eq!(by_path["complete"], false);
    assert_eq!(
        call(&mut session, "doc.outline", json!({ "path": path })),
        json!({"headings": [], "complete": false})
    );

    highlight(&mut session);
    for method in ["sym.outline", "doc.outline"] {
        let by_path = call(&mut session, method, json!({ "path": path }));
        assert_eq!(by_path, call(&mut session, method, json!({})), "{method}");
        assert_eq!(by_path, cold(method, &path), "{method}");
    }
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn the_symbols_are_stored_and_the_upgrade_published_when_the_main_loop_collects_the_job() {
    let (path, _) = rust_fixture();
    let mut session = Session::new();
    let woken = woken(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    open(&mut session, &path);
    session.highlight(None, None).unwrap();
    woken.recv().unwrap();
    session.collect_jobs();

    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["complete"], true);
    assert_eq!(symbols["symbols"].as_array().unwrap().len(), 12);
    assert_eq!(
        upgrades(&events),
        [json!({
            "command": "sym.outline",
            "query": {"path": path},
            "result": symbols,
        })]
    );
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn a_client_that_sees_the_job_done_in_job_status_gets_the_complete_outline() {
    let (path, _) = rust_fixture();
    let mut session = Session::new();
    let woken = woken(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    open(&mut session, &path);
    let handle = session.highlight(None, None).unwrap();
    woken.recv().unwrap();
    let status = call(&mut session, "job.status", json!({"job": handle.job}));
    assert_eq!(status["state"], "done");

    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 12);
    assert_eq!(upgrades(&events).len(), 1);
}

#[test]
fn closing_the_document_while_its_job_runs_stores_nothing_and_publishes_no_upgrade() {
    let (path, _) = rust_fixture();
    let mut session = Session::new();
    let mut gate = hold(&mut session);
    let woken = woken(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    open(&mut session, &path);
    session.highlight(None, None).unwrap();
    call(&mut session, "doc.close", json!({}));
    gate.open();
    woken.recv().unwrap();
    session.collect_jobs();
    assert_eq!(upgrades(&events), Vec::<Value>::new());

    open(&mut session, &path);
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        json!({"headings": [], "complete": false}),
        "the document is open again and nothing was stored for it"
    );
    assert_eq!(upgrades(&events), Vec::<Value>::new());
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn a_job_cancelled_by_highlighting_again_stores_nothing_and_the_second_publishes_one_upgrade() {
    let (path, _) = rust_fixture();
    let mut session = Session::new();
    let mut gate = hold(&mut session);
    let woken = woken(&mut session);
    let events = session.registry().bus().subscribe("sym.upgraded");
    open(&mut session, &path);
    session.highlight(None, None).unwrap();
    let second = session.highlight(None, Some(60..70)).unwrap();
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        json!({"headings": [], "complete": false})
    );
    gate.open();
    woken.recv().unwrap();
    woken.recv().unwrap();
    session.collect_jobs();
    session.wait_job(&second.job, None).unwrap();

    let outline = call(&mut session, "doc.outline", json!({}));
    assert_eq!(outline["complete"], true);
    assert_eq!(outline["headings"].as_array().unwrap().len(), 12);
    assert_eq!(upgrades(&events).len(), 1, "one upgrade for the document");
}

#[test]
fn closing_a_document_drops_its_symbols() {
    let (path, _) = rust_fixture();
    let mut session = highlighted(&path);
    assert_eq!(
        call(&mut session, "doc.outline", json!({}))["complete"],
        true
    );
    call(&mut session, "doc.close", json!({}));
    open(&mut session, &path);
    assert_eq!(
        call(&mut session, "doc.outline", json!({})),
        json!({"headings": [], "complete": false}),
        "open again and not highlighted yet"
    );
    let symbols = call(&mut session, "sym.outline", json!({}));
    assert_eq!(symbols["symbols"], json!([]));
    assert_eq!(symbols["complete"], false);
}
