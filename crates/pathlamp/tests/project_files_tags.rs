//! What a `tags` file may cost: one with a line that has no end, or a tag
//! that names a large file, holds neither the main loop nor the memory,
//! and is said to be left out; large ordinary ones answer. Story
//! tags-and-ignores-in-bounds.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;

use project_files_common::{Ended, HUGE, Project};
use serde_json::{Value, json};

const SORTED: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n";
const UNSORTED: &str = "!_TAG_FILE_SORTED\t0\t/0=unsorted, 1=sorted, 2=foldcase/\n";

/// The size of a sparse file whose hole takes minutes to read, in bytes.
const HOLE: u64 = 200_000_000_000;

/// The largest file that is read to find the name of a tag in it.
const LARGEST: u64 = 8 * 1024 * 1024;

/// A project whose `a.rs` has `main`, with the `tags` file `tags`.
fn project(tags: &str) -> Project {
    let project = Project::new();
    project.write("project/a.rs", "fn main() {}\n");
    project.write("project/tags", tags);
    project
}

fn definition(name: &str) -> (&'static str, Value) {
    ("sym.definition", json!({ "name": name }))
}

/// Whether `answer` is that the name has no definition.
fn not_found(answer: &Value) -> bool {
    answer["error"]["data"]["kind"] == "sym.not_found"
}

/// The files of the candidates in `answer`, relative to the project.
#[track_caller]
fn candidates(project: &Project, answer: &Value) -> Vec<String> {
    if not_found(answer) {
        return Vec::new();
    }
    let candidates = &answer["result"]["candidates"];
    let candidates = candidates.as_array().unwrap_or_else(|| panic!("{answer}"));
    let file = |candidate: &Value| {
        let path = PathBuf::from(candidate["location"]["path"].as_str().unwrap());
        let path = path.strip_prefix(&project.root).unwrap();
        path.to_str().unwrap().to_owned()
    };
    candidates.iter().map(file).collect()
}

// A line without an end.

/// A `tags` file of `before`, a hole and `after` answers nothing, soon,
/// and is named once, whatever is asked of it.
#[track_caller]
fn hole_is_left_out(before: &str, after: &str) {
    let project = project(before);
    let path = project.root.join("tags");
    let mut file = File::options().append(true).open(&path).unwrap();
    file.set_len(HOLE).unwrap();
    file.write_all(after.as_bytes()).unwrap();
    let document = project.root.join("a.rs");
    let (answers, ended) = project.batch(&[
        definition("main"),
        ("sym.search", json!({"name": "mai", "match": "prefix"})),
        definition("main"),
        ("doc.open", json!({ "path": document })),
    ]);
    for answer in &answers {
        assert!(answer["error"].is_null() || not_found(answer), "{answer}");
        assert_ne!(answer["result"]["source"], "tags", "{answer}");
    }
    ended.assert_names_once(&path);
}

const MAIN: &str = "main\ta.rs\t1;\"\tf\n";

#[test]
fn a_tags_file_with_a_hole_for_its_second_line_is_left_out() {
    hole_is_left_out(SORTED, "");
}

#[test]
fn a_tags_file_whose_header_line_has_no_end_is_left_out() {
    hole_is_left_out(SORTED.trim_end(), "");
}

#[test]
fn a_tags_file_that_begins_with_a_hole_is_left_out() {
    hole_is_left_out("", "");
}

/// The file opens, and the search by halves comes to the hole.
#[test]
fn a_tags_file_with_a_hole_after_its_lines_is_left_out() {
    hole_is_left_out(&format!("{SORTED}{MAIN}"), "");
}

#[test]
fn a_tags_file_with_a_hole_between_its_lines_is_left_out() {
    hole_is_left_out(&format!("{SORTED}{MAIN}"), "\nzzz\ta.rs\t1;\"\tf\n");
}

// A tag that names a large file.

/// `big.rs` with `main` on its first line and `size` bytes, sparse.
fn big(project: &Project, size: u64) -> PathBuf {
    project.write("project/big.rs", "fn main() {}\n");
    let path = project.root.join("big.rs");
    let file = File::options().append(true).open(&path).unwrap();
    file.set_len(size).unwrap();
    path
}

const BIG: &str = "main\tbig.rs\t1;\"\tf\n";

#[track_caller]
fn too_large_for_a_tag(size: u64) {
    let project = project(BIG);
    let path = big(&project, size);
    let (answers, ended) = project.batch(&[definition("main"), definition("main")]);
    for answer in &answers {
        let files = candidates(&project, answer);
        assert!(!files.contains(&"big.rs".to_owned()), "{answer}");
    }
    ended.assert_names_once(&path);
}

/// More than the child may have, when it is read and decoded.
#[test]
fn a_tag_that_names_a_file_of_400_mb_does_not_end_the_program() {
    too_large_for_a_tag(4 * HUGE);
}

#[test]
fn a_file_just_over_8_mib_is_not_read_for_a_tag() {
    too_large_for_a_tag(LARGEST + 1);
}

#[test]
fn guard_a_file_of_8_mib_is_read_for_a_tag() {
    let project = project(BIG);
    big(&project, LARGEST);
    let (answers, ended) = project.batch(&[definition("main")]);
    assert_eq!(candidates(&project, &answers[0]), ["big.rs"]);
    assert_eq!(answers[0]["result"]["source"], "tags");
    assert_eq!(ended.stderr, "");
}

/// The files that one look-up reads for its tags have 32 MiB together,
/// which is four of the largest.
const FILES_AT_THE_LIMIT: usize = 4;

/// A project of `count` files `f00.rs` and up, sparse and of `size`
/// bytes, with `main` on the first line, and a tag with `address` for
/// each.
fn many(count: usize, size: u64, address: &str) -> Project {
    let mut tags = SORTED.to_owned();
    for n in 0..count {
        tags.push_str(&format!("main\tf{n:02}.rs\t{address};\"\tf\n"));
    }
    let project = project(&tags);
    for n in 0..count {
        project.write(&format!("project/f{n:02}.rs"), "fn main() {}\n");
        let path = project.root.join(format!("f{n:02}.rs"));
        let file = File::options().append(true).open(path).unwrap();
        file.set_len(size).unwrap();
    }
    project
}

#[test]
fn files_of_one_look_up_that_are_over_32_mib_together_are_not_read() {
    let project = many(FILES_AT_THE_LIMIT + 2, LARGEST, "1");
    let (answers, ended) = project.batch(&[definition("main")]);
    let mut found = candidates(&project, &answers[0]);
    found.sort();
    assert_eq!(found, ["f00.rs", "f01.rs", "f02.rs", "f03.rs"]);
    for file in ["f04.rs", "f05.rs"] {
        ended.assert_names_once(&project.root.join(file));
    }
}

/// The line of a pattern is looked for in the file first. A file may
/// count each time that it is read, so half as many are enough.
#[test]
fn files_read_for_a_pattern_count_too() {
    let project = many(17, 2 * 1024 * 1024, "/^fn main() {}$/");
    let (answers, ended) = project.batch(&[definition("main")]);
    let found = candidates(&project, &answers[0]).len();
    assert!((8..=16).contains(&found), "{found}");
    ended.assert_names_once(&project.root.join("f16.rs"));
}

#[test]
fn guard_files_of_32_mib_together_are_read_at_each_look_up() {
    let project = many(FILES_AT_THE_LIMIT, LARGEST, "1");
    let (answers, ended) = project.batch(&[definition("main"), definition("main")]);
    for answer in &answers {
        assert_eq!(candidates(&project, answer).len(), FILES_AT_THE_LIMIT);
    }
    assert_eq!(ended.stderr, "");
}

/// It has been read, and answers from the text there is.
#[test]
fn guard_an_open_document_over_8_mib_is_a_candidate() {
    let project = project("main\tbig.txt\t1;\"\tf\n");
    let text = "fn main() {}\n".to_owned() + &format!("{}\n", "x".repeat(99)).repeat(90_000);
    assert!(text.len() as u64 > LARGEST);
    project.write("project/big.txt", &text);
    let document = project.root.join("big.txt");
    let open = ("doc.open", json!({ "path": document }));
    let (answers, ended) = project.batch(&[open, definition("main")]);
    assert_eq!(candidates(&project, &answers[1]), ["big.txt"]);
    assert_eq!(ended.stderr, "");
}

// Large ordinary files.

/// `sym.definition` of `name` finds `a.rs` by the `tags` file, or with
/// `found` false nothing, and nothing is said.
#[track_caller]
fn answers(project: &Project, names: &[(&str, bool)]) -> Ended {
    let requests: Vec<_> = names.iter().map(|(name, _)| definition(name)).collect();
    let (answers, ended) = project.batch(&requests);
    for ((name, found), answer) in names.iter().zip(&answers) {
        let expected: &[&str] = if *found { &["a.rs"] } else { &[] };
        assert_eq!(candidates(project, answer), expected, "{name}: {answer}");
    }
    assert_eq!(ended.stderr, "");
    ended
}

/// Writes a `tags` file of `header` and of `blocks` times 10,000 lines,
/// sorted, for the names `n00000_00000` and up, all on line 1 of `a.rs`,
/// which has them. Gives its size.
fn write_tags(project: &Project, header: &str, blocks: usize, names: &[&str]) -> u64 {
    project.write("project/a.rs", &format!("// {}\n", names.join(" ")));
    let rest = "a.rs\t/^\\/\\/ an ordinary line of source, as long as they are$/;\"\tf\tline:1";
    let block: String = (0..10_000)
        .map(|n| format!("@@@@@@_{n:05}\t{rest}\n"))
        .collect();
    let file = File::create(project.root.join("tags")).unwrap();
    let mut out = BufWriter::new(&file);
    out.write_all(header.as_bytes()).unwrap();
    for n in 0..blocks {
        let block = block.replace("@@@@@@", &format!("n{n:05}"));
        out.write_all(block.as_bytes()).unwrap();
    }
    out.flush().unwrap();
    drop(out);
    file.metadata().unwrap().len()
}

#[test]
fn guard_a_sorted_tags_file_of_200_mb_answers() {
    let names = ["n00000_00000", "n00137_04321", "n00239_09999"];
    let project = project("");
    let size = write_tags(&project, SORTED, 240, &names);
    assert!(size > 200_000_000, "{size}");
    let absent = [("a", false), ("n00137_0432", false), ("zzz", false)];
    let all: Vec<_> = names
        .map(|name| (name, true))
        .into_iter()
        .chain(absent)
        .collect();
    answers(&project, &all);
}

/// The header says that it is not sorted, so each look-up reads it whole.
#[test]
fn guard_an_unsorted_tags_file_of_7_mb_answers() {
    let names = ["n00000_00000", "n00007_09999"];
    let project = project("");
    let size = write_tags(&project, UNSORTED, 9, &names);
    assert!((7_000_000..LARGEST).contains(&size), "{size}");
    answers(&project, &names.map(|name| (name, true)));
}

/// More than a look-up may read, so there is no answer, and that is said:
/// `ctags` can write the file sorted.
#[test]
fn an_unsorted_tags_file_above_8_mib_is_named() {
    let name = "n00000_00000";
    for header in [UNSORTED, ""] {
        let project = project("");
        let size = write_tags(&project, header, 11, &[name]);
        assert!(size > LARGEST, "{size}");
        let (answers, ended) = project.batch(&[definition(name), definition(name)]);
        for answer in &answers {
            assert_eq!(candidates(&project, answer), [""; 0], "{answer}");
        }
        ended.assert_names_once(&project.root.join("tags"));
    }
}

/// Of generated sources: too long to be entries, and passed over.
#[test]
fn guard_a_sorted_tags_file_with_some_lines_of_100_kb_answers() {
    let mut tags = SORTED.to_owned();
    for letter in ["b", "c", "d"] {
        tags.push_str(&format!("{letter}1\ta.rs\t1;\"\tf\n"));
        tags.push_str(&format!("{letter}2\t{}\t1;\"\tf\n", "x".repeat(100_000)));
        tags.push_str(&format!("{letter}3\ta.rs\t1;\"\tf\n"));
    }
    let project = project(&tags);
    project.write("project/a.rs", "// b1 b2 b3 c1 c2 c3 d1 d2 d3\n");
    let names = ["b1", "b3", "c1", "c3", "d1", "d3"].map(|name| (name, true));
    answers(&project, &names);
}
