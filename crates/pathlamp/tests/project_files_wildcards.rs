//! What the rules of ignore files may cost, and which hold. A rule with a
//! wildcard is one with `*`, `?`, `[` or `{` that is not escaped: of
//! those the first 2,000 of a file hold, and the first 4,000 of the files
//! in force at one place of a walk. A plain rule always holds. A file of
//! which a rule is left out is named. Story tags-and-ignores-in-bounds.
#![cfg(unix)]

mod common;
mod project_files_common;

use std::time::Duration;

use project_files_common::{Ended, LIMIT, Project};
use serde_json::Value;

/// The most bytes of an ignore file that is read.
const MOST: usize = 128 * 1024;

/// The most rules with wildcards of one file.
const OF_A_FILE: usize = 2000;

const IGNORE_FILES: [&str; 3] = [".gitignore", ".ignore", ".git/info/exclude"];

fn paths_in(list: &Value) -> Vec<String> {
    let mut paths: Vec<String> = list
        .as_array()
        .unwrap_or_else(|| panic!("{list}"))
        .iter()
        .map(|entry| entry["path"].as_str().unwrap().to_owned())
        .collect();
    paths.sort();
    paths
}

fn finder_within(project: &Project, most: Duration) -> (Vec<String>, Ended) {
    let args = ["run", "--wait", "search.files", "pattern="];
    let ended = project.pathlamp_within(most, &args, "", None);
    (paths_in(&ended.result()["matches"]), ended)
}

fn finder(project: &Project) -> (Vec<String>, Ended) {
    finder_within(project, LIMIT)
}

fn searched(project: &Project, most: Duration) -> (Vec<String>, Ended) {
    let args = ["run", "--wait", "search.tree", "pattern=main"];
    let ended = project.pathlamp_within(most, &args, "", None);
    (paths_in(&ended.result()["files"]), ended)
}

/// The names `fs.list` gives of the project's directory `dir`.
fn listed(project: &Project, dir: &str) -> (Vec<String>, Ended) {
    let path = format!("path={}", project.root.join(dir).display());
    let ended = project.pathlamp(&["run", "--wait", "fs.list", &path, "ignore=true"], "");
    let entries = ended.result()["entries"].clone();
    let name = |entry: &Value| entry["name"].as_str().unwrap().to_owned();
    let names = entries.as_array().unwrap().iter().map(name).collect();
    (names, ended)
}

/// A project of the files `names`.
fn project(names: &[&str]) -> Project {
    let project = Project::new();
    for name in names {
        project.write(&format!("project/{name}"), "fn main() {}\n");
    }
    project
}

/// The lines `line` gives for 0 and up, as many as `most` and as an
/// ignore file has room for.
fn lines(most: usize, line: impl Fn(usize) -> String) -> String {
    let mut text = String::new();
    for line in (0..most).map(line) {
        if text.len() + line.len() + 1 > MOST {
            break;
        }
        text.push_str(&line);
        text.push('\n');
    }
    text
}

/// Rules that cost the most: each has a wide range between two stars.
fn ranges() -> String {
    lines(usize::MAX, |n| format!("*{n}[\u{80}-\u{10ffff}]*"))
}

// The cost.

/// All the rules in one set take 21 GB, and more, once some names have
/// been matched.
#[test]
fn a_file_of_ranges_does_not_take_the_memory() {
    let project = Project::new();
    for n in 0..200 {
        let name = format!("project/src/deep/file_{n}{}.rs", n * 7919);
        project.write(&name, "fn main() {}\n");
    }
    project.write("project/.gitignore", &ranges());
    let args = ["run", "--wait", "search.files", "pattern=", "limit=1000"];
    let ended = project.pathlamp(&args, "");
    assert_eq!(paths_in(&ended.result()["matches"]).len(), 200);
    ended.assert_names_once(&project.root.join(".gitignore"));
}

/// Eight directories one in the other with such a file each, and names
/// that the ranges are for. The time is for a build without optimisation
/// on a busy machine.
#[test]
fn eight_nested_files_of_ranges_do_not_hold_a_walk() {
    let project = Project::new();
    let text = ranges();
    let mut dir = String::new();
    for _ in 0..8 {
        project.write(&format!("project/{dir}.gitignore"), &text);
        dir.push_str("d/");
    }
    let dir = dir.strip_suffix("d/").unwrap();
    for n in 0..600 {
        let name = format!("project/{dir}{}{n}.rs", "\u{e9}1234567\u{e9}".repeat(15));
        project.write(&name, "fn main() {}\n");
    }
    let most = Duration::from_secs(30);
    for (_, ended) in [searched(&project, most), finder_within(&project, most)] {
        for depth in 0..8 {
            let file = "d/".repeat(depth) + ".gitignore";
            ended.assert_names_once(&project.root.join(file));
        }
    }
}

// The limits.

/// Rule `n` of these leaves `xa<n>bx.rs` out, and no other.
fn numbered(n: usize) -> String {
    format!("*a{n}b*")
}

/// The file rule `n` leaves out.
fn target(n: usize) -> String {
    format!("xa{n}bx.rs")
}

#[test]
fn of_2001_rules_with_wildcards_the_last_does_not_hold_and_the_file_is_named() {
    let names = [0, OF_A_FILE - 1, OF_A_FILE].map(target);
    for file in IGNORE_FILES {
        let project = project(&names.each_ref().map(String::as_str));
        project.write(&format!("project/{file}"), &lines(OF_A_FILE + 1, numbered));
        for (found, ended) in [
            finder(&project),
            searched(&project, LIMIT),
            listed(&project, ""),
        ] {
            assert_eq!(found, [target(OF_A_FILE)], "{file}");
            ended.assert_names_once(&project.root.join(file));
        }
    }
}

/// 2,000 above, 2,000 below them, and one more farther down.
#[test]
fn of_4001_rules_in_force_the_last_does_not_hold_and_its_file_is_named() {
    let project = project(&["d/e/xa1bx.rs", "d/e/xc1dx.rs", "d/e/last.rs"]);
    project.write("project/.gitignore", &lines(OF_A_FILE, numbered));
    let second = lines(OF_A_FILE, |n| format!("*c{n}d*"));
    project.write("project/d/.gitignore", &second);
    project.write("project/d/e/.gitignore", "las?.rs\n");
    let (found, ended) = finder(&project);
    assert_eq!(found, ["d/e/last.rs"]);
    ended.assert_names_once(&project.root.join("d/e/.gitignore"));
    assert_eq!(ended.stderr.lines().count(), 1, "{}", ended.stderr);
    let (found, ended) = listed(&project, "d/e");
    assert_eq!(found, ["last.rs"]);
    ended.assert_names_once(&project.root.join("d/e/.gitignore"));
}

/// Nothing is left out without a message.
#[track_caller]
fn all_hold(project: &Project, expected: &[&str]) {
    let (found, ended) = finder(project);
    assert_eq!(found, expected);
    assert_eq!(ended.stderr, "");
}

#[test]
fn guard_2000_rules_with_wildcards_hold_without_a_message() {
    let names = [0, OF_A_FILE / 2, OF_A_FILE - 1, OF_A_FILE].map(target);
    for file in IGNORE_FILES {
        let project = project(&names.each_ref().map(String::as_str));
        project.write(&format!("project/{file}"), &lines(OF_A_FILE, numbered));
        all_hold(&project, &[&target(OF_A_FILE)]);
    }
}

/// Those of directories beside each other are not in force together.
#[test]
fn guard_1000_rules_in_each_of_10_directories_hold_without_a_message() {
    let project = project(&["kept.rs"]);
    for n in 0..10 {
        project.write(&format!("project/d{n}/xa999bx.rs"), "fn main() {}\n");
        let file = format!("project/d{n}/.gitignore");
        project.write(&file, &lines(1000, numbered));
    }
    all_hold(&project, &["kept.rs"]);
}

/// Of a large project, with some hundred rules with wildcards.
#[test]
fn guard_thousands_of_plain_rules_hold_without_a_message() {
    let project = project(&["out4999/a.rs", "gen/f300.c", "a.o299", "src/kept.rs"]);
    let rules = lines(5000, |n| format!("out{n}/\n/gen/f{n}.c"));
    let wild = lines(300, |n| format!("*.o{n}\nnpm-{n}.log*\n**/t{n}/*.tmp"));
    assert!(rules.len() + wild.len() <= MOST);
    project.write("project/.gitignore", &(rules + &wild));
    all_hold(&project, &["src/kept.rs"]);
}

/// An escaped wildcard is none, and neither is one in a comment.
#[test]
fn guard_escaped_wildcards_and_comments_are_not_counted() {
    let project = project(&["*2999.rs", "kept.rs"]);
    let rules = lines(3000, |n| format!("# *{n}*\n\\*{n}.rs"));
    project.write("project/.gitignore", &rules);
    all_hold(&project, &["kept.rs"]);
}

// Which rules hold.

/// More rules than the library makes one set of.
fn too_many() -> String {
    lines(12_000, |n| format!("*x{n}*"))
}

/// `rule` before the many, among them and after them.
fn with_rule(rule: &str) -> [String; 3] {
    let many = too_many();
    let middle = many.len() / 2 + many[many.len() / 2..].find('\n').unwrap() + 1;
    let (before, after) = many.split_at(middle);
    [
        format!("{rule}\n{many}"),
        format!("{before}{rule}\n{after}"),
        format!("{many}{rule}\n"),
    ]
}

#[test]
fn a_plain_rule_holds_whatever_else_its_file_has() {
    for file in IGNORE_FILES {
        for text in with_rule("secret.md") {
            let project = project(&["secret.md", "kept.md"]);
            project.write(&format!("project/{file}"), &text);
            for (found, ended) in [
                finder(&project),
                searched(&project, LIMIT),
                listed(&project, ""),
            ] {
                assert_eq!(found, ["kept.md"], "{file}");
                ended.assert_names_once(&project.root.join(file));
            }
        }
    }
}

/// The last rule that is for a name decides, whichever set it is in.
#[test]
fn an_exception_holds_over_a_rule_far_before_it() {
    let project = project(&["other.md", "kept.md", "ax7y.rs", "a.rs"]);
    let text = format!("*.md\n{}!kept.md\n", too_many());
    project.write("project/.gitignore", &text);
    let (found, ended) = finder(&project);
    assert_eq!(found, ["a.rs", "kept.md"]);
    ended.assert_names_once(&project.root.join(".gitignore"));
}

// Few rules in each of many files.

/// A sequence of letters that is the same in each run.
struct Letters(u32);

impl Letters {
    fn next(&mut self) -> char {
        self.0 = self.0.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        char::from(b'a' + (self.0 >> 16) as u8 % 26)
    }

    fn word(&mut self, length: usize) -> String {
        (0..length).map(|_| self.next()).collect()
    }
}

/// `dirs` directories one in the other, each with `rules` rules of
/// `letters` letters with a star before each, and in the last `names`
/// files with names of 200 letters, which have most of these somewhere.
/// A star after the first keeps many places in an automaton. One name for
/// each file of rules is for its last rule. All others are found, in time
/// and in the memory of a child, and nothing is said to be left out.
#[track_caller]
fn letters_with_stars(dirs: usize, rules: usize, letters: usize, names: usize, most: Duration) {
    let project = Project::new();
    let mut random = Letters(7);
    let last = format!("project/{}", "d/".repeat(dirs - 1));
    for dir in 0..dirs {
        let mut text = String::new();
        let mut name = String::new();
        for rule in 0..rules {
            let word = random.word(letters);
            let end = format!("Z{dir}x{rule}");
            let stars: String = word.chars().flat_map(|letter| ['*', letter]).collect();
            text.push_str(&format!("{stars}*{end}Z*\n"));
            name = format!("{word}{end}Z.rs");
        }
        project.write(&format!("project/{}.gitignore", "d/".repeat(dir)), &text);
        project.write(&format!("{last}{name}"), "fn main() {}\n");
    }
    for _ in 0..names {
        let name = random.word(200);
        project.write(&format!("{last}{name}.rs"), "fn main() {}\n");
    }
    let (found, ended) = searched(&project, most);
    assert_eq!(found.len(), names);
    assert!(found.iter().all(|path| !path.contains('Z')), "{found:?}");
    assert_eq!(ended.stderr, "");
}

#[test]
fn five_rules_with_twenty_stars_in_each_of_200_directories_do_not_hold_a_walk() {
    letters_with_stars(200, 5, 20, 150, Duration::from_secs(45));
}

#[test]
fn ten_rules_with_six_stars_in_each_of_100_directories_do_not_hold_a_walk() {
    letters_with_stars(100, 10, 6, 200, Duration::from_secs(30));
}

#[test]
fn four_hundred_rules_with_four_stars_in_one_file_do_not_hold_a_walk() {
    letters_with_stars(1, 400, 4, 400, LIMIT);
}
