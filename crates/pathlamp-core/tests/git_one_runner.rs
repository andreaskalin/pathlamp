//! Git is started in one place, `commands/git.rs`, where what a project
//! could make it run is switched off (git-runs-nothing-of-a-project).
//!
//! The check reads the product code of every crate, `crates/*/src`, as
//! rustfmt leaves it, without comment lines and test modules:
//!
//! * the name of the program, a string that is `git`, `git.exe` or a path
//!   to one of them, or a command line that begins with `git `, is in the
//!   runner only, and there once;
//! * the runner starts programs (`RunSpec {`) once.
//!
//! It does not see a name put together at run time, nor a program that
//! starts git itself (`codegraph`, a reader's own command). Build scripts
//! are not product code: they run where the program is built.

use std::fs;
use std::path::{Path, PathBuf};

/// The one file that starts git.
const RUNNER: &str = "pathlamp-core/src/commands/git.rs";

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

/// Whether `line` has a string that names the program git.
fn names_git(line: &str) -> bool {
    line.split('"').skip(1).step_by(2).any(|string| {
        let program = string.split(' ').next().unwrap_or_default();
        let name = program.rsplit(['/', '\\']).next().unwrap_or_default();
        let whole = program.len() == string.len() || name == program;
        whole && matches!(name, "git" | "git.exe") && !prose(string)
    })
}

/// Whether `string` is a sentence about git: `git blame: {}` and `git
/// ended with ...` are messages, `git blame --porcelain` is a call.
fn prose(string: &str) -> bool {
    string.contains("{}") || string.contains(": ") || string.contains("ended with")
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
        .filter(|(_, line)| line.contains("RunSpec {") || line.contains("Command::new("))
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
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).unwrap() {
        let src = entry.unwrap().path().join("src");
        if src.is_dir() {
            rust_files(&src, &mut files);
        }
    }
    files.sort();
    assert!(files.len() > 100, "the crates are read: {}", files.len());
    let mut elsewhere = Vec::new();
    for file in &files {
        if file.ends_with(RUNNER) {
            continue;
        }
        let text = fs::read_to_string(file).unwrap();
        for line in names(&text) {
            elsewhere.push(format!("{}:{line}", file.display()));
        }
    }
    assert!(
        elsewhere.is_empty(),
        "start git through `commands/git.rs`, which switches off what a project could make it \
         run:\n{}",
        elsewhere.join("\n")
    );
    let runner = fs::read_to_string(crates.join(RUNNER)).unwrap();
    assert_eq!(names(&runner).len(), 1, "the runner names git once");
    assert_eq!(starts(&runner), 1, "the runner starts programs once");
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
        "#[cfg(test)]\nmod tests {\n    const A: &str = \"git\";\n}\n",
    ] {
        assert_eq!(names(text), Vec::<usize>::new(), "{text}");
    }
    // After a test module the product code goes on.
    let text = "#[cfg(test)]\nmod tests {\n}\nconst A: &str = \"git\";\n";
    assert_eq!(names(text), [4]);
}
