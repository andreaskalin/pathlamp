//! An `.editorconfig` made to cost much costs little: whatever is in it,
//! it is read and matched in a time and in memory that its size bounds
//! (story editorconfig-in-bounded-time). Every look-up is made by a child
//! process with limits, see `editorconfig_common/child.rs`.
#![cfg(target_os = "linux")]

mod editorconfig_common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use editorconfig_common::child::{self, Answer};
use editorconfig_common::{Rng, Tree};

/// The largest `.editorconfig` that is read, in bytes.
const LARGEST_FILE: usize = 128 << 10;
/// The most that is read of all the files of one look-up.
const LARGEST_TOTAL: usize = 256 << 10;
/// The longest name of a section, in characters.
const LONGEST_NAME: usize = 4096;

/// The beginning of `text`, for a message.
fn short(text: &str) -> String {
    let begin: String = text.chars().take(40).collect();
    begin.escape_debug().to_string()
}

/// What a look-up may take: a little, and more for each KiB of the files
/// that are read. The time is for a build without optimisation, which
/// needs ten times that of a release.
#[track_caller]
fn assert_cheap(answer: &Answer, bytes: usize, what: &str) {
    let kib = u32::try_from(bytes.div_ceil(1024)).unwrap();
    let time = Duration::from_millis(50) + Duration::from_millis(10) * kib;
    assert!(
        answer.took <= time,
        "{what}: {:?} for {bytes} bytes, more than {time:?}",
        answer.took
    );
    let memory = (4 << 20) + 16 * bytes;
    assert!(
        answer.memory <= memory,
        "{what}: {} bytes of memory for {bytes}, more than {memory}",
        answer.memory
    );
}

#[test]
fn child_that_looks_up() {
    child::look_up_what_is_asked();
}

/// A section for the name `pattern`.
fn section(pattern: &str) -> String {
    format!("[{pattern}]\ntab_width = 7\n")
}

/// The file with the sections `patterns` between two for all files, of
/// which the last says `charset = latin1`: that shows that it was read
/// to its end.
fn file_of(patterns: &[String]) -> String {
    let mut text = "root = true\n[*]\ntab_width = 5\n".to_owned();
    for pattern in patterns {
        text += &section(pattern);
    }
    text + "[*]\ncharset = latin1\n"
}

/// As many of the sections `patterns`, over and over, as one file holds.
fn full_file_of(patterns: &[String]) -> String {
    let mut left = LARGEST_FILE - file_of(&[]).len();
    let fitting = patterns.iter().cycle().take_while(|pattern| {
        let size = section(pattern).len();
        let fits = size <= left;
        left -= if fits { size } else { 0 };
        fits
    });
    file_of(&fitting.cloned().collect::<Vec<_>>())
}

/// `pattern`, once and in a file full of it, beside a file with each of
/// `names`, is answered cheaply; the answer is `width`, where one is
/// certain, and all of the file was read.
#[track_caller]
fn assert_answered(pattern: &str, names: &[&str], width: Option<u8>) {
    assert!(pattern.chars().count() <= LONGEST_NAME, "{}", pattern.len());
    let tree = Tree::new();
    let patterns = [pattern.to_owned()];
    let files = [file_of(&patterns), full_file_of(&patterns)];
    let mut paths = Vec::new();
    for (dir, text) in ["one", "full"].iter().zip(&files) {
        tree.write(&format!("{dir}/.editorconfig"), text);
        paths.extend(names.iter().map(|name| tree.root.join(dir).join(name)));
    }
    let answers = child::look_up(&paths);
    for (i, answer) in answers.iter().enumerate() {
        let name = names[i % names.len()];
        let what = format!("[{}...] and {}", short(pattern), short(name));
        assert_cheap(answer, files[i / names.len()].len(), &what);
        assert!(answer.found.latin1, "{what}: read to the end");
        match width {
            Some(_) => assert_eq!(answer.found.tab_width, width, "{what}"),
            None => assert!(matches!(answer.found.tab_width, Some(5 | 7)), "{what}"),
        }
    }
}

/// `part` as many times as a section's name holds.
fn repeated(part: &str) -> String {
    part.repeat(LONGEST_NAME / part.chars().count())
}

/// `count` times `a`, then `end`.
fn many_a(count: usize, end: &str) -> String {
    "a".repeat(count) + end
}

/// Names that a pattern of many `a` is for but for one character: at the
/// end, at the start and in the middle, wherever a matcher begins.
fn near_misses() -> [String; 3] {
    let many = many_a(125, "");
    [
        format!("{many}{many}b"),
        format!("b{many}{many}"),
        format!("{many}b{many}"),
    ]
}

#[test]
fn alternatives_that_begin_alike_are_answered() {
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    for count in [20, 28, 30, 170, 682] {
        assert_answered(&"{a,aa}".repeat(count), &[end, start, middle], Some(5));
    }
    let pattern = "{a,aa}".repeat(100);
    assert_answered(&pattern, &[&many_a(150, "")], Some(7));
    assert_answered(&"{a*,*a,aa}".repeat(100), &[end, start, middle], Some(7));
    assert_answered(&repeated("{,a,?}"), &[end, start, middle], Some(7));
    assert_answered(&repeated("{a,a,a,a,a,a,a}"), &[end, start, middle], Some(5));
}

#[test]
fn guard_many_stars_are_answered() {
    let deep = "a/".repeat(100) + "b";
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    for part in ["*a", "**a", "*?", "*[ab]", "*{a,b}", "a*", "**/"] {
        assert_answered(
            &(repeated(part) + "c")[1..],
            &[end, start, middle, &deep],
            Some(5),
        );
    }
    assert_answered(&repeated("*"), &[end, start, middle, &deep], None);
    assert_answered(&("*a".repeat(100) + "*"), &[end, start, middle], Some(7));
}

#[test]
fn guard_nested_braces_are_answered() {
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    for (open, close) in [
        ("{a,", "}"),
        ("{", ",a}"),
        ("{a,{a,b},", "}"),
        ("{*,", "a}"),
    ] {
        let count = LONGEST_NAME / (open.len() + close.len());
        let pattern = open.repeat(count) + "a" + &close.repeat(count);
        let pattern: String = pattern.chars().take(LONGEST_NAME).collect();
        assert_answered(&pattern, &[end, start, middle, "a"], None);
    }
    // Each inside of the one before it, which says twice as much.
    let mut pattern = "a".to_owned();
    while 2 * pattern.len() + 3 <= LONGEST_NAME {
        pattern = format!("{{{pattern},{pattern}}}");
    }
    assert_answered(&pattern, &[end, start, middle, "a"], None);
}

#[test]
fn braces_and_brackets_that_are_not_closed_are_answered() {
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    for part in [
        "{", "}", "{a,", ",", "[", "[a", "[!", "[a-", "{1..", "]", "{[", "{}", "\\", "\\\\", "/{",
        "{a/", "[/",
    ] {
        let mut pattern = repeated(part);
        // A single escape character at the end of an odd number of them.
        if part == "\\" {
            pattern.pop();
        }
        assert_answered(&pattern, &[end, start, middle, "a", "x/y"], None);
    }
}

#[test]
fn wide_classes_are_answered() {
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    let all = "[\u{2}-\u{10ffff}]";
    assert_answered(&all.repeat(100), &[end, start, middle], Some(5));
    assert_answered(&all.repeat(200), &[&many_a(200, "")], Some(7));
    assert_answered(
        &repeated("[!\u{2}-\u{10ffff}]"),
        &[end, start, middle],
        Some(5),
    );
    // As many ranges as there is place for in one class.
    let ranges: String = (0..1360u32)
        .map(|i| {
            let first = char::from_u32(0x4e00 + i * 10).unwrap();
            let last = char::from_u32(0x4e00 + i * 10 + 7).unwrap();
            format!("{first}-{last}")
        })
        .collect();
    assert_answered(&format!("[{ranges}]"), &["\u{4e01}"], Some(7));
    assert_answered(&format!("[!{ranges}]"), &["\u{4e01}"], Some(5));
    let overlapping = "\u{2}-\u{10ffff}".repeat(1360);
    assert_answered(&format!("[{overlapping}]"), &["a"], Some(7));
}

#[test]
fn guard_ranges_of_numbers_of_any_size_are_answered() {
    let digits = "1".repeat(250);
    let nearly = "1".repeat(250) + "x";
    for range in [
        "{1..999999999}",
        "{-9223372036854775808..9223372036854775807}",
        "{1..99999999999999999999999999999999999999}",
        "{-1..1}",
        "{0..9}",
    ] {
        assert_answered(range, &["5", "-", "x"], None);
        assert_answered(
            &repeated(range),
            &[&digits, &nearly, &("x".to_owned() + &digits)],
            None,
        );
    }
    let long = format!("{{{}..{}}}", "1".repeat(500), "9".repeat(500));
    assert_answered(&long, &[&digits], None);
    assert_answered("{1..999999999}", &["1234567"], Some(7));
}

/// The longest path in the tests of numbers: near the longest that Linux
/// opens.
const LONG_PATH: usize = 4090;

/// The path of a file below `dir`, of [`LONG_PATH`] bytes, with `unit` over
/// and over in names as long as names are.
fn long_path(dir: &Path, unit: &str) -> PathBuf {
    let mut path = dir.to_str().unwrap().to_owned();
    let mut units = unit.chars().cycle();
    while path.len() < LONG_PATH {
        let long = (LONG_PATH - path.len() - 1).min(250);
        // Room for a slash and another name, or none is left.
        let long = if LONG_PATH - path.len() - 1 == long + 1 {
            long - 1
        } else {
            long
        };
        path.push('/');
        path.extend(units.by_ref().take(long));
    }
    assert_eq!(path.len(), LONG_PATH);
    path.into()
}

/// A range of numbers of 64 bits, with as many digits as there are and
/// other ones each time, or a short one: a file has more of those.
fn long_range(kind: usize, rng: &mut Rng) -> String {
    let mut long = || 1_000_000_000_000_000_000 + rng.next() % 8_000_000_000_000_000_000;
    match kind {
        0 => format!("{{-{}..{}}}", long(), long()),
        1 => format!("{{1..{}}}", long()),
        2 => format!("{{{}..{}}}", long(), long()),
        3 => format!("{{-{}..-{}}}", long(), long()),
        4 => "{0..5555}".to_owned(),
        _ => format!("{{-1..{}}}", long()),
    }
}

/// A file as large as one may be of sections with as many of the ranges
/// `kind` in each name as `most` lets in, each at every place of a path:
/// as alternatives, or one after the other.
fn file_of_ranges(kind: usize, alternatives: bool, most: usize, rng: &mut Rng) -> String {
    let end = "[*]\ncharset = latin1\n";
    let mut text = "root = true\n[*]\ntab_width = 5\n".to_owned();
    loop {
        let mut names = String::new();
        for i in 0.. {
            let range = long_range(kind, rng);
            let next = match (alternatives, i) {
                (true, 0) => range,
                (true, _) => format!(",{range}"),
                (false, _) => format!("**{range}"),
            };
            if i > 0 && names.len() + next.len() + 4 > most {
                break;
            }
            names += &next;
        }
        if alternatives {
            names = format!("**{{{names},}}");
        }
        let section = format!("[{names}]\ntab_width=7\n");
        if text.len() + section.len() + end.len() > LARGEST_FILE {
            return text + end;
        }
        text += &section;
    }
}

/// Whatever number a range has and however long the path is, a file full of
/// them has the time that its size gives it.
#[track_caller]
fn assert_ranges_answered(alternatives: bool, most: usize) {
    let mut rng = Rng(7);
    let tree = Tree::new();
    let mut asked = Vec::new();
    for kind in 0..6 {
        let text = file_of_ranges(kind, alternatives, most, &mut rng);
        let settings = tree.write(&format!("{kind}/.editorconfig"), &text);
        for unit in [
            "1",
            "10",
            "-1",
            "9223372036854775807",
            "-5000000000000000000",
            "31415926535897932384626433832795028841971-",
        ] {
            let path = long_path(settings.parent().unwrap(), unit);
            asked.push((kind, unit, text.len(), path));
        }
    }
    let paths: Vec<PathBuf> = asked.iter().map(|(.., path)| path.clone()).collect();
    let answers = child::look_up(&paths);
    let slowest = answers
        .iter()
        .zip(&asked)
        .max_by_key(|(answer, _)| answer.took);
    let (answer, (kind, unit, ..)) = slowest.unwrap();
    println!(
        "the slowest: {:?} for ranges {kind} and {unit}",
        answer.took
    );
    for (answer, (kind, unit, bytes, _)) in answers.iter().zip(&asked) {
        assert!(answer.found.latin1, "read to the end");
        assert!(matches!(answer.found.tab_width, Some(5 | 7)));
        assert_cheap(answer, *bytes, &format!("ranges {kind} and {unit}"));
    }
}

#[test]
fn guard_long_ranges_as_alternatives_and_a_long_path_are_answered() {
    assert_ranges_answered(true, LONGEST_NAME);
}

#[test]
fn guard_long_ranges_one_after_the_other_and_a_long_path_are_answered() {
    assert_ranges_answered(false, LONGEST_NAME);
}

#[test]
fn guard_many_sections_with_a_long_range_and_a_long_path_are_answered() {
    assert_ranges_answered(false, 0);
}

#[test]
fn thousands_of_sections_are_answered() {
    let misses = near_misses();
    let [end, start, middle] = misses.each_ref().map(String::as_str);
    for pattern in ["*", "a", "*b", "**", "{a,b}", "[!b]", "*{a,b}", "a*b"] {
        assert_answered(pattern, &[end, start, middle, "x/y"], None);
    }
    // With nothing in them there are the most.
    let tree = Tree::new();
    let text = file_of(&[]) + &"[*]\n".repeat((LARGEST_FILE - file_of(&[]).len()) / 4);
    let path = tree.write(".editorconfig", &text).with_file_name(end);
    let answer = child::look_up(&[path])[0];
    assert_cheap(&answer, text.len(), "empty sections");
    assert_eq!(answer.found.tab_width, Some(5));
}

/// A line of the whole file is no section, or one with too long a name,
/// and does not hurt the rest unless it is no line at all.
#[test]
fn a_line_as_long_as_the_file_is_answered() {
    for (first, part, last, width) in [
        ("#", "[", "", 5),
        ("", " ", "", 5),
        ("key", "k", " = 1", 5),
        ("key = ", "[a", "", 5),
        ("tab_width = ", "1", "", 0),
        ("[", "{a,", "]", 5),
        ("[", "[", "]", 5),
        ("[", "*a", "]", 5),
        ("[", "{a,aa}", "]", 5),
        ("[", "é", "]", 5),
    ] {
        let start = "root = true\n[*]\ntab_width = 5\n";
        let room = LARGEST_FILE - start.len() - first.len() - last.len() - 1;
        let middle = part.repeat(room / part.len());
        let text = format!("{start}{first}{middle}{last}\n");
        let tree = Tree::new();
        let settings = tree.write(".editorconfig", &text);
        let paths = near_misses().map(|name| settings.with_file_name(name));
        let what = format!("{first}{part}...{last}");
        for answer in child::look_up(&paths) {
            assert_cheap(&answer, text.len(), &what);
            assert_eq!(answer.found.tab_width.unwrap_or(0), width, "{what}");
        }
    }
}

#[test]
fn braces_nested_as_deep_as_the_file_is_large_are_answered() {
    for (open, close) in [("{a,", "}"), ("{", ",a}"), ("{", "}")] {
        let start = "root = true\n[*]\ntab_width = 5\n";
        let count = (LARGEST_FILE - start.len() - 3) / (open.len() + close.len());
        let text = format!("{start}[{}{}]\n", open.repeat(count), close.repeat(count));
        let tree = Tree::new();
        let settings = tree.write(".editorconfig", &text);
        let answer = child::look_up(&[settings.with_file_name("a.rs")])[0];
        assert_cheap(&answer, text.len(), open);
        assert_eq!(answer.found.tab_width, Some(5), "{open}...{close}");
    }
}

/// What the random patterns are made of.
const PIECES: &[&str] = &[
    "a",
    "b",
    "aa",
    "1",
    "-",
    "é",
    "\u{10ffff}",
    ".",
    " ",
    "*",
    "*",
    "**",
    "?",
    "/",
    "/**/",
    "{",
    "{",
    "{a,",
    "{a,aa}",
    "{*a,",
    "{,",
    ",",
    ",",
    "}",
    "}",
    "}",
    "[",
    "[!",
    "[a-",
    "]",
    "[ab]",
    "[!b]",
    "[\u{2}-\u{10ffff}]",
    "[a-z0-9]",
    "{1..9}",
    "{-5..500}",
    "{0..18446744073709551616}",
    "{1..",
    "..",
    "\\",
    "\\\\",
    "\\]",
    "!",
    "#",
    ";",
];

/// A pattern as [`PIECES`] make it, or one of them repeated or nested, of
/// at most the longest name of a section.
fn some_pattern(rng: &mut Rng) -> String {
    let long = [8, 40, 200, LONGEST_NAME][rng.below(4)];
    let some = |rng: &mut Rng, most: usize| -> String {
        (0..=rng.below(most)).map(|_| rng.pick(PIECES)).collect()
    };
    let mut pattern = match rng.below(4) {
        0 => {
            let part = some(rng, 6);
            part.repeat(1 + long / part.chars().count())
        }
        1 => {
            let (open, close) = (some(rng, 3), some(rng, 3));
            let count = 1 + long / (open.chars().count() + close.chars().count());
            open.repeat(count) + &some(rng, 3) + &close.repeat(count)
        }
        _ => {
            let mut pattern = String::new();
            while pattern.chars().count() < long {
                pattern += rng.pick(PIECES);
            }
            pattern
        }
    };
    if rng.percent(10) {
        pattern.push('\\');
    }
    pattern.chars().take(long).collect()
}

/// A name that a pattern may match but for its end.
fn some_name(pattern: &str, rng: &mut Rng) -> String {
    let long = 1 + rng.below(250);
    let from: Vec<char> = match rng.below(3) {
        0 => vec!['a'],
        1 => "aab1".chars().collect(),
        _ => pattern
            .chars()
            .filter(|c| !"*?[]{},\\!/\u{0}".contains(*c))
            .chain(['a'])
            .collect(),
    };
    let mut name = String::new();
    while name.len() + 5 < long {
        name.push(rng.pick(&from));
    }
    if rng.percent(30) {
        name = format!("{}/{name}", "a/".repeat(rng.below(60)) + "a");
    }
    let odd = rng.pick(&["b", "a", "1", "x"]);
    if rng.percent(50) {
        name + odd
    } else {
        odd.to_owned() + &name
    }
}

fn random_files_are_answered(seeds: std::ops::Range<u64>) {
    let mut files = Vec::new();
    for seed in seeds {
        let mut rng = Rng(seed);
        let count = [1, 1, 3, 40][rng.below(4)];
        let patterns: Vec<String> = (0..count).map(|_| some_pattern(&mut rng)).collect();
        let mut text = file_of(&patterns);
        if rng.percent(30) || text.len() > LARGEST_FILE {
            text = full_file_of(&patterns);
        }
        let tree = Tree::new();
        let settings = tree.write(".editorconfig", &text);
        let name = some_name(&patterns[0], &mut rng);
        files.push((seed, settings.with_file_name(name), text, tree));
    }
    let paths: Vec<PathBuf> = files.iter().map(|(_, path, ..)| path.clone()).collect();
    for (answer, (seed, path, text, _)) in child::look_up(&paths).iter().zip(&files) {
        let what = format!(
            "seed {seed}, {}",
            short(path.file_name().unwrap().to_str().unwrap())
        );
        assert_cheap(answer, text.len(), &what);
        assert!(answer.found.latin1, "{what}: read to the end");
        assert!(matches!(answer.found.tab_width, Some(5 | 7)), "{what}");
    }
}

#[test]
fn random_hostile_files_are_answered_1() {
    random_files_are_answered(0..150);
}

#[test]
fn random_hostile_files_are_answered_2() {
    random_files_are_answered(1000..1150);
}

#[test]
fn random_hostile_files_are_answered_3() {
    random_files_are_answered(2000..2150);
}

/// The directories in [`nested`].
const DEPTH: usize = 1500;

/// Directories in one another, as long a path as Linux has, each with the
/// name `name` and a link to the `.editorconfig` `text`.
struct Nested {
    tree: Tree,
    file: PathBuf,
}

fn nested(name: &str, text: &str) -> Nested {
    let tree = Tree::new();
    let shared = tree.write("shared", text);
    let mut dir = tree.root.clone();
    for _ in 0..DEPTH {
        dir.push(name);
        std::fs::create_dir(&dir).unwrap();
        std::os::unix::fs::symlink(&shared, dir.join(".editorconfig")).unwrap();
    }
    let file = dir.join("a.rs");
    Nested { tree, file }
}

impl Drop for Nested {
    /// From the innermost outwards, with no directory held open.
    fn drop(&mut self) {
        let top = self.tree.root.clone();
        let mut dir: &Path = self.file.parent().unwrap();
        while dir != top {
            let _ = std::fs::remove_file(dir.join(".editorconfig"));
            let _ = std::fs::remove_dir(dir);
            dir = dir.parent().unwrap();
        }
    }
}

/// No file here is the root, so what is asked is only the width that the
/// nearest gives.
#[track_caller]
fn assert_nested_answered(text: &str, width: u8) {
    assert_answered_in("d", text, width);
}

/// [`assert_nested_answered`] in directories of the name `name`.
#[track_caller]
fn assert_answered_in(name: &str, text: &str, width: u8) {
    let nested = nested(name, text);
    let answer = child::look_up(std::slice::from_ref(&nested.file))[0];
    let read = (text.len() * DEPTH).min(LARGEST_TOTAL);
    // Something for each directory: a file is opened there, along a path of
    // up to 1,500 names, and that is the system's time, which counts too and
    // is four times as much in a container on GitHub's machines.
    assert_cheap(&answer, read + DEPTH * 256, &short(text));
    assert_eq!(answer.found.tab_width, Some(width));
    // Of all the files above the total one is named.
    let above = text.len() * DEPTH > LARGEST_TOTAL;
    assert_eq!(answer.named, usize::from(above));
}

/// `text` made as large as a file may be, by comments.
fn padded(mut text: String) -> String {
    text += "#";
    text += &"x".repeat(LARGEST_FILE - text.len());
    text
}

#[test]
fn directories_with_a_file_at_the_limit_each_are_answered() {
    let ordinary = "[*]\nindent_style = space\n[*.rs]\ntab_width = 7\n[*.md]\ntab_width = 2\n";
    assert_nested_answered(&padded(ordinary.to_owned()), 7);
    let sections = ordinary.repeat(LARGEST_FILE / ordinary.len());
    assert_nested_answered(&padded(sections), 7);
}

#[test]
fn guard_directories_with_a_small_file_each_are_answered() {
    let ordinary = "[*]\nindent_style = space\n[*.rs]\ntab_width = 7\n[*.md]\ntab_width = 2\n";
    assert_nested_answered(ordinary, 7);
    // All of them together are just what is read, and each is for a path
    // of up to 3,000 characters.
    let paths = format!("{}[**.rs]\ntab_width = 7\n", section("**/d/**/d/**x"));
    let paths = paths.repeat(LARGEST_TOTAL / DEPTH / paths.len());
    assert_nested_answered(&paths, 7);
}

/// Each file has the path below its own directory, which is full of numbers:
/// what is found out about them once for each has to cost little too.
#[test]
fn guard_directories_with_a_few_ranges_each_are_answered() {
    let text = section("*.rs") + &section("**{1..9223372036854775807}/{-20..5555}/**x");
    assert!(text.len() * DEPTH <= LARGEST_TOTAL);
    assert_answered_in("1", &text, 7);
}

#[test]
fn directories_with_a_hostile_file_each_are_answered() {
    let text = section("*.rs") + &section(&"{a,aa}".repeat(170));
    assert_nested_answered(&text, 7);
    let first = section("*.rs");
    let hostile = section(&repeated("**d"));
    let many = hostile.repeat((LARGEST_FILE - first.len() - 1) / hostile.len());
    assert_nested_answered(&padded(first + &many), 7);
}
