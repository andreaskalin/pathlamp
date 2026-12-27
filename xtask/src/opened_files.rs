//! The opened-files check of `ci`: a place in the product code of
//! [`CRATES`] that opens a file, or has a library open one, goes through
//! the helper that looks at the file first, which refuses what is no
//! regular file and what is too large, and gives it a limit. Any other
//! place is listed in
//! [`EXCEPTIONS`] with its reason: a project that somebody cloned can
//! have a link to `/dev/zero` where a file is expected.

use std::path::{Path, PathBuf};

use crate::product_code::{Line, files, has_word, word_at};

/// The crates whose product code is looked at.
pub const CRATES: [&str; 5] = [
    "pathlamp-core",
    "pathlamp-fs",
    "pathlamp-git",
    "pathlamp-index",
    "pathlamp-search",
];

/// What opens a file: the standard library's functions, and those of the
/// libraries that open files by themselves. `GitignoreBuilder::add` does
/// too, see [`opens`].
const OPENERS: [&str; 16] = [
    "File::open",
    "File::open_buffered",
    "File::options",
    "OpenOptions::new",
    "OpenOptions::default",
    "fs::read",
    "fs::read_to_string",
    "fs::copy",
    "ConfigFiles::open",
    "ConfigFile::open",
    "WalkBuilder::new",
    "WalkBuilder::from_iter",
    "Walk::new",
    "WalkParallel::new",
    "Gitignore::new",
    "Gitignore::global",
];

/// A place that may open a file itself: the file, relative to the
/// workspace root, its line without the white space around it, and the
/// reason. One entry is for one line; the same line twice needs two.
pub type Exception = (&'static str, &'static str, &'static str);

pub const EXCEPTIONS: &[Exception] = &[
    (
        "crates/pathlamp-core/src/commands/doc.rs",
        "std::fs::File::open(path)",
        "a path the reader typed, which may be a pipe; a device and a socket are refused before, \
         and `refuse_special` refuses a pipe that nobody typed",
    ),
    (
        "crates/pathlamp-core/src/stream.rs",
        "Ok(Box::new(File::open(name)?))",
        "a pipe the reader typed, read as it arrives on a thread of its own",
    ),
    (
        "crates/pathlamp-core/src/state.rs",
        "fs::read(file(dir, kind, key))",
        "pathlamp's own file in the reader's state directory, which no project can write",
    ),
    (
        "crates/pathlamp-fs/src/walk.rs",
        "let mut walker = ignore::WalkBuilder::new(root);",
        "a walk with every filter of the crate off, which then opens directories only",
    ),
    (
        "crates/pathlamp-index/src/cache.rs",
        "let bytes = fs::read(file(cache, root)).ok()?;",
        "pathlamp's own file in the reader's cache directory, which no project can write",
    ),
    (
        "crates/pathlamp-search/src/history.rs",
        "fs::read(file(dir, key))",
        "pathlamp's own file in the reader's state directory, which no project can write",
    ),
];

/// Checks the product code under `root` against [`EXCEPTIONS`]. `Err`
/// names every offending file and line.
pub fn check(root: &Path) -> Result<(), String> {
    check_with(root, EXCEPTIONS)
}

/// [`check`] with the exceptions given.
pub fn check_with(root: &Path, exceptions: &[Exception]) -> Result<(), String> {
    let mut unused = exceptions.to_vec();
    let mut problems = Vec::new();
    for (file, lines) in files(root, |krate| CRATES.contains(&krate)) {
        let builds_rules = lines.iter().any(|l| has_word(&l.code, "GitignoreBuilder"));
        let found = (0..lines.len()).filter(|&at| {
            opens(&lines[at].code, builds_rules)
                || imports_opener(&lines[at..])
                || reads_without_limit(&lines[at..])
        });
        for Line { number, code } in found.map(|at| &lines[at]) {
            let listed = unused
                .iter()
                .position(|(of, line, _)| *of == file && line == code);
            match listed {
                Some(at) => {
                    unused.remove(at);
                }
                None => problems.push(format!("{file}:{number}: {code}")),
            }
        }
    }
    let gone = unused
        .iter()
        // A workspace without the crate, as a test's, has no use for it.
        .filter(|(file, ..)| {
            let krate = file.split('/').take(2).collect::<PathBuf>();
            root.join(krate).is_dir()
        })
        .map(|(file, line, _)| format!("{file}: an exception is for a line that is gone: {line}"));
    problems.extend(gone);
    let unexplained = exceptions
        .iter()
        .filter(|(_, _, reason)| reason.trim().is_empty())
        .map(|(file, line, _)| format!("{file}: an exception has no reason: {line}"));
    problems.extend(unexplained);
    if problems.is_empty() {
        return Ok(());
    }
    Err(format!(
        "opened-files: a project can have a link to a device or a pipe where a file is \
         expected; open it with `pathlamp_platform::regular` and a limit, or add the line to EXCEPTIONS in \
         xtask/src/opened_files.rs with the reason why it may be opened:\n  {}",
        problems.join("\n  ")
    ))
}

/// Whether the line `code` opens a file, or names a function that does. In
/// a file that `builds_rules` with a `GitignoreBuilder` every `add`
/// counts, as the type of what it is called on is not seen.
fn opens(code: &str, builds_rules: bool) -> bool {
    OPENERS.iter().any(|name| has_word(code, name)) || (builds_rules && code.contains(".add("))
}

/// Whether an import begins at the first of `lines` after which a file can
/// be opened and [`opens`] does not see it: of a function of `fs` by its
/// own name, or of the module or a type of [`OPENERS`] by another.
fn imports_opener(lines: &[Line]) -> bool {
    let code = lines[0].code.as_str();
    let code = match code.strip_prefix("pub") {
        Some(rest) if rest.starts_with('(') => rest.split_once(") ").map_or("", |(_, rest)| rest),
        Some(rest) => rest.trim_start(),
        None => code,
    };
    let Some(first) = code.strip_prefix("use ") else {
        return false;
    };
    let mut tree = first.to_owned();
    for line in &lines[1..] {
        if tree.contains(';') {
            break;
        }
        tree.push(' ');
        tree.push_str(&line.code);
    }
    let mut names = Vec::new();
    imported("", tree.split(';').next().unwrap_or_default(), &mut names);
    names.iter().any(|name| {
        let (path, alias) = match name.split_once(" as ") {
            Some((path, alias)) => (path, Some(alias)),
            None => (name.as_str(), None),
        };
        let path = path.strip_suffix("::self").unwrap_or(path);
        let (module, last) = path.rsplit_once("::").unwrap_or(("", path));
        let of_fs = module == "fs" || module.ends_with("::fs");
        let is_opener = |opener: &&str| opener.starts_with(&format!("{last}::"));
        (of_fs && (last == "*" || OPENERS.contains(&format!("fs::{last}").as_str())))
            || alias
                .is_some_and(|alias| alias != "_" && alias != last && OPENERS.iter().any(is_opener))
    })
}

/// Adds what the `tree` of an import names to `names`, each with the path
/// before it, which is `before` for the tree.
fn imported(before: &str, tree: &str, names: &mut Vec<String>) {
    let tree = tree.trim();
    let Some((path, group)) = tree.split_once('{') else {
        if !tree.is_empty() {
            names.push(format!("{before}{tree}"));
        }
        return;
    };
    let before = format!("{before}{path}");
    let group = group.trim_end().strip_suffix('}').unwrap_or(group);
    let (mut depth, mut start) = (0, 0);
    for (at, c) in group.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                imported(&before, &group[start..at], names);
                start = at + 1;
            }
            _ => {}
        }
    }
    imported(&before, &group[start..], names);
}

/// Whether the first of `lines` has a call of the helper, `read` or
/// `read_within`, that gives as much as there is for the limit, on that
/// line or the ones after it.
fn reads_without_limit(lines: &[Line]) -> bool {
    let code = &lines[0].code;
    ["read", "read_within"].iter().any(|name| {
        word_at(code, name).any(|at| {
            let after = &code[at + name.len()..];
            after.starts_with('(') && has_word(&arguments(after, &lines[1..]), "u64::MAX")
        })
    })
}

/// The arguments of a call, from its parenthesis in `code` to the one that
/// closes it, there or on the lines after it.
fn arguments(code: &str, lines: &[Line]) -> String {
    let mut arguments = String::new();
    let mut depth = 0;
    for code in std::iter::once(code).chain(lines.iter().map(|line| line.code.as_str())) {
        for c in code.chars() {
            depth += i32::from(c == '(') - i32::from(c == ')');
            arguments.push(c);
            if depth == 0 {
                return arguments;
            }
        }
        arguments.push(' ');
    }
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
        let root = tempfile::Builder::new()
            .prefix("pathlamp-opened-files-")
            .tempdir()
            .unwrap();
        for (path, text) in files {
            let full = root.path().join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        root
    }

    const FILE: &str = "crates/pathlamp-fs/src/lib.rs";

    fn check_text(text: &str) -> Result<(), String> {
        check_with(tree(&[(FILE, text)]).path(), &[])
    }

    /// `line`, the second of a file, fails the check.
    #[track_caller]
    fn assert_found(line: &str) {
        let error = check_text(&format!("fn a() {{}}\n{line}\n")).expect_err(line);
        assert!(error.contains(&format!("{FILE}:2")), "{line}: {error}");
    }

    #[test]
    fn a_file_opened_or_read_by_the_standard_library_is_found() {
        for line in [
            "let file = File::open(path)?;",
            "let file = std::fs::File::open(path)?;",
            "    File::open(path)?.take(8).read_to_end(&mut block)?;",
            "let file = File::options().read(true).open(path)?;",
            "let file = OpenOptions::new().read(true).open(path)?;",
            "let bytes = std::fs::read(path).ok()?;",
            "let bytes = fs::read(path).ok()?;",
            "match fs::read_to_string(&path) {",
        ] {
            assert_found(line);
        }
    }

    #[test]
    fn the_function_handed_on_or_imported_is_found() {
        for line in [
            "let bytes = path.map(std::fs::read);",
            "let files = paths.map(File::open);",
            "use std::fs::{read, metadata};",
            "use std::fs::read_to_string;",
        ] {
            assert_found(line);
        }
    }

    #[test]
    fn what_opens_a_file_in_another_way_is_found() {
        for line in [
            "let file = OpenOptions::default().read(true).open(path)?;",
            "let file = File::open_buffered(path)?;",
            "std::fs::copy(from, to)?;",
            "fs::copy(from, to)?;",
        ] {
            assert_found(line);
        }
    }

    /// Whoever imports it, and however far it is seen.
    #[test]
    fn a_reader_imported_with_a_visibility_is_found() {
        for line in [
            "pub use std::fs::{read, metadata};",
            "pub(crate) use std::fs::{read};",
            "pub(super) use std::fs::{metadata, read_to_string};",
            "pub(in crate::a) use std::fs::{read};",
            "use std::{fs::{copy, metadata}, io};",
        ] {
            assert_found(line);
        }
    }

    /// `text`, a file of its own, fails the check, which names the file.
    #[track_caller]
    fn assert_file_found(text: &str) {
        let error = check_text(text).expect_err(text);
        assert!(error.contains(&format!("{FILE}:")), "{text}: {error}");
    }

    #[test]
    fn a_reader_in_a_list_over_several_lines_is_found() {
        for text in [
            "use std::fs::{\n    metadata,\n    read,\n};\n",
            "use std::{\n    fs::{File, read_to_string},\n    io,\n};\n",
            "pub(crate) use std::{\n    fs::{\n        metadata,\n        copy,\n    },\n    io,\n};\n",
        ] {
            assert_file_found(text);
        }
    }

    /// After such an import a call does not say what it calls, so the
    /// import is what is found, or the call: one of them.
    #[test]
    fn what_opens_files_under_another_name_is_found() {
        for (import, call) in [
            ("use std::fs as files;", "files::read(path)"),
            ("use std::fs::{self as files};", "files::read(path)"),
            ("use std::{fs as files, io};", "files::read(path)"),
            ("use std::fs::File as Opened;", "Opened::open(path)"),
            (
                "use std::fs::{File as Opened, Metadata};",
                "Opened::open(path)",
            ),
            (
                "use std::fs::OpenOptions as How;",
                "How::new().read(true).open(path)",
            ),
            ("use std::fs::read as bytes_of;", "bytes_of(path)"),
        ] {
            assert_file_found(&format!("{import}\nfn a() {{\n    {call};\n}}\n"));
        }
        assert_file_found(
            "use std::fs::{\n    File as Opened,\n    Metadata,\n};\nfn a() {\n    Opened::open(path);\n}\n",
        );
    }

    /// The helper asked for as much as there is: a file has no limit then.
    #[test]
    fn the_helper_without_a_limit_is_found() {
        for line in [
            "let bytes = regular::read(path, u64::MAX).ok()?;",
            "let bytes = regular::read(&dir.join(name), u64::MAX)?;",
            "let bytes = regular::read_within(path, u64::MAX, &patience)?;",
            "let bytes = pathlamp_platform::regular::read(path, u64::MAX)?;",
            "let bytes = regular::read(path, std::u64::MAX)?;",
        ] {
            assert_found(line);
        }
        assert_file_found(
            "fn a() {\n    let bytes = regular::read(\n        &dir.join(name),\n        u64::MAX,\n    )?;\n}\n",
        );
    }

    /// The libraries that open files by themselves.
    #[test]
    fn a_library_that_opens_files_is_found() {
        for line in [
            "let files = ConfigFiles::open(path, None::<&Path>);",
            "let file = ConfigFile::open(path);",
            "let mut walker = ignore::WalkBuilder::new(root);",
            "let mut walker = WalkBuilder::new(root);",
            "let (rules, error) = Gitignore::new(path);",
            "let (rules, error) = Gitignore::global();",
        ] {
            assert_found(line);
        }
        let error = check_text(
            "fn a() {\n    let mut builder = GitignoreBuilder::new(dir);\n    \
             builder.add(dir.join(\".gitignore\"));\n}\n",
        )
        .unwrap_err();
        assert!(error.contains(&format!("{FILE}:3")), "{error}");
    }

    #[test]
    fn every_place_in_each_of_the_crates_is_named_and_no_other_crate() {
        let call = "fn a() {\n    fs::read(\"a\");\n    fs::read(\"b\");\n}\n";
        let files: Vec<String> = CRATES
            .iter()
            .map(|name| format!("crates/{name}/src/deep/down.rs"))
            .collect();
        let mut all: Vec<(&str, &str)> = files.iter().map(|f| (f.as_str(), call)).collect();
        all.push(("crates/pathlamp-platform/src/fs.rs", call));
        all.push(("xtask/src/main.rs", call));
        let error = check_with(tree(&all).path(), &[]).unwrap_err();
        for file in &files {
            for line in [2, 3] {
                assert!(error.contains(&format!("{file}:{line}")), "{error}");
            }
        }
        assert!(!error.contains("pathlamp-platform/src"), "{error}");
        assert!(!error.contains("xtask/src/main.rs"), "{error}");
    }

    const LINE: &str = "let bytes = fs::read(path)?;";

    #[test]
    fn an_exception_is_for_one_line_of_one_file() {
        let once = format!("fn a() {{\n    {LINE}\n}}\n");
        let twice = format!("fn a() {{\n    {LINE}\n    {LINE}\n}}\n");
        let list = [(FILE, LINE, "the reader typed the path")];
        assert_eq!(check_with(tree(&[(FILE, &once)]).path(), &list), Ok(()));
        let error = check_with(tree(&[(FILE, &twice)]).path(), &list).unwrap_err();
        assert!(error.contains(&format!("{FILE}:3")), "{error}");
        let both = [list[0], list[0]];
        assert_eq!(check_with(tree(&[(FILE, &twice)]).path(), &both), Ok(()));
        let other = "crates/pathlamp-core/src/lib.rs";
        let root = tree(&[(FILE, &once), (other, &once)]);
        let error = check_with(root.path(), &list).unwrap_err();
        assert!(error.contains(&format!("{other}:2")), "{error}");
        assert!(!error.contains(&format!("{FILE}:2")), "{error}");
    }

    #[test]
    fn an_exception_for_a_line_that_is_gone_or_without_a_reason_fails() {
        let gone = [(FILE, LINE, "the reader typed the path")];
        let error = check_with(tree(&[(FILE, "fn a() {}\n")]).path(), &gone).unwrap_err();
        assert!(error.contains(FILE) && error.contains(LINE), "{error}");
        let text = format!("fn a() {{\n    {LINE}\n}}\n");
        let unexplained = [(FILE, LINE, "")];
        let error = check_with(tree(&[(FILE, &text)]).path(), &unexplained).unwrap_err();
        assert!(error.contains(FILE), "{error}");
    }

    #[test]
    fn what_opens_no_file_passes() {
        let text = "//! As `std::fs::read(path)` does.\n\
                    /// Not `File::open(path)`.\n\
                    // fs::read(path)\n\
                    use std::fs::{self, File, Metadata};\n\
                    fn a(mut file: File, dir: &Path) {\n    \
                        fs::read_dir(dir);\n    \
                        fs::read_link(dir);\n    \
                        fs::metadata(dir);\n    \
                        file.read_to_string(&mut text);\n    \
                        set.add(dir.join(\"a\"));\n\
                    }\n";
        assert_eq!(check_text(text), Ok(()));
    }

    #[test]
    fn guard_imports_and_limits_that_open_no_file_pass() {
        let text = "use std::fs::{\n    self,\n    File,\n    Metadata,\n};\n\
                    pub(crate) use std::fs::{DirEntry, Metadata as Known};\n\
                    use std::io::{\n    self,\n    Read as _,\n    copy,\n};\n\
                    use crate::list::{\n    read,\n    copy,\n};\n\
                    fn a(path: &Path) {\n    \
                        let bytes = regular::read(path, LARGEST)?;\n    \
                        let none = u64::MAX;\n    \
                        let options = Options::default();\n    \
                        io::copy(&mut from, &mut to)?;\n\
                    }\n";
        assert_eq!(check_text(text), Ok(()));
    }

    #[test]
    fn a_test_module_passes_and_the_code_after_it_does_not() {
        let module = "#[cfg(test)]\nmod tests {\n    fn b() {\n        \
                      fs::read(\"b\");\n    }\n}\n";
        assert_eq!(check_text(module), Ok(()));
        let root = tree(&[
            (FILE, "#[cfg(test)]\nmod checks;\n"),
            (
                "crates/pathlamp-fs/src/checks.rs",
                "fn a() { fs::read(\"a\"); }\n",
            ),
            (
                "crates/pathlamp-fs/tests/a.rs",
                "fn a() { fs::read(\"a\"); }\n",
            ),
        ]);
        assert_eq!(check_with(root.path(), &[]), Ok(()));
        let error = check_text(&format!("{module}fn c() {{ fs::read(\"c\"); }}\n")).unwrap_err();
        assert!(error.contains(&format!("{FILE}:7")), "{error}");
        assert!(!error.contains(&format!("{FILE}:4")), "{error}");
    }

    #[test]
    fn the_workspace_passes_the_check() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        assert_eq!(check(root), Ok(()));
    }
}
