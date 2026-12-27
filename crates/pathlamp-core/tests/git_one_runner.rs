//! Git is started in one place, `commands/git.rs`, where what a project
//! could make it run is switched off (git-runs-nothing-of-a-project).
//!
//! The check reads the product code of every crate, `crates/*/src`, as
//! rustfmt leaves it, without comment lines and test modules:
//!
//! * a string that calls git is in the runner only, and there once: the
//!   name of the program, `git`, `git.exe`, a path to one of them or to
//!   one of git's own (`git-blame`), or a command line for a shell in
//!   which one of them is a command;
//! * the files that start a program at all are the ones of [`STARTERS`];
//! * the runner starts programs (`RunSpec {`) once.
//!
//! The first goes line by line, so it does not see a name put together at
//! run time, nor one that stands inside a string of more lines. The
//! second is there for those: a new file that starts programs has to be
//! looked at. Neither sees a program that starts git itself (`codegraph`,
//! a reader's own command). Build scripts are not product code: they run
//! where the program is built.

use std::fs;
use std::path::{Path, PathBuf};

/// The one file that starts git.
const RUNNER: &str = "pathlamp-core/src/commands/git.rs";

/// The files whose product code starts programs, in order, each with
/// what it starts. Before a file joins them: does it start git, or a
/// program that a project names?
const STARTERS: [(&str, &str); 7] = [
    ("pathlamp-core/src/commands/git.rs", "git"),
    (
        "pathlamp-core/src/commands/providers/codegraph.rs",
        "codegraph",
    ),
    (
        "pathlamp-core/src/commands/user.rs",
        "the reader's own commands",
    ),
    (
        "pathlamp-platform/src/clipboard.rs",
        "the programs of the clipboard",
    ),
    ("pathlamp-platform/src/spawn.rs", "what it is given"),
    ("pathlamp-term/src/bin/fixture.rs", "itself, for the tests"),
    (
        "pathlamp-tui/src/external.rs",
        "the editor and what opens a file",
    ),
];

/// How product code starts a program: itself, or by the one function of
/// `pathlamp-platform` that takes a command line and no `RunSpec`.
const STARTS: [&str; 3] = ["RunSpec {", "Command::new(", "spawn::start("];

/// The product files of all crates, by their path from `crates/`, in
/// order, with their text. The unit tests in a directory of their own
/// are no product code.
fn product_files() -> Vec<(String, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    let mut files: Vec<(String, String)> = files
        .iter()
        .map(|file| {
            let parts: Vec<_> = file
                .strip_prefix(crates)
                .unwrap()
                .iter()
                .map(|part| part.to_str().unwrap())
                .collect();
            (parts.join("/"), fs::read_to_string(file).unwrap())
        })
        .filter(|(name, _)| !name.starts_with("pathlamp-tui/src/window_tests/"))
        .collect();
    files.sort();
    assert!(files.len() > 100, "the crates are read: {}", files.len());
    files
}

/// The names of those of `files` that start programs.
fn starters(files: &[(String, String)]) -> Vec<&str> {
    files
        .iter()
        .filter(|(_, text)| starts(text) > 0)
        .map(|(name, _)| name.as_str())
        .collect()
}

/// The lines of product code in `text`, numbered from 1.
fn product_lines(text: &str) -> Vec<(usize, &str)> {
    let mut lines = Vec::new();
    let mut for_test = false;
    let mut end: Option<String> = None;
    for (number, line) in (1..).zip(text.lines()) {
        if let Some(last) = &end {
            if line == last {
                end = None;
            }
            continue;
        }
        let code = line.trim_start();
        if code.starts_with("//") {
            continue;
        }
        if code.starts_with("#[cfg(test)]") || code.starts_with("#[cfg(all(test,") {
            for_test = true;
            continue;
        }
        if for_test && code.starts_with("#[") {
            continue;
        }
        if std::mem::take(&mut for_test) && code.contains("mod ") {
            if code.ends_with('{') {
                end = Some(format!("{}}}", &line[..line.len() - code.len()]));
            }
            continue;
        }
        lines.push((number, line));
    }
    lines
}

/// Whether `line` has a string that calls git.
fn names_git(line: &str) -> bool {
    line.split('"').skip(1).step_by(2).any(calls_git)
}

/// Whether git is a command in `string`, taken as a command line for a
/// shell; the name alone is one too.
fn calls_git(string: &str) -> bool {
    string.split(['&', '|', ';', '(', '\'']).any(|command| {
        let mut words = command
            .split_whitespace()
            .skip_while(|word| ["env", "exec"].contains(word) || word.contains('='));
        let program = words.next().unwrap_or_default();
        let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
        let git = matches!(name, "git" | "git.exe") || name.starts_with("git-");
        git && !words.next().is_some_and(prose)
    })
}

/// Whether `second`, the word after git's name, makes it a sentence about
/// git: `git blame: {}` and `git ended with ...` are messages.
fn prose(second: &str) -> bool {
    second.ends_with(':') || second == "ended"
}

fn names(text: &str) -> Vec<usize> {
    product_lines(text)
        .into_iter()
        .filter(|(_, line)| names_git(line))
        .map(|(number, _)| number)
        .collect()
}

fn starts(text: &str) -> usize {
    product_lines(text)
        .iter()
        .filter(|(_, line)| STARTS.iter().any(|start| line.contains(start)))
        .count()
}

fn rust_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn git_is_started_by_the_one_runner_only() {
    let files = product_files();
    let mut elsewhere = Vec::new();
    for (name, text) in files.iter().filter(|(name, _)| name != RUNNER) {
        for line in names(text) {
            elsewhere.push(format!("{name}:{line}"));
        }
    }
    assert!(
        elsewhere.is_empty(),
        "start git through `commands/git.rs`, which switches off what a project could make it \
         run:\n{}",
        elsewhere.join("\n")
    );
    let (_, runner) = files.iter().find(|(name, _)| name == RUNNER).unwrap();
    assert_eq!(names(runner).len(), 1, "the runner names git once");
    assert_eq!(starts(runner), 1, "the runner starts programs once");
}

#[test]
fn the_files_that_start_programs_are_known() {
    let files = product_files();
    let known = STARTERS.map(|(name, _)| name);
    assert_eq!(starters(&files), known, "see `STARTERS`");
}

#[test]
fn a_new_file_that_starts_a_program_is_found() {
    for line in [
        "    let mut running = spawn::run(RunSpec {",
        "    let out = std::process::Command::new(shell).output();",
        "    pathlamp_platform::spawn::start(&argv, &env)?;",
    ] {
        let files = [
            (
                "a/src/new.rs".to_owned(),
                format!("fn a() {{\n{line}\n}}\n"),
            ),
            ("a/src/other.rs".to_owned(), "fn b() {}\n".to_owned()),
        ];
        assert_eq!(starters(&files), ["a/src/new.rs"], "{line}");
    }
    let in_a_test = "#[cfg(test)]\nmod tests {\n    Command::new(\"true\");\n}\n";
    let files = [("a/src/new.rs".to_owned(), in_a_test.to_owned())];
    assert_eq!(starters(&files), Vec::<&str>::new());
}

#[test]
fn a_call_of_git_is_found_however_it_is_written() {
    for line in [
        "    let out = Command::new(\"git\").output();",
        "    spawn::resolve(\"git\", None, path)",
        "    program: PathBuf::from(\"/usr/bin/git\"),",
        "    let name = \"git.exe\";",
        "const PROGRAM: &str = \"git\";",
        "    shell(\"git log --oneline\");",
        "    sh(&[\"-c\", &format!(\"git show {}\", id)]);",
        "    sh(\"cd /x && git log\");",
        "    sh(\"cd /x; LC_ALL=C exec /usr/bin/git log | head\");",
        "    sh(\"echo $(git rev-parse HEAD)\");",
        "    run(\"sh -c 'git log'\");",
        "    let program = \"/usr/lib/git-core/git-blame\";",
        "    shell(\"git-show HEAD\");",
    ] {
        assert_eq!(names(&format!("fn a() {{}}\n{line}\n")), [2], "{line}");
    }
    assert_eq!(starts("let a = spawn::run(RunSpec {\n"), 1);
}

#[test]
fn what_is_no_call_of_git_is_not_found() {
    for text in [
        "// Command::new(\"git\")\n",
        "    \"git.blame\",\n",
        "    \".git\",\n",
        "    \"no program `git` (it is looked up on PATH)\",\n",
        "    format!(\"git blame: {}\", error)\n",
        "    format!(\"git ended with {status}: {message}\")\n",
        "    format!(\"git:blame:{path}\")\n",
        "    \"not a git repository (or any of the parent directories): .git\",\n",
        "    root.join(\".git-blame-ignore-revs\")\n",
        "#[cfg(test)]\nmod tests {\n    const A: &str = \"git\";\n}\n",
    ] {
        assert_eq!(names(text), Vec::<usize>::new(), "{text}");
    }
    // After a test module the product code goes on.
    let text = "#[cfg(test)]\nmod tests {\n}\nconst A: &str = \"git\";\n";
    assert_eq!(names(text), [4]);
}
