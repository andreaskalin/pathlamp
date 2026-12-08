//! A ctags `tags` file read as a symbol source: binary search of a
//! sorted file, one pass over an unsorted one, both addresses.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_index::{Hint, TagsFile};
use codeless_model::{SymbolKind, SymbolRole};
use proptest::prelude::*;

/// A fresh directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-index-tags-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn open(&self) -> TagsFile {
        TagsFile::open(&self.0.join("tags")).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const SORTED: &str = "!_TAG_FILE_FORMAT\t2\t/extended format/\n\
    !_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n\
    !_TAG_PROGRAM_NAME\tUniversal Ctags\t//\n";

const UNSORTED: &str = "!_TAG_FILE_SORTED\t0\t/0=unsorted, 1=sorted, 2=foldcase/\n";

const MAIN_RS: &str = "use std::fmt;\n\nfn dispatch(command: &str) {\n    display(command);\n}\n\n\
    struct Table {\n}\n\nfn display(text: &str) {\n}\n";

/// A project of one file, and the tags of its definitions.
fn project(header: &str, order: &[&str]) -> Scratch {
    let scratch = Scratch::new();
    scratch.write("src/main.rs", MAIN_RS);
    let entries = [
        ("Table", "src/main.rs\t/^struct Table {$/;\"\ts"),
        ("alpha", "src/main.rs\t2;\"\tf"),
        (
            "dispatch",
            "src/main.rs\t/^fn dispatch(command: &str) {$/;\"\tf\tline:3",
        ),
        (
            "display",
            "src/main.rs\t/^fn display(text: &str) {$/;\"\tkind:function",
        ),
        ("disk", "src/main.rs\t1;\"\tkind:variable\tf"),
        ("gone", "src/main.rs\t/^fn vanished() {$/;\"\tf"),
        ("zeta", "src/main.rs\t11;\"\tm"),
    ];
    let mut text = header.to_owned();
    for name in order {
        let (_, rest) = entries.iter().find(|(n, _)| n == name).unwrap();
        text.push_str(&format!("{name}\t{rest}\n"));
    }
    scratch.write("tags", text);
    scratch
}

const ALL: [&str; 7] = [
    "Table", "alpha", "dispatch", "display", "disk", "gone", "zeta",
];

fn sorted_all() -> [&'static str; 7] {
    let mut names = ALL;
    names.sort_unstable();
    names
}

fn at(hints: &[Hint]) -> Vec<(String, usize, SymbolKind)> {
    hints
        .iter()
        .map(|h| (h.path.clone(), h.line, h.kind))
        .collect()
}

#[test]
fn a_sorted_file_is_searched_for_a_name() {
    let scratch = project(SORTED, &sorted_all());
    let tags = scratch.open();
    assert!(tags.sorted());
    assert!(tags.searchable());
    assert_eq!(tags.program(), Some("Universal Ctags"));
    for name in ALL {
        assert_eq!(
            tags.lookup(name).len(),
            if name == "gone" { 0 } else { 1 },
            "{name}"
        );
    }
    assert!(tags.lookup("nothing").is_empty());
    assert!(tags.lookup("dis").is_empty());
    assert!(tags.lookup("").is_empty());
}

#[test]
fn a_number_a_pattern_and_a_line_field_all_give_the_line() {
    let scratch = project(SORTED, &sorted_all());
    let tags = scratch.open();
    let hint = &tags.lookup("alpha")[0];
    assert_eq!((hint.path.as_str(), hint.line), ("src/main.rs", 2));
    assert_eq!(hint.name, "alpha");
    assert_eq!(hint.role, SymbolRole::Definition);
    // A pattern is matched against the lines of its file.
    assert_eq!(
        at(&tags.lookup("dispatch")),
        [("src/main.rs".into(), 3, SymbolKind::Function)]
    );
    assert_eq!(at(&tags.lookup("Table"))[0].1, 7);
    assert_eq!(at(&tags.lookup("display"))[0].1, 10);
}

#[test]
fn a_pattern_that_matches_no_line_is_no_entry() {
    let scratch = project(SORTED, &sorted_all());
    assert!(scratch.open().lookup("gone").is_empty());
    scratch.write("src/main.rs", "nothing of it\n");
    assert!(scratch.open().lookup("display").is_empty());
}

#[test]
fn a_pattern_unescapes_a_slash_and_a_backslash() {
    let scratch = Scratch::new();
    scratch.write("a.c", "int x;\nchar *p = \"a/b\\\\c\";\n");
    scratch.write(
        "tags",
        format!("{SORTED}p\ta.c\t/^char *p = \"a\\/b\\\\\\\\c\";$/;\"\tv\n"),
    );
    assert_eq!(
        at(&scratch.open().lookup("p")),
        [("a.c".into(), 2, SymbolKind::Variable)]
    );
}

#[test]
fn the_kind_comes_from_the_long_field_or_the_letter() {
    let scratch = project(SORTED, &sorted_all());
    let tags = scratch.open();
    assert_eq!(tags.lookup("Table")[0].kind, SymbolKind::Class);
    assert_eq!(tags.lookup("alpha")[0].kind, SymbolKind::Function);
    assert_eq!(tags.lookup("display")[0].kind, SymbolKind::Function);
    // The long field wins when both are there.
    assert_eq!(tags.lookup("disk")[0].kind, SymbolKind::Variable);
    assert_eq!(tags.lookup("zeta")[0].kind, SymbolKind::Method);
    let letters = [
        ('f', SymbolKind::Function),
        ('m', SymbolKind::Method),
        ('c', SymbolKind::Class),
        ('s', SymbolKind::Class),
        ('g', SymbolKind::Class),
        ('u', SymbolKind::Class),
        ('i', SymbolKind::Interface),
        ('t', SymbolKind::Type),
        ('d', SymbolKind::Macro),
        ('v', SymbolKind::Variable),
        ('l', SymbolKind::Variable),
        ('e', SymbolKind::Constant),
        ('C', SymbolKind::Constant),
        ('n', SymbolKind::Module),
        ('p', SymbolKind::Module),
        ('M', SymbolKind::Module),
        ('x', SymbolKind::Variable),
    ];
    let mut text = SORTED.to_owned();
    for (i, (letter, _)) in letters.iter().enumerate() {
        text.push_str(&format!("k{i:02}\tsrc/main.rs\t1;\"\t{letter}\n"));
    }
    text.push_str("long\tsrc/main.rs\t1;\"\tkind:interface\n");
    text.push_str("none\tsrc/main.rs\t1\n");
    scratch.write("tags", text);
    let tags = scratch.open();
    for (i, (letter, kind)) in letters.iter().enumerate() {
        assert_eq!(tags.lookup(&format!("k{i:02}"))[0].kind, *kind, "{letter}");
    }
    assert_eq!(tags.lookup("long")[0].kind, SymbolKind::Interface);
    // An address with no fields is read too.
    assert_eq!(tags.lookup("none")[0].kind, SymbolKind::Variable);
}

#[test]
fn a_file_name_is_relative_to_the_tags_file_and_stays_inside_its_directory() {
    let scratch = Scratch::new();
    scratch.write("outside.rs", "fn secret() {}\n");
    scratch.write("p/in.rs", "fn inside() {}\n");
    scratch.write(
        "p/tags",
        format!(
            "{SORTED}inside\tin.rs\t/^fn inside() {{}}$/;\"\tf\n\
             secret\t../outside.rs\t/^fn secret() {{}}$/;\"\tf\n"
        ),
    );
    let tags = TagsFile::open(&scratch.0.join("p/tags")).unwrap();
    assert_eq!(tags.lookup("inside")[0].line, 1);
    assert!(tags.lookup("secret").is_empty());
}

#[test]
fn a_prefix_lists_the_names_that_start_with_it_up_to_the_limit() {
    let scratch = project(SORTED, &sorted_all());
    let tags = scratch.open();
    let names = |hints: Vec<Hint>| -> Vec<String> { hints.into_iter().map(|h| h.name).collect() };
    assert_eq!(
        names(tags.prefix("dis", 10)),
        ["disk", "dispatch", "display"]
    );
    assert_eq!(names(tags.prefix("dis", 2)), ["disk", "dispatch"]);
    assert_eq!(names(tags.prefix("di", 10)).len(), 3);
    assert!(tags.prefix("x", 10).is_empty());
    assert!(tags.prefix("dis", 0).is_empty());
}

#[test]
fn an_unsorted_file_gives_the_same_answers_by_one_pass() {
    let scratch = project(UNSORTED, &ALL);
    let tags = scratch.open();
    assert!(!tags.sorted());
    assert!(tags.searchable());
    assert_eq!(
        at(&tags.lookup("dispatch")),
        [("src/main.rs".into(), 3, SymbolKind::Function)]
    );
    assert_eq!(tags.lookup("zeta").len(), 1);
    assert!(tags.lookup("gone").is_empty());
    assert!(tags.lookup("nothing").is_empty());
    let mut names: Vec<String> = tags.prefix("dis", 10).into_iter().map(|h| h.name).collect();
    names.sort();
    assert_eq!(names, ["disk", "dispatch", "display"]);
    assert_eq!(tags.prefix("dis", 1).len(), 1);
}

#[test]
fn a_file_with_no_header_and_a_folded_one_are_read_unsorted() {
    // Not sorted at all, and no header to say so.
    let scratch = project("", &ALL);
    let tags = scratch.open();
    assert!(!tags.sorted());
    assert_eq!(tags.lookup("zeta").len(), 1);
    assert_eq!(tags.lookup("Table").len(), 1);
    // A case-folded sort is not a byte order.
    let folded = "!_TAG_FILE_SORTED\t2\t/0=unsorted, 1=sorted, 2=foldcase/\n";
    let scratch = project(folded, &["alpha", "Table", "zeta"]);
    let tags = scratch.open();
    assert!(!tags.sorted());
    assert_eq!(tags.lookup("zeta").len(), 1);
    assert_eq!(tags.lookup("Table").len(), 1);
}

#[test]
fn an_unsorted_file_over_the_limit_gives_no_answer() {
    let scratch = project(UNSORTED, &ALL);
    let filler = "x".repeat(1000);
    let mut text = fs::read_to_string(scratch.0.join("tags")).unwrap();
    while (text.len() as u64) <= TagsFile::UNSORTED_LIMIT {
        text.push_str(&format!("filler\tsrc/main.rs\t1;\"\tf\t{filler}\n"));
    }
    scratch.write("tags", text);
    let tags = scratch.open();
    assert!(!tags.searchable());
    assert!(tags.lookup("dispatch").is_empty());
    assert!(tags.prefix("dis", 10).is_empty());
}

#[test]
fn a_sorted_file_of_any_size_is_searched_not_read() {
    let scratch = project(SORTED, &sorted_all());
    let filler = "x".repeat(1000);
    let mut lines: Vec<String> = fs::read_to_string(scratch.0.join("tags"))
        .unwrap()
        .lines()
        .filter(|line| !line.starts_with('!'))
        .map(String::from)
        .collect();
    let mut size = 0_u64;
    while size <= TagsFile::UNSORTED_LIMIT * 2 {
        let line = format!("m{:08}\tsrc/main.rs\t1;\"\tf\t{filler}", lines.len());
        size += line.len() as u64 + 1;
        lines.push(line);
    }
    lines.sort();
    let mut body = SORTED.to_owned();
    for line in &lines {
        body.push_str(line);
        body.push('\n');
    }
    scratch.write("tags", body);
    let tags = scratch.open();
    assert!(tags.searchable());
    assert_eq!(tags.lookup("dispatch").len(), 1);
    assert_eq!(tags.lookup("m00000500").len(), 1);
    assert!(tags.lookup("m99999999").is_empty());
}

#[test]
fn a_line_longer_than_a_block_is_skipped() {
    let scratch = project(SORTED, &["Table", "alpha"]);
    let mut text = fs::read_to_string(scratch.0.join("tags")).unwrap();
    text.push_str(&format!(
        "big\tsrc/main.rs\t1;\"\tf\t{}\n",
        "y".repeat(200_000)
    ));
    text.push_str("zeta\tsrc/main.rs\t11;\"\tm\n");
    scratch.write("tags", text);
    let tags = scratch.open();
    assert!(tags.lookup("big").is_empty());
    assert_eq!(tags.lookup("zeta").len(), 1);
    assert_eq!(tags.lookup("alpha").len(), 1);
}

#[test]
fn the_stamp_changes_when_the_file_does() {
    let scratch = project(SORTED, &sorted_all());
    let before = scratch.open().stamp();
    let mut text = fs::read_to_string(scratch.0.join("tags")).unwrap();
    text.push_str("zz\tsrc/main.rs\t1;\"\tf\n");
    scratch.write("tags", text);
    assert_ne!(scratch.open().stamp(), before);
}

#[test]
fn a_missing_file_does_not_open() {
    let scratch = Scratch::new();
    assert!(TagsFile::open(&scratch.0.join("tags")).is_err());
}

/// A source file of `lines` lines and a tags file with `names`
/// (sorted by bytes, repeats allowed), each name defined at the
/// line its index gives, by number.
fn generated(names: &[String], header: bool) -> Scratch {
    let scratch = Scratch::new();
    let source: String = (1..=names.len().max(1))
        .map(|n| format!("line {n}\n"))
        .collect();
    scratch.write("s.txt", source);
    let mut sorted: Vec<(&String, usize)> = names.iter().zip(1..).collect();
    sorted.sort();
    let mut text = if header {
        SORTED.to_owned()
    } else {
        UNSORTED.to_owned()
    };
    for (name, line) in sorted {
        text.push_str(&format!("{name}\ts.txt\t{line};\"\tf\n"));
    }
    scratch.write("tags", text);
    scratch
}

proptest! {
    #[test]
    fn a_search_finds_every_entry_of_a_name_and_no_other(
        names in prop::collection::vec("[a-d_]{1,4}", 0..300),
        probe in "[a-e_]{1,4}",
    ) {
        for header in [true, false] {
            let scratch = generated(&names, header);
            let tags = scratch.open();
            for name in names.iter().chain([&probe]) {
                let found = tags.lookup(name);
                let wanted = names.iter().filter(|n| *n == name).count();
                prop_assert_eq!(found.len(), wanted);
                prop_assert!(found.iter().all(|h| &h.name == name));
                let mut lines: Vec<usize> = found.iter().map(|h| h.line).collect();
                lines.sort_unstable();
                let mut expected: Vec<usize> = names
                    .iter()
                    .zip(1..)
                    .filter(|(n, _)| *n == name)
                    .map(|(_, line)| line)
                    .collect();
                expected.sort_unstable();
                prop_assert_eq!(lines, expected);
            }
        }
    }

    #[test]
    fn a_prefix_search_finds_exactly_the_names_that_start_with_it(
        names in prop::collection::vec("[a-c]{1,4}", 0..200),
        prefix in "[a-c]{1,2}",
        limit in 0..20_usize,
    ) {
        let scratch = generated(&names, true);
        let found = scratch.open().prefix(&prefix, limit);
        let all = names.iter().filter(|n| n.starts_with(&prefix)).count();
        prop_assert_eq!(found.len(), all.min(limit));
        prop_assert!(found.iter().all(|h| h.name.starts_with(&prefix)));
    }

    #[test]
    fn arbitrary_bytes_never_panic_the_reader(
        lines in prop::collection::vec(prop::collection::vec(any::<u8>(), 0..80), 0..40),
        long in any::<bool>(),
        header in any::<bool>(),
        name in "[a-z]{0,3}",
    ) {
        let scratch = Scratch::new();
        scratch.write("a", "fn a() {}\n");
        let mut bytes = if header { SORTED.as_bytes().to_vec() } else { Vec::new() };
        for (i, line) in lines.iter().enumerate() {
            bytes.extend(line);
            bytes.push(if i % 3 == 0 { b'\t' } else { b'\n' });
            if long && i == 1 {
                bytes.extend(std::iter::repeat_n(b'q', 70_000));
                bytes.push(b'\n');
            }
        }
        scratch.write("tags", bytes);
        if let Ok(tags) = TagsFile::open(&scratch.0.join("tags")) {
            let _ = tags.lookup(&name);
            let _ = tags.prefix(&name, 5);
        }
    }
}

#[test]
fn every_hint_carries_the_tags_files_modification_time() {
    let scratch = project(SORTED, &sorted_all());
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_600_000_000);
    fs::File::options()
        .write(true)
        .open(scratch.0.join("tags"))
        .unwrap()
        .set_modified(when)
        .unwrap();
    let tags = scratch.open();
    let hints = [tags.lookup("dispatch"), tags.prefix("d", 10)].concat();
    assert!(!hints.is_empty());
    for hint in hints {
        assert_eq!(hint.indexed_at, Some(when), "{}", hint.name);
    }
}
