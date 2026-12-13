//! A `tags` file in the project root answers `sym.definition` and
//! `sym.search`, as the provider `tags` (P82). No program is run: the
//! file is read, and every entry is checked against the file it
//! names before it is a candidate.

mod sym_support;

use std::fs;
use std::path::Path;

use pathlamp_core::Session;
use serde_json::{Value, json};

use sym_support::{Scratch, WRITTEN, call, index_root, project, write, write_at};

const SORTED: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
    !_TAG_PROGRAM_NAME\tUniversal Ctags\t//\n";
const UNSORTED: &str = "!_TAG_FILE_SORTED\t0\t/0=unsorted, 1=sorted, 2=foldcase/\n";

/// The word tier 1 gives in `source` for the fixture's Rust and Python.
fn tier_one() -> &'static str {
    if cfg!(feature = "tree-sitter") {
        "tree-sitter"
    } else {
        "scopes"
    }
}

/// Ten entries in `lib/ten.txt`, whose line `n` is `fn tag_<n>() {}`:
/// the even ones by pattern, the odd ones by line number.
fn ten(header: &str, reverse: bool) -> String {
    let mut entries: Vec<String> = (1..=10)
        .map(|n| {
            let address = if n % 2 == 0 {
                format!("/^fn tag_{n}() {{}}$/")
            } else {
                n.to_string()
            };
            format!("tag_{n}\tlib/ten.txt\t{address};\"\tf\n")
        })
        .collect();
    entries.sort();
    if reverse {
        entries.reverse();
    }
    format!("{header}{}", entries.concat())
}

fn ten_lines() -> String {
    (1..=10).map(|n| format!("fn tag_{n}() {{}}\n")).collect()
}

/// The fixture project with `lib/ten.txt` and the tags `tags`; indexed.
fn with_tags(scratch: &Scratch, tags: &str) -> (std::path::PathBuf, Session) {
    let root = project(scratch);
    write(&root, "lib/ten.txt", &ten_lines());
    write(&root, "tags", tags);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    (root, session)
}

fn places(root: &Path, symbols: &Value) -> Vec<String> {
    symbols
        .as_array()
        .unwrap_or_else(|| panic!("{symbols}"))
        .iter()
        .map(|symbol| {
            let at = &symbol["location"];
            format!(
                "{}:{}:{}",
                Path::new(at["path"].as_str().unwrap())
                    .strip_prefix(root)
                    .unwrap()
                    .display(),
                at["pos"]["line"],
                at["pos"]["col"]
            )
        })
        .collect()
}

#[test]
fn a_sorted_tags_file_answers_sym_definition_by_number_and_by_pattern() {
    let scratch = Scratch::new("tags-def");
    let (root, mut session) = with_tags(&scratch, &ten(SORTED, false));
    for n in 1..=10 {
        let name = format!("tag_{n}");
        let result = call(&mut session, "sym.definition", json!({"name": name}));
        assert_eq!(result["source"], "tags", "{result}");
        assert_eq!(
            places(&root, &result["candidates"]),
            [format!("lib/ten.txt:{n}:4")],
            "{name}"
        );
    }
}

#[test]
fn tags_replace_tier_one_for_a_name_both_know() {
    let scratch = Scratch::new("tags-replace");
    let (root, mut session) =
        with_tags(&scratch, &format!("{SORTED}dispatch\tnotes.txt\t1;\"\tf\n"));
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], "tags", "{result}");
    assert_eq!(places(&root, &result["candidates"]), ["notes.txt:1:1"]);
}

#[test]
fn an_entry_whose_pattern_matches_no_line_is_no_candidate() {
    let scratch = Scratch::new("tags-stale");
    let (root, mut session) = with_tags(
        &scratch,
        &format!(
            "{SORTED}dispatch\tnotes.txt\t/^dispatch was renamed$/;\"\tf\n\
             tag_1\tlib/ten.txt\t/^fn removed() {{}}$/;\"\tf\n"
        ),
    );
    // Tier 1 still has `dispatch`.
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], tier_one(), "{result}");
    assert_eq!(
        places(&root, &result["candidates"]),
        ["src/main.rs:1:4", "tools/run.py:1:5"]
    );
    // Tier 1 has nothing of `tag_1`: no candidate, and no tags.
    let error = session
        .dispatch("sym.definition", json!({"name": "tag_1"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
}

#[test]
fn an_entry_that_names_a_file_outside_the_project_is_no_candidate() {
    let scratch = Scratch::new("tags-outside");
    let root = project(&scratch);
    let outside = scratch.other_root().join("evil.txt");
    fs::write(&outside, "fn evil() {}\n").unwrap();
    write(
        &root,
        "tags",
        &format!(
            "{SORTED}evil\t../other/evil.txt\t1;\"\tf\n\
             evil\t../other/evil.txt\t/^fn evil() {{}}$/;\"\tf\n"
        ),
    );
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let error = session
        .dispatch("sym.definition", json!({"name": "evil"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
}

#[test]
fn sym_search_by_prefix_lists_the_tags_entries_up_to_the_limit() {
    let scratch = Scratch::new("tags-search");
    let (root, mut session) = with_tags(&scratch, &ten(SORTED, false));
    let all = call(
        &mut session,
        "sym.search",
        json!({"name": "tag_", "match": "prefix"}),
    );
    assert_eq!(all["source"], "tags", "{all}");
    assert_eq!(places(&root, &all["symbols"]).len(), 10, "{all}");
    let some = call(
        &mut session,
        "sym.search",
        json!({"name": "tag_1", "match": "prefix"}),
    );
    // `tag_1` and `tag_10`.
    assert_eq!(
        places(&root, &some["symbols"]),
        ["lib/ten.txt:1:4", "lib/ten.txt:10:4"]
    );
    let few = call(
        &mut session,
        "sym.search",
        json!({"name": "tag_", "match": "prefix", "limit": 3}),
    );
    assert_eq!(few["symbols"].as_array().unwrap().len(), 3, "{few}");
    // A prefix the tags file has nothing for stays with tier 1.
    let other = call(
        &mut session,
        "sym.search",
        json!({"name": "disp", "match": "prefix"}),
    );
    assert_eq!(other["source"], tier_one(), "{other}");
}

#[test]
fn an_unsorted_file_and_one_with_no_header_give_the_same_answers() {
    for (name, header, reverse) in [
        ("tags-unsorted", UNSORTED, true),
        ("tags-noheader", "", true),
    ] {
        let scratch = Scratch::new(name);
        let (root, mut session) = with_tags(&scratch, &ten(header, reverse));
        for n in 1..=10 {
            let result = call(
                &mut session,
                "sym.definition",
                json!({"name": format!("tag_{n}")}),
            );
            assert_eq!(result["source"], "tags", "{name}: {result}");
            assert_eq!(
                places(&root, &result["candidates"]),
                [format!("lib/ten.txt:{n}:4")]
            );
        }
        let all = call(
            &mut session,
            "sym.search",
            json!({"name": "tag_", "match": "prefix"}),
        );
        assert_eq!(all["symbols"].as_array().unwrap().len(), 10, "{all}");
        assert_eq!(all["source"], "tags");
    }
}

#[test]
fn an_unsorted_file_over_the_limit_gives_no_answer_and_no_error() {
    let scratch = Scratch::new("tags-large");
    let mut tags = ten(UNSORTED, true);
    let filler = "x".repeat(1000);
    while tags.len() as u64 <= 8 << 20 {
        tags.push_str(&format!("filler\tlib/ten.txt\t1;\"\tf\t{filler}\n"));
    }
    let (root, mut session) = with_tags(&scratch, &tags);
    // Tier 1 answers what it has. (Searched first: a result opened by
    // a definition is the current document.)
    let search = call(
        &mut session,
        "sym.search",
        json!({"name": "disp", "match": "prefix"}),
    );
    assert_eq!(search["source"], tier_one(), "{search}");
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], tier_one(), "{result}");
    assert_eq!(
        places(&root, &result["candidates"]),
        ["src/main.rs:1:4", "tools/run.py:1:5"]
    );
    // Where tags would have answered, there is no answer.
    let error = session
        .dispatch("sym.definition", json!({"name": "tag_1"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
}

#[test]
fn with_no_tags_file_tier_one_answers() {
    let scratch = Scratch::new("tags-none");
    let root = project(&scratch);
    let mut session = scratch.session();
    index_root(&mut session, &root);
    let result = call(&mut session, "sym.definition", json!({"name": "dispatch"}));
    assert_eq!(result["source"], tier_one(), "{result}");
    assert_eq!(result["candidates"].as_array().unwrap().len(), 2);
}

#[test]
fn sym_references_never_names_tags() {
    let scratch = Scratch::new("tags-refs");
    let (_, mut session) = with_tags(&scratch, &format!("{SORTED}dispatch\tnotes.txt\t1;\"\tf\n"));
    let result = call(&mut session, "sym.references", json!({"name": "dispatch"}));
    assert_eq!(result["source"], tier_one(), "{result}");
    let none = call(&mut session, "sym.references", json!({"name": "tag_1"}));
    assert_eq!(none["source"], "none", "{none}");
}

#[test]
fn a_tags_file_rebuilt_or_removed_during_the_session_is_read_anew() {
    let scratch = Scratch::new("tags-rebuilt");
    let (root, mut session) =
        with_tags(&scratch, &format!("{SORTED}tag_1\tlib/ten.txt\t1;\"\tf\n"));
    let first = call(&mut session, "sym.definition", json!({"name": "tag_1"}));
    assert_eq!(places(&root, &first["candidates"]), ["lib/ten.txt:1:4"]);
    // The same size and a later time: still noticed.
    write(&root, "lib/two.txt", "\nfn tag_1() {}\n");
    write_at(
        &root,
        "tags",
        &format!("{SORTED}tag_1\tlib/two.txt\t2;\"\tf\n"),
        WRITTEN + 10,
    );
    let second = call(&mut session, "sym.definition", json!({"name": "tag_1"}));
    assert_eq!(places(&root, &second["candidates"]), ["lib/two.txt:2:4"]);
    // A name the first file lacked and the third has; a longer file.
    write_at(&root, "tags", &ten(SORTED, false), WRITTEN + 20);
    let third = call(&mut session, "sym.definition", json!({"name": "tag_3"}));
    assert_eq!(places(&root, &third["candidates"]), ["lib/ten.txt:3:4"]);
    fs::remove_file(root.join("tags")).unwrap();
    let error = session
        .dispatch("sym.definition", json!({"name": "tag_3"}))
        .unwrap_err();
    assert_eq!(error.kind(), "sym.not_found");
}
