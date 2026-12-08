//! Symbol providers beside the files themselves: a higher tier's
//! candidates replace tier 1's, peers of one tier are joined, and
//! `source` names whoever answered (P82). The providers here are test
//! doubles that answer at once; no external program is started.

mod sym_support;

use std::path::Path;
use std::sync::Arc;

use codeless_core::Session;
use codeless_index::{Answer, Hint, Provider, Query, Tier};
use codeless_model::{SymbolKind, SymbolRole};
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write};

/// A provider that gives the same answer to every query; the session
/// keeps what the query asks for.
struct Double {
    name: &'static str,
    tier: Tier,
    answer: Answer,
}

impl Provider for Double {
    fn name(&self) -> &'static str {
        self.name
    }

    fn tier(&self) -> Tier {
        self.tier
    }

    fn answer(&self, _query: &Query) -> Answer {
        self.answer.clone()
    }
}

/// A tier 2 double called `name` that finds `hints`.
fn double(name: &'static str, hints: Vec<Hint>) -> Arc<dyn Provider> {
    Arc::new(Double {
        name,
        tier: Tier::External,
        answer: Answer::Found(hints),
    })
}

/// A definition and a use of `name` at `line` of `path`.
fn hints(path: &str, line: usize, name: &str) -> Vec<Hint> {
    [SymbolRole::Definition, SymbolRole::Reference]
        .into_iter()
        .map(|role| Hint {
            path: path.to_owned(),
            line,
            col: None,
            name: name.to_owned(),
            kind: SymbolKind::Function,
            role,
            indexed_at: None,
        })
        .collect()
}

/// The word tier 1 gives in `source` for the fixture's Rust and Python.
fn tier_one() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    }
}

/// The fixture project, indexed, in a session with `providers`.
fn indexed(scratch: &Scratch, providers: Vec<Arc<dyn Provider>>) -> (std::path::PathBuf, Session) {
    let root = project(scratch);
    let mut session = scratch.session();
    for provider in providers {
        session.add_symbol_provider(provider);
    }
    index_root(&mut session, &root);
    (root, session)
}

/// Each candidate as `file:line:col`, the file relative to `root`.
fn places(root: &Path, symbols: &Value) -> Vec<String> {
    symbols
        .as_array()
        .unwrap_or_else(|| panic!("{symbols}"))
        .iter()
        .map(|symbol| {
            let at = &symbol["location"];
            let path = Path::new(at["path"].as_str().unwrap());
            format!(
                "{}:{}:{}",
                path.strip_prefix(root)
                    .unwrap_or_else(|_| panic!("{} is outside the root", path.display()))
                    .display(),
                at["pos"]["line"],
                at["pos"]["col"]
            )
        })
        .collect()
}

/// The text lines of a `results` document.
fn lines(document: &Value) -> Vec<String> {
    document["text"]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("{document}"))
        .split('\n')
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_tier_two_answer_replaces_tier_one_located_in_its_file() {
    let scratch = Scratch::new("prov-replace");
    let (root, mut session) = indexed(
        &scratch,
        vec![double("double", hints("notes.txt", 1, "dispatch"))],
    );

    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(places(&root, &definition["candidates"]), ["notes.txt:1:1"]);
    assert_eq!(definition["candidates"][0]["location"]["pos"]["offset"], 0);
    assert_eq!(definition["source"], "double", "{definition}");
    assert_eq!(definition["followed"], true);

    let search = call(&mut session, "sym.search", json!({"name": "dispatch"}));
    assert_eq!(places(&root, &search["symbols"]), ["notes.txt:1:1"]);
    assert_eq!(search["source"], "double", "{search}");

    let references = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(references["source"], "double", "{references}");
    assert_eq!(
        lines(&references["document"]),
        ["notes.txt:1: dispatch is defined twice"]
    );
}

#[test]
fn a_hint_with_a_column_is_located_at_the_name_from_there() {
    let scratch = Scratch::new("prov-col");
    let root = project(&scratch);
    write(&root, "twice.txt", "dispatch, then dispatch\n");
    let mut session = scratch.session();
    let mut hint = hints("twice.txt", 1, "dispatch");
    hint.iter_mut().for_each(|hint| hint.col = Some(5));
    session.add_symbol_provider(double("double", hint));
    index_root(&mut session, &root);
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(places(&root, &definition["candidates"]), ["twice.txt:1:16"]);
}

#[test]
fn a_hint_with_a_column_on_a_later_name_is_located_there_and_one_on_the_first_there() {
    let scratch = Scratch::new("prov-col-exact");
    let root = project(&scratch);
    write(&root, "twice.txt", "dispatch, then dispatch\n");
    for (col, expected) in [(1, "twice.txt:1:1"), (16, "twice.txt:1:16")] {
        let mut session = scratch.session();
        let mut hint = hints("twice.txt", 1, "dispatch");
        hint.iter_mut().for_each(|hint| hint.col = Some(col));
        session.add_symbol_provider(double("double", hint));
        index_root(&mut session, &root);
        let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
        assert_eq!(
            places(&root, &definition["candidates"]),
            [expected],
            "column {col}"
        );
    }
}

#[test]
fn a_hint_for_a_link_to_a_file_with_an_escape_in_its_name_is_dropped() {
    let scratch = Scratch::new("prov-link-raw");
    let root = scratch.root();
    write(&root, "notes\u{1b}[2J.txt", "dispatch\n");
    #[cfg(unix)]
    std::os::unix::fs::symlink("notes\u{1b}[2J.txt", root.join("alias.txt")).unwrap();
    let (root, mut session) = indexed(
        &scratch,
        vec![double(
            "double",
            [
                // A clean path that leads to a file whose own is not.
                hints("alias.txt", 1, "dispatch"),
                hints("notes.txt", 1, "dispatch"),
            ]
            .concat(),
        )],
    );
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(raw(&definition), [] as [String; 0]);
    assert_eq!(places(&root, &definition["candidates"]), ["notes.txt:1:1"]);
}

/// The word tier 1 gives for a project that has Julia, which only the
/// scope tier reads, beside Rust and Python.
fn tier_one_with_scopes() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "scopes+tree-sitter"
    } else {
        "scopes"
    }
}

#[test]
fn tier_one_names_every_source_that_found_a_candidate() {
    let scratch = Scratch::new("prov-mixed");
    let root = project(&scratch);
    write(
        &root,
        "tools/mixed.jl",
        "function dispatch(c)\n    c\nend\n",
    );
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let mut found = places(&root, &definition["candidates"]);
    found.sort();
    assert_eq!(
        found,
        ["src/main.rs:1:4", "tools/mixed.jl:1:10", "tools/run.py:1:5"]
    );
    assert_eq!(definition["source"], tier_one_with_scopes(), "{definition}");
}

#[test]
fn an_empty_tier_two_answer_leaves_tier_one_in_place() {
    let scratch = Scratch::new("prov-empty");
    let (root, mut session) = indexed(
        &scratch,
        vec![
            double("empty", Vec::new()),
            Arc::new(Double {
                name: "cannot",
                tier: Tier::External,
                answer: Answer::None,
            }),
            // Hints of another name are no answer to this one.
            double("other", hints("notes.txt", 1, "twice")),
        ],
    );
    // Asked first: the lists below become the current document, and
    // a search asks the project of the current document.
    let search = call(&mut session, "sym.search", json!({"name": "dispatch"}));
    assert_eq!(search["source"], tier_one(), "{search}");
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let mut found = places(&root, &definition["candidates"]);
    found.sort();
    assert_eq!(found, ["src/main.rs:1:4", "tools/run.py:1:5"]);
    assert_eq!(definition["source"], tier_one(), "{definition}");

    let references = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(references["source"], tier_one(), "{references}");
}

#[test]
fn two_peers_with_one_candidate_in_common_give_it_once_and_name_both() {
    let scratch = Scratch::new("prov-peers");
    let root = scratch.root();
    let notes = root.join("notes.txt").to_string_lossy().into_owned();
    let (root, mut session) = indexed(
        &scratch,
        vec![
            // Registered out of order, and one names the file by its
            // absolute path: still the same candidate.
            double(
                "beta",
                [
                    hints(&notes, 1, "dispatch"),
                    hints("tools/run.py", 1, "dispatch"),
                ]
                .concat(),
            ),
            double("alpha", hints("notes.txt", 1, "dispatch")),
        ],
    );
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let mut found = places(&root, &definition["candidates"]);
    found.sort();
    assert_eq!(found, ["notes.txt:1:1", "tools/run.py:1:5"]);
    assert_eq!(definition["source"], "alpha+beta", "{definition}");

    let references = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(lines(&references["document"]).len(), 2, "{references}");
    assert_eq!(references["source"], "alpha+beta");
}

#[test]
fn with_no_provider_the_source_is_tier_one_and_nothing_found_is_none() {
    let scratch = Scratch::new("prov-none");
    let (root, mut session) = indexed(&scratch, Vec::new());
    let search = call(&mut session, "sym.search", json!({"name": "dispatch"}));
    assert_eq!(
        places(&root, &search["symbols"]),
        ["src/main.rs:1:4", "tools/run.py:1:5"]
    );
    assert_eq!(search["source"], tier_one());
    let nothing = call(&mut session, "sym.search", json!({"name": "absent"}));
    assert_eq!(
        nothing,
        json!({"symbols": [], "complete": true, "source": "none"})
    );
    let references = call(&mut session, "sym.references", json!({"name": "absent"}));
    assert_eq!(references["source"], "none");
}

#[test]
fn a_prefix_search_asks_the_providers_too() {
    let scratch = Scratch::new("prov-prefix");
    let (root, mut session) = indexed(
        &scratch,
        vec![double("double", hints("notes.txt", 1, "dispatch"))],
    );
    let search = call(
        &mut session,
        "sym.search",
        json!({"name": "dis", "match": "prefix"}),
    );
    assert_eq!(places(&root, &search["symbols"]), ["notes.txt:1:1"]);
    assert_eq!(search["source"], "double");
}

#[test]
fn a_hint_whose_line_lacks_the_name_or_that_leads_out_of_the_project_is_dropped() {
    let scratch = Scratch::new("prov-untrusted");
    let other = scratch.other_root();
    write(&other, "x.rs", "fn dispatch() {}\n");
    let outside = other.join("x.rs").to_string_lossy().into_owned();
    let root = scratch.root();
    write(&root, "lib/part.rs", "fn dispatcher() {}\n");
    let bad = [
        // The line has another name, or none.
        hints("src/main.rs", 2, "dispatch"),
        hints("src/main.rs", 99, "dispatch"),
        hints("src/main.rs", 0, "dispatch"),
        // The name is only part of a longer one.
        hints("lib/part.rs", 1, "dispatch"),
        // A file outside the project, by `..` and by its own path.
        hints("../other/x.rs", 1, "dispatch"),
        hints(&outside, 1, "dispatch"),
        // No such file.
        hints("src/gone.rs", 1, "dispatch"),
    ];
    let linked: Vec<Vec<Hint>> = {
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, root.join("link.rs")).unwrap();
            vec![hints("link.rs", 1, "dispatch")]
        }
        #[cfg(not(unix))]
        {
            Vec::new()
        }
    };
    let (root, mut session) = indexed(
        &scratch,
        vec![double(
            "double",
            [
                bad.concat(),
                linked.concat(),
                hints("notes.txt", 1, "dispatch"),
            ]
            .concat(),
        )],
    );
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(places(&root, &definition["candidates"]), ["notes.txt:1:1"]);
    assert_eq!(definition["source"], "double");
    let references = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(
        lines(&references["document"]),
        ["notes.txt:1: dispatch is defined twice"]
    );
}

#[test]
fn a_provider_whose_every_hint_is_dropped_leaves_tier_one() {
    let scratch = Scratch::new("prov-all-dropped");
    let (root, mut session) = indexed(
        &scratch,
        vec![double("double", hints("src/main.rs", 2, "dispatch"))],
    );
    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    let mut found = places(&root, &definition["candidates"]);
    found.sort();
    assert_eq!(found, ["src/main.rs:1:4", "tools/run.py:1:5"]);
    assert_eq!(definition["source"], tier_one());
}

/// Every string in `value` that holds an escape, a bell or a bidi
/// control, the bytes a hint below carries.
fn raw(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) if text.contains(['\u{1b}', '\u{7}', '\u{202e}']) => {
            vec![text.clone()]
        }
        Value::Array(items) => items.iter().flat_map(raw).collect(),
        Value::Object(fields) => fields.values().flat_map(raw).collect(),
        _ => Vec::new(),
    }
}

/// Text from an external index never reaches a result raw: a hint's
/// name is a candidate only once it is found on its line, and a name
/// or a path with an escape sequence or a bidi control is none, even
/// where the file really holds those bytes. Only the one clean hint
/// is a candidate, and every results line comes through `flat`.
#[test]
fn a_hint_with_an_escape_or_a_bidi_control_in_its_name_or_path_adds_nothing_raw() {
    let scratch = Scratch::new("prov-raw");
    let root = scratch.root();
    write(
        &root,
        "evil.txt",
        "let dis\u{1b}]8;;x\u{7}patch = dis\u{202e}patch;\n",
    );
    let bad = [
        // On the line of the file, byte for byte.
        hints("evil.txt", 1, "dis\u{1b}]8;;x\u{7}patch"),
        hints("evil.txt", 1, "dis\u{202e}patch"),
        // Not on the line.
        hints("src/main.rs", 1, "\u{1b}[2Jdispatch"),
        hints("src/main.rs", 1, "dispatch\u{202e}"),
        // No such file.
        hints("src/\u{1b}[2Jmain.rs", 1, "dispatch"),
        hints("src/\u{202e}main.rs", 1, "dispatch"),
    ];
    // Files whose names hold the bytes, with the name on their line.
    let named: Vec<Vec<Hint>> = {
        #[cfg(unix)]
        {
            write(&root, "notes\u{1b}[2J.txt", "dispatch\n");
            write(&root, "bidi\u{202e}.txt", "dispatch\n");
            vec![
                hints("notes\u{1b}[2J.txt", 1, "dispatch"),
                hints("bidi\u{202e}.txt", 1, "dispatch"),
            ]
        }
        #[cfg(not(unix))]
        {
            Vec::new()
        }
    };
    let (root, mut session) = indexed(
        &scratch,
        vec![double(
            "double",
            [
                bad.concat(),
                named.concat(),
                hints("notes.txt", 1, "dispatch"),
            ]
            .concat(),
        )],
    );

    let search = call(
        &mut session,
        "sym.search",
        json!({"name": "dis", "match": "prefix"}),
    );
    assert_eq!(raw(&search), [] as [String; 0]);
    assert_eq!(places(&root, &search["symbols"]), ["notes.txt:1:1"]);
    assert_eq!(search["source"], "double");

    let definition = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(raw(&definition), [] as [String; 0]);
    assert_eq!(places(&root, &definition["candidates"]), ["notes.txt:1:1"]);

    let references = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(raw(&references), [] as [String; 0]);
    assert_eq!(
        lines(&references["document"]),
        ["notes.txt:1: dispatch is defined twice"]
    );
    let shown = call(&mut session, "doc.text", json!({}));
    assert_eq!(raw(&shown), [] as [String; 0]);
}
