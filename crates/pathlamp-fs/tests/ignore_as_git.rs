//! An ignore file means what it means to git: for any ignore files and
//! names a walk finds what `git check-ignore --no-index` does not name.
//! Where there is no git the property is passed over, and so are the rules
//! that git before 2.52 reads another way ([`git_reads`]). Not on Windows,
//! where few of the names can be made. Story ignore-rules-as-git-reads-them.
#![cfg(unix)]

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use pathlamp_fs::{WalkOptions, walk};
use proptest::prelude::*;

// git.

/// `git` with a home of its own, `home`, and no configuration but that of
/// the repository.
fn git(home: &Path) -> Command {
    let mut command = Command::new("git");
    command.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("LC_ALL", "C");
    command
}

/// The version of git, its first two numbers, when there is one.
fn git_version() -> Option<(u32, u32)> {
    static VERSION: OnceLock<Option<(u32, u32)>> = OnceLock::new();
    *VERSION.get_or_init(|| {
        let output = git(Path::new("/")).arg("--version").output().ok()?;
        let text = String::from_utf8(output.stdout).ok()?;
        let mut numbers = text.split_whitespace().nth(2)?.split('.');
        let mut number = || numbers.next()?.parse().ok();
        Some((number()?, number()?))
    })
}

/// Whether there is a git that reads the ignore file `text` as pathlamp
/// does. In a rule by the path, git before 2.52 took two stars after plain
/// characters, as in `x**/b`, for two that stand alone.
fn git_reads(text: &[u8]) -> bool {
    let is_another_way = |line: &[u8]| {
        let line = line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(line);
        let line = line.strip_prefix(b"!").unwrap_or(line);
        let by_the_path = line.contains(&b'/');
        let line = line.strip_prefix(b"/").unwrap_or(line);
        let wildcard = line.iter().position(|byte| b"*?[\\".contains(byte));
        wildcard.is_some_and(|at| {
            by_the_path && at > 0 && line[at - 1] != b'/' && line[at..].starts_with(b"**")
        })
    };
    git_version().is_some_and(|version| {
        version >= (2, 52) || !text.split(|byte| *byte == b'\n').any(is_another_way)
    })
}

/// Those of `files`, paths in the repository `root`, that git ignores.
fn ignored_by_git(root: &Path, files: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut input = Vec::new();
    for file in files {
        input.extend(file.as_os_str().as_bytes());
        input.push(0);
    }
    let mut child = git(root.parent().unwrap())
        .arg("-C")
        .arg(root)
        .args(["-c", "core.ignoreCase=false"])
        .args(["-c", "core.precomposeUnicode=false"])
        .args(["check-ignore", "--no-index", "-z", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(&input));
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap().unwrap();
    // 1 is that none is ignored.
    assert!(
        matches!(output.status.code(), Some(0 | 1)),
        "git: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let names = output.stdout.split(|byte| *byte == 0);
    names
        .filter(|name| !name.is_empty())
        .map(|name| PathBuf::from(OsStr::from_bytes(name)))
        .collect()
}

// The trees.

struct Tree {
    /// The repository.
    root: PathBuf,
    _temp: tempfile::TempDir,
}

impl Tree {
    /// A repository with the `files`, by their paths, as far as the
    /// system can make them, and the `ignore_files`.
    fn new(files: &[Vec<u8>], ignore_files: &[(Vec<u8>, Vec<u8>)]) -> Tree {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-as-git-")
            .tempdir()
            .unwrap();
        let root = fs::canonicalize(temp.path()).unwrap().join("r");
        // What git asks of a repository.
        for dir in ["info", "objects", "refs"] {
            fs::create_dir_all(root.join(".git").join(dir)).unwrap();
        }
        fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        for file in files {
            let path = root.join(OsStr::from_bytes(file));
            let _ = fs::create_dir_all(path.parent().unwrap());
            let _ = fs::write(path, "x\n");
        }
        for (path, text) in ignore_files {
            let path = root.join(OsStr::from_bytes(path));
            if path.parent().unwrap().is_dir() {
                fs::write(path, text).unwrap();
            }
        }
        Tree { root, _temp: temp }
    }

    /// What a walk finds, hidden files too, relative to the root.
    fn walked(&self, ignore: bool) -> Vec<PathBuf> {
        let options = WalkOptions {
            ignore,
            hidden: true,
        };
        let relative = |path: PathBuf| path.strip_prefix(&self.root).unwrap().to_path_buf();
        walk(&self.root, options)
            .into_iter()
            .map(relative)
            .collect()
    }
}

/// One character of a name or a pattern, some of them not UTF-8.
fn character() -> impl Strategy<Value = &'static [u8]> {
    prop::sample::select(vec![
        &b"a"[..],
        b"a",
        b"a",
        b"b",
        b"b",
        b"c",
        b"A",
        b"1",
        b".",
        b"-",
        b"\xc3\xa9",
        b"\xc3\xa0",
        b"\xe9",
        b"\xff",
        b"*",
        b"?",
        b"[",
        b"]",
        b"\\",
        b"{",
        b"}",
        b",",
        b"!",
        b"^",
        b"#",
        b" ",
        b"\t",
        b"\r",
        b"_",
        b"~",
        b"\x0b",
        b"\x7f",
    ])
}

/// Some longer than the 64 bytes that are matched at a time.
fn name() -> impl Strategy<Value = Vec<u8>> {
    prop_oneof![
        12 => prop::collection::vec(character(), 1..5),
        1 => prop::collection::vec(character(), 50..100),
    ]
    .prop_map(|characters| characters.concat())
    .prop_filter("a name", |name| name != b"." && name != b"..")
}

fn path() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(name(), 1..4).prop_map(|names| names.join(&b'/'))
}

/// A line of parts in any order.
fn any_line() -> impl Strategy<Value = Vec<u8>> {
    let part = prop::sample::select(vec![
        &b"*"[..],
        b"*",
        b"*",
        b"**",
        b"**/",
        b"/**",
        b"/**/",
        b"***/",
        b"**//",
        b"?",
        b"?",
        b"/",
        b"/",
        b"\\",
        b"\\*",
        b"\\?",
        b"\\/",
        b"[",
        b"]",
        b"{a,b}",
        b"{a*,?b}",
        b"$",
        b"(",
        b"|",
        b"+",
        b"\0",
    ]);
    let class = prop::sample::select(vec![
        &b"[ab]"[..],
        b"[!a]",
        b"[^b]",
        b"[a-c]",
        b"[!a-b]",
        b"[c-a]",
        b"[a-]",
        b"[-a]",
        b"[a-b-c]",
        b"[]a]",
        b"[!]a]",
        b"[]-a]",
        b"[\\]]",
        b"[\\]a]",
        b"[a\\-c]",
        b"[\\a-\\c]",
        b"[!a/]",
        b"[a/]",
        b"[.-/]",
        b"[*-?]",
        b"[[]",
        b"[[a]",
        b"[\\",
        b"[!",
        b"[]",
        b"[!]",
        b"[^]",
        b"[^^]",
        b"[!!]",
        b"[a!]",
        b"[\xc3\xa9]",
        b"[\xc3\xa0-\xc3\xbc]",
        b"[!\xc3\xa9]",
        b"[\x80-\xff]",
        b"[\xe9]",
        b"[[:alpha:]]",
        b"[![:alpha:]]",
        b"[[:alnum:]]",
        b"[[:blank:]]",
        b"[[:cntrl:]]",
        b"[[:digit:]a]",
        b"[[:graph:]]",
        b"[[:lower:]]",
        b"[[:print:]]",
        b"[[:punct:]]",
        b"[[:space:]]",
        b"[[:upper:]]",
        b"[[:xdigit:]]",
        b"[[:upper:]-a]",
        b"[[:Alpha:]]",
        b"[[:nope:]]",
        b"[[:alpha]",
        b"[[:alpha]:]",
        b"[[:]",
        b"[[::]]",
        b"[[:a:b]",
    ]);
    let part = prop_oneof![3 => character(), 3 => part, 1 => class];
    prop::collection::vec(part, 0..7).prop_map(|parts| parts.concat())
}

/// How a line is made of one of the paths: which, how many of its names
/// at the end are left, and what becomes of each byte.
#[derive(Debug, Clone)]
struct Like {
    path: prop::sample::Index,
    names: usize,
    bytes: Vec<u8>,
}

impl Like {
    fn line(&self, files: &[Vec<u8>]) -> Vec<u8> {
        let path = self.path.get(files);
        let names: Vec<&[u8]> = path.split(|byte| *byte == b'/').collect();
        // Those of a directory, or of the file.
        let end = names.len() - usize::from(self.names.is_multiple_of(2) && names.len() > 1);
        let from = end.saturating_sub(self.names);
        let mut line = Vec::new();
        let mut kinds = self.bytes.iter().cycle();
        for byte in names[from..end].join(&b'/') {
            let kind = kinds.next().copied().unwrap_or(0);
            match (kind, byte) {
                (0, b'/') => line.extend(b"/**/"),
                (1, b'/') => line.extend(b"**/"),
                (2, b'/') => line.extend(b"*/"),
                (3, b'/') => line.extend(b"/**"),
                (4, b'/') => line.extend(b"\\/"),
                (_, b'/') => line.push(b'/'),
                (0, _) => line.push(b'?'),
                (1, _) => line.push(b'*'),
                (2, _) => line.extend([b'[', byte, b']']),
                (3, _) => line.extend([b'[', b'!', b'z', byte.wrapping_add(1), b']']),
                (4, _) => line.extend([b'[', b'\\', byte, b'-', b'\\', byte, b']']),
                (5, _) => line.extend(b"**"),
                (6, _) => {}
                (7..=9, _) => line.push(byte),
                _ => line.extend([b'\\', byte]),
            }
        }
        line
    }
}

fn like() -> impl Strategy<Value = Like> {
    let kind = prop_oneof![1 => 0_u8..7, 2 => 7_u8..10, 1 => Just(10)];
    (
        any::<prop::sample::Index>(),
        1_usize..4,
        prop::collection::vec(kind, 1..12),
    )
        .prop_map(|(path, names, bytes)| Like { path, names, bytes })
}

#[derive(Debug, Clone)]
enum Line {
    Any(Vec<u8>),
    Like(Like),
}

type File = (
    Vec<(&'static str, Line, &'static str)>,
    &'static str,
    bool,
    bool,
);

/// The lines of an ignore file, each with what is before and after it, the
/// start of the file, whether its lines end as on Windows, and whether the
/// last one does.
fn ignore_file() -> impl Strategy<Value = File> {
    let start = prop::sample::select(vec![
        "", "", "", "", "!", "!", "/", "!/", "**/", "\\!", "\\#", "#", " ",
    ]);
    let line = prop_oneof![any_line().prop_map(Line::Any), like().prop_map(Line::Like)];
    let end = prop::sample::select(vec![
        "", "", "", "", "", "/", "/", "/**", "/*", "*", " ", "  ", "\\ ", "\\  ", "\t", "\\", "\r",
    ]);
    (
        prop::collection::vec((start, line, end), 1..6),
        prop::sample::select(vec!["", "", "", "", "\u{feff}", "\u{feff}\u{feff}"]),
        prop::bool::weighted(0.2),
        prop::bool::weighted(0.8),
    )
}

/// Files, and ignore files by the bytes of their paths.
type Case = (Vec<Vec<u8>>, Vec<(Vec<u8>, Vec<u8>)>);

fn case() -> impl Strategy<Value = Case> {
    let place = (any::<prop::sample::Index>(), 0_usize..4);
    (
        prop::collection::vec(path(), 4..16),
        prop::collection::vec((place, ignore_file()), 1..4),
    )
        .prop_map(|(files, ignore_files)| {
            let ignore_files = ignore_files
                .into_iter()
                .map(|((path, depth), (lines, start, crlf, ended))| {
                    let path = path.get(&files);
                    let ends = (0..path.len()).filter(|at| path[*at] == b'/');
                    // In the root, in its `.git/info/exclude` or below.
                    let place = match ends.collect::<Vec<_>>().get(depth) {
                        _ if depth == 3 => b".git/info/exclude".to_vec(),
                        Some(end) => [&path[..*end], b"/.gitignore"].concat(),
                        None => b".gitignore".to_vec(),
                    };
                    let mut text = start.as_bytes().to_vec();
                    for (before, line, after) in lines {
                        let line = match line {
                            Line::Any(line) => line,
                            Line::Like(like) => like.line(&files),
                        };
                        text.extend([before.as_bytes(), &line, after.as_bytes()].concat());
                        text.extend(if crlf { &b"\r\n"[..] } else { b"\n" });
                    }
                    if !ended {
                        text.pop();
                    }
                    (place, text)
                })
                .collect();
            (files, ignore_files)
        })
}

/// `cases` cases, unless `PROPTEST_CASES` says otherwise.
fn cases(cases: u32) -> ProptestConfig {
    let set = std::env::var("PROPTEST_CASES").ok();
    let cases = set.and_then(|set| set.parse().ok()).unwrap_or(cases);
    ProptestConfig::with_cases(cases)
}

/// Text that shows every byte.
fn shown(bytes: &[u8]) -> String {
    bytes.escape_ascii().to_string()
}

#[test]
fn a_walk_finds_what_git_does_not_ignore() {
    if git_version().is_none() {
        eprintln!("passed over: there is no git");
        return;
    }
    proptest!(cases(400), |((files, ignore_files) in case())| {
        if !ignore_files.iter().all(|(_, text)| git_reads(text)) {
            return Ok(());
        }
        let tree = Tree::new(&files, &ignore_files);
        let all = tree.walked(false);
        let ignored = ignored_by_git(&tree.root, &all);
        let expected: Vec<PathBuf> =
            all.into_iter().filter(|path| !ignored.contains(path)).collect();
        let found = tree.walked(true);
        let texts: Vec<_> = ignore_files
            .iter()
            .map(|(path, text)| format!("{}: {}", shown(path), shown(text)))
            .collect();
        prop_assert_eq!(found, expected, "{:#?}", texts);
    });
}

// Each form by itself, where there is no git too.

/// The one rule `rule` of an ignore file leaves out the file `path`, or
/// does not, for git too. An `.ignore`, which git does not read, has the
/// same syntax.
#[track_caller]
fn assert_leaves_out(rule: &[u8], path: &[u8], left_out: bool) {
    let relative = PathBuf::from(OsStr::from_bytes(path));
    for file in [".gitignore", ".ignore", ".git/info/exclude"] {
        let text = [rule, b"\n"].concat();
        let is_for_git = file != ".ignore" && git_reads(&text);
        let tree = Tree::new(&[path.to_vec()], &[(file.into(), text)]);
        let all = tree.walked(false);
        assert!(all.contains(&relative), "{} was not made", shown(path));
        let what = format!("{} for {} in {file}", shown(rule), shown(path));
        assert_eq!(!tree.walked(true).contains(&relative), left_out, "{what}");
        if is_for_git {
            let ignored = ignored_by_git(&tree.root, &all);
            assert_eq!(ignored.contains(&relative), left_out, "git: {what}");
        }
    }
}

/// The names of files that git shows were left out for these.
#[test]
fn braces_are_plain_characters() {
    assert_leaves_out(b"{a,b}", b"a", false);
    assert_leaves_out(b"{a,b}", b"{a,b}", true);
    assert_leaves_out(b"*.{rs,md}", b"x.rs", false);
    assert_leaves_out(b"*.{rs,md}", b"x.{rs,md}", true);
    assert_leaves_out(b"a{", b"a{", true);
}

/// More of them than the crate could be given.
#[test]
fn any_number_of_braces_is_a_name() {
    let name = "{".repeat(100);
    assert_leaves_out(name.as_bytes(), name.as_bytes(), true);
}

#[test]
fn guard_a_question_mark_and_a_class_are_for_one_byte() {
    let e = "\u{e9}".as_bytes();
    assert_leaves_out(b"?", e, false);
    assert_leaves_out(b"??", e, true);
    assert_leaves_out(&[b"[", e, b"]"].concat(), e, false);
    assert_leaves_out(b"[!a]", e, false);
    assert_leaves_out(b"[!a][!a]", e, true);
}

#[test]
fn a_class_is_read_as_git_reads_it() {
    assert_leaves_out(b"[\\]]", b"]", true);
    assert_leaves_out(b"[]a]", b"]", true);
    assert_leaves_out(b"[a", b"[a", false);
    assert_leaves_out(b"[c-a]", b"b", false);
    assert_leaves_out(b"[c-a]x", b"cx", true);
    assert_leaves_out(b"x[!a/]", b"xb", true);
    assert_leaves_out(b"x[a/]y", b"x/y", false);
    assert_leaves_out(b"[[:digit:]]", b"7", true);
    assert_leaves_out(b"[[:digit:]]", b"d", false);
    assert_leaves_out(b"[[:nope:]]", b"n", false);
    assert_leaves_out(b"[![:alpha:]_]x", b"1x", true);
    assert_leaves_out(b"[[:punct:]]", b"-", true);
    assert_leaves_out(b"[[:space:]]x", b"\tx", true);
    assert_leaves_out(b"[[:space:]]x", b"\x0bx", false);
    assert_leaves_out(b"[[:d]", b"[", true);
    assert_leaves_out(b"[[:]", b"[", true);
    assert_leaves_out(b"[!]a]", b"]", false);
    assert_leaves_out(b"[\\a-\\c]", b"b", true);
}

/// The end of a range begins no other, and neither does a named class.
#[test]
fn a_hyphen_after_a_range_or_a_named_class_is_a_character() {
    assert_leaves_out(b"[a-c-e]", b"-", true);
    assert_leaves_out(b"[a-c-e]", b"e", true);
    assert_leaves_out(b"[a-c-e]", b"d", false);
    assert_leaves_out(b"[[:digit:]-a]", b"-", true);
    assert_leaves_out(b"[[:digit:]-a]", b"_", false);
    assert_leaves_out(b"[[:digit:]-]", b"-", true);
    assert_leaves_out(b"[a-]", b"-", true);
    assert_leaves_out(b"[a-]", b"a", true);
}

#[test]
fn stars_and_slashes_are_read_as_git_reads_them() {
    assert_leaves_out(b"***/x", b"a/b/x", true);
    assert_leaves_out(b"a/***/x", b"a/b/c/x", true);
    assert_leaves_out(b"**//", b"a/b", false);
    assert_leaves_out(b"a//b", b"a/b", false);
    assert_leaves_out(b"a/**", b"a/b/c", true);
    assert_leaves_out(b"x**/b", b"xa/b", true);
    assert_leaves_out(b"x**/b", b"xb", false);
    assert_leaves_out(b"x**/b", b"xa/c/b", false);
    assert_leaves_out(b"x/**\\/b", b"x/a/c/b", true);
    assert_leaves_out(b"x/**\\/b", b"x/b", false);
}

#[test]
fn the_end_of_a_line_is_read_as_git_reads_it() {
    assert_leaves_out(b"a\t", b"a", false);
    assert_leaves_out(b"a\t", b"a\t", true);
    assert_leaves_out(b"a  ", b"a", true);
    assert_leaves_out(b"a\\  ", b"a ", true);
    assert_leaves_out(b"a\\\\ ", b"a\\", true);
    assert_leaves_out(b"a \r", b"a", true);
    assert_leaves_out(b"a\\", b"a", false);
    assert_leaves_out(b"a\0b", b"a", true);
    assert_leaves_out(b"a\r\0b", b"a\r", true);
    assert_leaves_out(b"a\r\0b", b"a", false);
}

#[test]
fn one_byte_order_mark_is_none_of_the_text() {
    assert_leaves_out(b"\xef\xbb\xbfa", b"a", true);
    assert_leaves_out(b"\xef\xbb\xbf#a", b"#a", false);
    assert_leaves_out(b"\xef\xbb\xbf\xef\xbb\xbfa", b"a", false);
}

/// Only one before the end makes a rule be for the path.
#[test]
fn a_slash_makes_a_rule_be_for_the_path() {
    assert_leaves_out(b"a/", b"x/a/b", true);
    assert_leaves_out(b"/a/", b"x/a/b", false);
    assert_leaves_out(b"a/b", b"x/a/b", false);
    assert_leaves_out(b"b", b"x/a/b", true);
}

#[test]
fn the_last_rule_for_a_directory_decides() {
    assert_leaves_out(b"!x\nx/", b"x/a", true);
    assert_leaves_out(b"x/\n!x", b"x/a", false);
    assert_leaves_out(b"x\n!x/", b"x/a", false);
    assert_leaves_out(b"x\n!x/", b"x", true);
    // What is in a directory that is left out is not taken back.
    assert_leaves_out(b"x/\n!x/a", b"x/a", true);
    assert_leaves_out(b"x/*\n!x/a", b"x/a", false);
}

/// The crate took a line of these alone for a rule for every name.
#[test]
fn a_rule_of_nothing_is_for_nothing() {
    for nothing in [&b"!"[..], b"/", b"!/", b"//", b"\\"] {
        assert_leaves_out(nothing, b"a", false);
        assert_leaves_out(&[b"a\n", nothing].concat(), b"a", true);
    }
}
