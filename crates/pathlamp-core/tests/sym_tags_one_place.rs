//! Tags of one name that name a place in different ways are one
//! candidate, and those of different places are as many: which there are,
//! in what order and how each is shown (story tags-that-name-one-place).

mod sym_support;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_core::Session;
use pathlamp_index::{Answer, Hint, Provider, Query, Tier};
use pathlamp_model::{SymbolKind, SymbolRole};
use serde_json::{Value, json};

use sym_support::{Scratch, call, write};

/// A project with `files`, whose `tags` has a line for each of `tags`: the
/// name, the file, the address and the letter of the kind.
fn tagged(files: &[(&str, &str)], tags: &[(&str, &str, &str, &str)]) -> (Scratch, PathBuf) {
    let scratch = Scratch::new("one-place");
    let root = scratch.root();
    for (file, text) in files {
        write(&root, file, text);
    }
    let lines: String = tags
        .iter()
        .map(|(name, file, address, kind)| format!("{name}\t{file}\t{address};\"\t{kind}\n"))
        .collect();
    write(&root, "tags", &lines);
    (scratch, root)
}

/// Each of `symbols` as `path:line:column kind name`, the path below `root`.
fn shown(root: &Path, symbols: &Value) -> Vec<String> {
    let symbols = symbols.as_array().unwrap_or_else(|| panic!("{symbols}"));
    let show = |symbol: &Value| {
        let (at, text) = (&symbol["location"], |key: &str| symbol[key].as_str());
        let path = Path::new(at["path"].as_str().unwrap());
        let below = path.strip_prefix(root).unwrap().to_str().unwrap();
        let (line, col) = (&at["pos"]["line"], &at["pos"]["col"]);
        let (kind, name) = (text("kind").unwrap(), text("name").unwrap());
        format!("{}:{line}:{col} {kind} {name}", below.replace('\\', "/"))
    };
    symbols.iter().map(show).collect()
}

/// What `sym.definition` gives for `helper`, in its order.
fn defined(session: &mut Session, root: &Path) -> Vec<String> {
    let result = call(session, "sym.definition", json!({"name": "helper"}));
    shown(root, &result["candidates"])
}

const TWO_LINES: &str = "int helper(helper);\n\u{e9} = helper\n";

#[test]
fn guard_a_place_that_is_spelled_in_many_ways_is_one_candidate_with_the_first_kind() {
    let files = [("one.c", TWO_LINES), ("sub/two.c", "helper\n")];
    let (scratch, root) = tagged(&files, &[]);
    let absolute = root.join("one.c");
    let spelled = [
        "./one.c",
        "one.c",
        "././one.c",
        "sub/../one.c",
        absolute.to_str().unwrap(),
    ];
    let tags: String = ["2", "1"]
        .iter()
        .flat_map(|line| {
            spelled
                .iter()
                .zip(["m", "f", "c", "v", "d"])
                .map(move |tag| (line, tag))
        })
        .map(|(line, (file, kind))| format!("helper\t{file}\t{line};\"\t{kind}\n"))
        .collect();
    write(&root, "tags", &tags);
    let mut session = scratch.session();
    // Ranked by the path and the place, whichever tag is first.
    assert_eq!(
        defined(&mut session, &root),
        ["one.c:1:5 method helper", "one.c:2:5 method helper"]
    );
}

#[test]
fn guard_tags_of_different_places_are_different_candidates() {
    let files = [("one.c", TWO_LINES), ("sub/one.c", TWO_LINES)];
    let tags = [
        ("helper", "sub/one.c", "2", "f"),
        ("helper", "one.c", "2", "f"),
        ("helper", "./one.c", "1", "f"),
        // The file has the same content and is another one.
        ("helper", "sub/one.c", "1", "f"),
        ("helper", "./sub/one.c", "2", "f"),
    ];
    let (scratch, root) = tagged(&files, &tags);
    let mut session = scratch.session();
    assert_eq!(
        defined(&mut session, &root),
        [
            "one.c:1:5 function helper",
            "one.c:2:5 function helper",
            "sub/one.c:1:5 function helper",
            "sub/one.c:2:5 function helper",
        ]
    );
}

/// A tag has no column: the first place on the line is the one, whichever
/// part of the line its pattern has.
#[test]
fn guard_tags_with_other_patterns_are_as_many_candidates_as_they_match_lines() {
    let tags = [
        ("helper", "one.c", "/^int helper/", "f"),
        ("helper", "./one.c", "/(helper);$/", "f"),
        ("helper", "one.c", "/= helper$/", "f"),
        ("helper", "one.c", "/^no such line$/", "f"),
    ];
    let (scratch, root) = tagged(&[("one.c", TWO_LINES)], &tags);
    let mut session = scratch.session();
    assert_eq!(
        defined(&mut session, &root),
        ["one.c:1:5 function helper", "one.c:2:5 function helper"]
    );
}

#[test]
fn guard_other_names_on_the_same_line_are_candidates_of_their_own() {
    let tags = [
        ("helped", "one.c", "1", "f"),
        ("helper", "one.c", "1", "f"),
        ("helper", "./one.c", "1", "f"),
        ("helping", "one.c", "1", "f"),
        ("helps", "one.c", "1", "f"),
    ];
    let files = [("one.c", "helper helps helped helpings\n")];
    let (scratch, root) = tagged(&files, &tags);
    let mut session = scratch.session();
    let prefix = json!({"name": "help", "match": "prefix"});
    let result = call(&mut session, "sym.search", prefix);
    assert_eq!(
        shown(&root, &result["symbols"]),
        [
            "one.c:1:14 function helped",
            "one.c:1:1 function helper",
            "one.c:1:8 function helps",
        ]
    );
}

#[cfg(unix)]
#[test]
fn guard_a_symbolic_link_is_the_file_it_leads_to_and_a_hard_link_is_another() {
    let tags = [
        ("helper", "soft.c", "1", "m"),
        ("helper", "dir/one.c", "1", "f"),
        ("helper", "hard.c", "1", "f"),
        ("helper", "sub/one.c", "1", "f"),
        ("helper", "gone.c", "1", "f"),
    ];
    let (scratch, root) = tagged(&[("sub/one.c", TWO_LINES)], &tags);
    std::os::unix::fs::symlink("sub/one.c", root.join("soft.c")).unwrap();
    std::os::unix::fs::symlink("sub", root.join("dir")).unwrap();
    std::fs::hard_link(root.join("sub/one.c"), root.join("hard.c")).unwrap();
    let mut session = scratch.session();
    assert_eq!(
        defined(&mut session, &root),
        ["hard.c:1:5 function helper", "sub/one.c:1:5 method helper"]
    );
}

/// The text of an open document answers under each spelling of its file,
/// also when the file has changed.
#[test]
fn guard_an_open_document_answers_for_every_spelling_of_its_file() {
    let tags = [
        ("helper", "./one.c", "1", "f"),
        ("helper", "one.c", "1", "f"),
    ];
    let (scratch, root) = tagged(&[("one.c", "of helper\n")], &tags);
    let mut session = scratch.session();
    call(
        &mut session,
        "doc.open",
        json!({"path": root.join("one.c")}),
    );
    write(&root, "one.c", "nothing\n");
    let found = defined(&mut session, &root);
    assert_eq!(found, ["one.c:1:4 function helper"]);
}

/// Tells of what it is made with.
struct Double(Vec<Hint>);

impl Provider for Double {
    fn name(&self) -> &'static str {
        "double"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, _query: &Query) -> Answer {
        Answer::Found(self.0.clone())
    }
}

/// What `sym.definition` gives where a provider says that `helper` is in
/// `one.c`, in these spellings and from these columns.
fn with_columns(line: &str, hints: &[(&str, Option<usize>)]) -> Vec<String> {
    let (scratch, root) = tagged(&[("one.c", line), ("\u{202e}/x", "")], &[]);
    let hint = |(path, col): &(&str, Option<usize>)| Hint {
        path: (*path).to_owned(),
        line: 1,
        col: *col,
        name: "helper".to_owned(),
        kind: SymbolKind::Function,
        role: SymbolRole::Definition,
        indexed_at: None,
    };
    let mut session = scratch.session();
    session.add_symbol_provider(Arc::new(Double(hints.iter().map(hint).collect())));
    defined(&mut session, &root)
}

#[test]
fn guard_columns_that_lead_to_other_places_of_a_line_are_different_candidates() {
    let hints = [
        ("one.c", Some(9)),
        ("./one.c", Some(4)),
        // No other place is at or after this one: the first is.
        ("one.c", Some(100)),
        ("one.c", None),
        ("././one.c", Some(11)),
        ("one.c", Some(1)),
        ("./one.c", Some(12)),
    ];
    assert_eq!(
        with_columns("\u{e9} helper helper helper\n", &hints),
        [
            "one.c:1:3 function helper",
            "one.c:1:10 function helper",
            "one.c:1:17 function helper",
        ]
    );
}

/// A path that is not shown as it is gives no candidate, and does not
/// stand in the way of another spelling.
#[test]
fn guard_a_spelling_that_is_no_candidate_hides_no_other() {
    let bad = "\u{202e}/../one.c";
    assert_eq!(
        with_columns("helper\n", &[(bad, None), ("no.c", None), ("one.c", None)]),
        ["one.c:1:1 function helper"]
    );
}
