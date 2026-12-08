//! The reading of a `tags` file at its edges: each kind word and
//! letter, the fields of an entry, the two address delimiters, a line
//! of exactly one block, the header, the limits and the size at which
//! an unsorted file stops being searched.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_index::{Hint, TagsFile};
use codeless_model::SymbolKind;

/// A fresh directory, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "codeless-index-tags-reading-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn write(&self, file: &str, content: impl AsRef<[u8]>) {
        fs::write(self.0.join(file), content).unwrap();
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

const SORTED_HEADER: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n";
const UNSORTED_HEADER: &str = "!_TAG_FILE_SORTED\t0\t/0=unsorted, 1=sorted, 2=foldcase/\n";

/// A project with `main.rs` of ten lines (`line 1` .. `line 10`) and
/// the given `tags` text.
fn project(tags: &str) -> Scratch {
    let scratch = Scratch::new();
    let mut source = String::new();
    for n in 1..=10 {
        source.push_str(&format!("line {n}\n"));
    }
    scratch.write("main.rs", source);
    scratch.write("tags", tags);
    scratch
}

fn kinds_of(tags: &TagsFile, name: &str) -> Vec<SymbolKind> {
    tags.lookup(name).iter().map(|hint| hint.kind).collect()
}

fn lines_of(hints: &[Hint]) -> Vec<usize> {
    hints.iter().map(|hint| hint.line).collect()
}

#[test]
fn every_long_kind_word_has_its_kind() {
    use SymbolKind::*;
    let table: [(&[&str], SymbolKind); 9] = [
        (&["function", "func", "procedure", "subroutine"], Function),
        (&["method"], Method),
        (&["class", "struct", "union", "enum", "object"], Class),
        (&["interface", "trait", "protocol"], Interface),
        (&["type", "typedef", "alias"], Type),
        (&["macro", "define"], Macro),
        (&["constant", "const", "enumerator"], Constant),
        (&["module", "namespace", "package"], Module),
        (
            &["variable", "field", "member", "nonsense", "Function"],
            Variable,
        ),
    ];
    let mut text = UNSORTED_HEADER.to_owned();
    for (words, _) in table {
        for word in words {
            text.push_str(&format!("w_{word}\tmain.rs\t1;\"\tkind:{word}\n"));
        }
    }
    let scratch = project(&text);
    let tags = scratch.open();
    for (words, kind) in table {
        for word in words {
            assert_eq!(kinds_of(&tags, &format!("w_{word}")), [kind], "{word}");
        }
    }
}

#[test]
fn every_kind_letter_has_its_kind() {
    use SymbolKind::*;
    let table: [(&[&str], SymbolKind); 9] = [
        (&["f"], Function),
        (&["m"], Method),
        (&["c", "s", "g", "u"], Class),
        (&["i"], Interface),
        (&["t"], Type),
        (&["d"], Macro),
        (&["e", "C"], Constant),
        (&["n", "p", "M"], Module),
        (&["v", "x", "F", "z", "é"], Variable),
    ];
    let mut text = UNSORTED_HEADER.to_owned();
    for (letters, _) in table {
        for letter in letters {
            text.push_str(&format!("l_{letter}\tmain.rs\t1;\"\t{letter}\n"));
        }
    }
    let scratch = project(&text);
    let tags = scratch.open();
    for (letters, kind) in table {
        for letter in letters {
            assert_eq!(kinds_of(&tags, &format!("l_{letter}")), [kind], "{letter}");
        }
    }
}

#[test]
fn a_long_kind_beats_a_letter_and_a_longer_word_is_no_letter() {
    let scratch = project(&format!(
        "{UNSORTED_HEADER}\
         both\tmain.rs\t1;\"\tf\tkind:class\n\
         both2\tmain.rs\t1;\"\tkind:class\tf\n\
         word\tmain.rs\t1;\"\tstatic\n\
         wordf\tmain.rs\t1;\"\tf\tstatic\n\
         wordf2\tmain.rs\t1;\"\tstatic\tf\n\
         extra\tmain.rs\t1;\"\tf\tfile:\tscope:x\n\
         none\tmain.rs\t1;\"\n\
         empties\tmain.rs\t1;\"\t\t\tf\t\n"
    ));
    let tags = scratch.open();
    assert_eq!(kinds_of(&tags, "both"), [SymbolKind::Class]);
    assert_eq!(kinds_of(&tags, "both2"), [SymbolKind::Class]);
    assert_eq!(kinds_of(&tags, "word"), [SymbolKind::Variable]);
    assert_eq!(kinds_of(&tags, "wordf"), [SymbolKind::Function]);
    assert_eq!(kinds_of(&tags, "wordf2"), [SymbolKind::Function]);
    assert_eq!(kinds_of(&tags, "extra"), [SymbolKind::Function]);
    assert_eq!(kinds_of(&tags, "none"), [SymbolKind::Variable]);
    assert_eq!(kinds_of(&tags, "empties"), [SymbolKind::Function]);
}

#[test]
fn a_line_field_wins_over_the_address_unless_it_is_zero_or_no_number() {
    let scratch = project(&format!(
        "{UNSORTED_HEADER}\
         zero\tmain.rs\t5;\"\tf\tline:0\n\
         seven\tmain.rs\t5;\"\tf\tline:7\n\
         junk\tmain.rs\t5;\"\tf\tline:x\n\
         neg\tmain.rs\t5;\"\tf\tline:-3\n\
         first\tmain.rs\t/^line 4$/;\"\tf\tline:1\n"
    ));
    let tags = scratch.open();
    assert_eq!(lines_of(&tags.lookup("zero")), [5]);
    assert_eq!(lines_of(&tags.lookup("seven")), [7]);
    assert_eq!(lines_of(&tags.lookup("junk")), [5]);
    assert_eq!(lines_of(&tags.lookup("neg")), [5]);
    assert_eq!(lines_of(&tags.lookup("first")), [1]);
}

#[test]
fn a_number_address_is_read_to_its_end_and_zero_is_no_address() {
    let scratch = project(&format!(
        "{UNSORTED_HEADER}\
         ten\tmain.rs\t10;\"\tf\n\
         nine\tmain.rs\t9\tf\n\
         zero\tmain.rs\t0;\"\tf\n\
         huge\tmain.rs\t99999999999999999999999;\"\tf\n\
         word\tmain.rs\tx;\"\tf\n\
         empty\tmain.rs\t\n"
    ));
    let tags = scratch.open();
    assert_eq!(lines_of(&tags.lookup("ten")), [10]);
    assert_eq!(lines_of(&tags.lookup("nine")), [9]);
    assert!(tags.lookup("zero").is_empty());
    assert!(tags.lookup("huge").is_empty());
    assert!(tags.lookup("word").is_empty());
    assert!(tags.lookup("empty").is_empty());
}

#[test]
fn a_pattern_with_either_delimiter_is_read_and_what_follows_it_is_the_fields() {
    let scratch = project(&format!(
        "{UNSORTED_HEADER}\
         slash\tmain.rs\t/^line 3$/;\"\tf\n\
         query\tmain.rs\t?^line 4$?;\"\tm\n\
         glued\tmain.rs\t/^line 6$/;\"f\n\
         bare\tmain.rs\t/^line 7$/\tt\n\
         other\tmain.rs\t^line 8$;\"\tf\n\
         open\tmain.rs\t/^line 8$;\"\tf\n\
         mixed\tmain.rs\t/^line 8$?;\"\tf\n"
    ));
    let tags = scratch.open();
    assert_eq!(lines_of(&tags.lookup("slash")), [3]);
    assert_eq!(kinds_of(&tags, "slash"), [SymbolKind::Function]);
    assert_eq!(lines_of(&tags.lookup("query")), [4]);
    assert_eq!(kinds_of(&tags, "query"), [SymbolKind::Method]);
    assert_eq!(lines_of(&tags.lookup("glued")), [6]);
    assert_eq!(kinds_of(&tags, "glued"), [SymbolKind::Function]);
    assert_eq!(lines_of(&tags.lookup("bare")), [7]);
    assert_eq!(kinds_of(&tags, "bare"), [SymbolKind::Type]);
    assert!(tags.lookup("other").is_empty());
    assert!(tags.lookup("open").is_empty());
    assert!(tags.lookup("mixed").is_empty());
}

#[test]
fn a_pattern_without_anchors_matches_anywhere_in_a_line() {
    let mut source = String::from("let alpha = 1;\n");
    source.push_str("    aab_aaab(x);\n");
    source.push_str("tail end\n");
    let scratch = Scratch::new();
    scratch.write("main.rs", source);
    scratch.write(
        "tags",
        format!(
            "{UNSORTED_HEADER}\
             inner\tmain.rs\t/alpha/;\"\tf\n\
             kmp\tmain.rs\t/aaab/;\"\tf\n\
             kmp2\tmain.rs\t/aab(/;\"\tf\n\
             tail\tmain.rs\t/end$/;\"\tf\n\
             head\tmain.rs\t/^tail/;\"\tf\n\
             absent\tmain.rs\t/aaaab/;\"\tf\n\
             exact\tmain.rs\t/^tail end$/;\"\tf\n"
        ),
    );
    let tags = scratch.open();
    assert_eq!(lines_of(&tags.lookup("inner")), [1]);
    assert_eq!(lines_of(&tags.lookup("kmp")), [2]);
    assert_eq!(lines_of(&tags.lookup("kmp2")), [2]);
    assert_eq!(lines_of(&tags.lookup("tail")), [3]);
    assert_eq!(lines_of(&tags.lookup("head")), [3]);
    assert!(tags.lookup("absent").is_empty());
    assert_eq!(lines_of(&tags.lookup("exact")), [3]);
}

#[test]
fn a_line_of_exactly_one_block_is_read_and_one_byte_more_is_skipped() {
    const BLOCK: usize = 64 << 10;
    // `big\t<file>\t1;"\tf` is the line; the file name pads it.
    let entry = |name: &str, length: usize| {
        let fixed = name.len() + 1 + 1 + "1;\"\tf".len();
        format!("{name}\t{}\t1;\"\tf", "x".repeat(length - fixed))
    };
    for header in [SORTED_HEADER, UNSORTED_HEADER] {
        let text = format!(
            "{header}{}\n{}\n{}\n{}\n{}\n",
            entry("aaa", 100),
            entry("bbb", BLOCK - 1),
            entry("ccc", BLOCK),
            entry("ddd", BLOCK + 1),
            entry("eee", 3 * BLOCK + 7),
        );
        let mut text = text;
        text.push_str("fff\tmain.rs\t2;\"\tf\n");
        let scratch = project(&text);
        let tags = scratch.open();
        assert_eq!(tags.lookup("aaa").len(), 1, "{header}");
        assert_eq!(tags.lookup("bbb").len(), 1, "{header}");
        assert_eq!(tags.lookup("ccc").len(), 1, "{header}");
        assert!(tags.lookup("ddd").is_empty(), "{header}");
        assert!(tags.lookup("eee").is_empty(), "{header}");
        assert_eq!(lines_of(&tags.lookup("fff")), [2], "{header}");
    }
}

#[test]
fn the_header_says_whether_the_file_is_sorted_and_what_wrote_it() {
    for (header, sorted, program) in [
        (SORTED_HEADER.to_owned(), true, None),
        (UNSORTED_HEADER.to_owned(), false, None),
        ("!_TAG_FILE_SORTED\t2\t/foldcase/\n".to_owned(), false, None),
        ("!_TAG_FILE_SORTED\t11\t//\n".to_owned(), false, None),
        (String::new(), false, None),
        (
            "!_TAG_PROGRAM_NAME\tmy ctags\t//\n!_TAG_FILE_SORTED\t1\t//\n".to_owned(),
            true,
            Some("my ctags"),
        ),
        (
            "!_TAG_FILE_SORTED\t1\t//\n!_TAG_PROGRAM_NAME\tx\t//\n".to_owned(),
            true,
            Some("x"),
        ),
        (
            "!_TAG_FILE_FORMAT\t2\t//\n!_TAG_OTHER\tsorted\t//\n".to_owned(),
            false,
            None,
        ),
    ] {
        let scratch = project(&format!("{header}alpha\tmain.rs\t2;\"\tf\n"));
        let tags = scratch.open();
        assert_eq!(tags.sorted(), sorted, "{header:?}");
        assert_eq!(tags.program(), program, "{header:?}");
        assert!(tags.searchable());
        assert_eq!(lines_of(&tags.lookup("alpha")), [2], "{header:?}");
    }
}

#[test]
fn a_header_line_after_the_data_is_no_entry() {
    let scratch = project(&format!(
        "{UNSORTED_HEADER}\
         alpha\tmain.rs\t2;\"\tf\n\
         !_TAG_LATE\tmain.rs\t3;\"\tf\n"
    ));
    let tags = scratch.open();
    assert_eq!(lines_of(&tags.lookup("alpha")), [2]);
    assert!(tags.lookup("!_TAG_LATE").is_empty());
    assert!(tags.prefix("!_TAG", 10).is_empty());
}

#[test]
fn the_data_of_a_sorted_file_starts_after_its_last_header_line() {
    // The first entry follows the header at once; a wrong start would
    // skip it or read a header as an entry.
    let scratch = project(&format!(
        "{SORTED_HEADER}!_TAG_PROGRAM_NAME\tx\t//\n\
         a1\tmain.rs\t1;\"\tf\n\
         a2\tmain.rs\t2;\"\tf\n\
         a3\tmain.rs\t3;\"\tf\n"
    ));
    let tags = scratch.open();
    for (name, line) in [("a1", 1), ("a2", 2), ("a3", 3)] {
        assert_eq!(lines_of(&tags.lookup(name)), [line], "{name}");
    }
    assert_eq!(tags.prefix("a", 10).len(), 3);
}

#[test]
fn an_unsorted_file_is_searched_up_to_the_limit_and_not_beyond() {
    assert_eq!(TagsFile::UNSORTED_LIMIT, 8 << 20);
    let limit = TagsFile::UNSORTED_LIMIT as usize;
    let build = |header: &str, size: usize| {
        let mut text = format!("{header}alpha\tmain.rs\t2;\"\tf\n");
        // Lines of no entry fill the rest, to the byte.
        while text.len() + 1001 <= size {
            text.push_str(&format!("{}\n", "z".repeat(1000)));
        }
        let rest = size - text.len();
        if rest > 0 {
            text.push_str(&"z".repeat(rest - 1));
            text.push('\n');
        }
        assert_eq!(text.len(), size);
        text
    };
    for (size, header, searchable) in [
        (limit - 1, UNSORTED_HEADER, true),
        (limit, UNSORTED_HEADER, true),
        (limit + 1, UNSORTED_HEADER, false),
        (limit + 1, SORTED_HEADER, true),
        (limit * 2, SORTED_HEADER, true),
    ] {
        let scratch = project(&build(header, size));
        let tags = scratch.open();
        assert_eq!(tags.searchable(), searchable, "{size} {header}");
        assert_eq!(
            lines_of(&tags.lookup("alpha")),
            if searchable { vec![2] } else { vec![] },
            "{size} {header}"
        );
    }
}

#[test]
fn a_lookup_cuts_at_200_and_a_query_looks_at_1000_entries() {
    // 1500 entries named a0000.. and 300 of one name.
    let mut names: Vec<String> = (0..1500).map(|n| format!("a{n:04}")).collect();
    names.extend((0..300).map(|_| "same".to_owned()));
    names.sort();
    for header in [SORTED_HEADER, UNSORTED_HEADER] {
        let mut text = header.to_owned();
        for name in &names {
            text.push_str(&format!("{name}\tmain.rs\t1;\"\tf\n"));
        }
        let scratch = project(&text);
        let tags = scratch.open();
        assert_eq!(tags.lookup("same").len(), 200, "{header}");
        assert_eq!(tags.prefix("a", 5000).len(), 1000, "{header}");
        assert_eq!(tags.prefix("a", 7).len(), 7, "{header}");
        assert_eq!(tags.prefix("a14", 5000).len(), 100, "{header}");
        assert_eq!(tags.prefix("sam", 5000).len(), 300, "{header}");
        assert!(tags.prefix("a", 0).is_empty(), "{header}");
    }
}

#[test]
fn a_pattern_file_that_is_a_directory_or_larger_than_two_mebibytes_gives_no_line() {
    let scratch = Scratch::new();
    fs::create_dir(scratch.0.join("dir")).unwrap();
    let mut big = "needle\n".to_owned();
    while big.len() <= (2 << 20) {
        big.push_str(&"pad ".repeat(250));
        big.push('\n');
    }
    scratch.write("big.rs", &big);
    // Exactly 2 MiB, the largest that is read, and one byte more.
    let mut limit = "needle\n".to_owned();
    while limit.len() < (2 << 20) - 1 {
        limit.push_str("p\n");
    }
    limit.truncate((2 << 20) - 1);
    limit.push('\n');
    assert_eq!(limit.len(), 2 << 20);
    scratch.write("limit.rs", &limit);
    scratch.write("over.rs", format!("{limit}\n"));
    scratch.write(
        "tags",
        format!(
            "{UNSORTED_HEADER}\
             indir\tdir\t/^needle$/;\"\tf\n\
             inbig\tbig.rs\t/^needle$/;\"\tf\n\
             inlimit\tlimit.rs\t/^needle$/;\"\tf\n\
             inover\tover.rs\t/^needle$/;\"\tf\n\
             missing\tnone.rs\t/^needle$/;\"\tf\n"
        ),
    );
    let tags = scratch.open();
    assert!(tags.lookup("indir").is_empty());
    assert!(tags.lookup("inbig").is_empty());
    assert_eq!(lines_of(&tags.lookup("inlimit")), [1]);
    assert!(tags.lookup("inover").is_empty());
    assert!(tags.lookup("missing").is_empty());
}

#[test]
fn an_unanchored_pattern_matches_a_line_exactly_when_it_contains_it_for_every_small_case() {
    // Every string over {a, b} of length 1 to 7 is the only line of a
    // file, and every string of length 1 to 5 is a pattern against it.
    fn strings(length: usize) -> Vec<String> {
        (0..1_u32 << length)
            .map(|bits| {
                (0..length)
                    .map(|i| if bits >> i & 1 == 0 { 'a' } else { 'b' })
                    .collect()
            })
            .collect()
    }
    let lines: Vec<String> = (1..=7).flat_map(strings).collect();
    let patterns: Vec<String> = (1..=5).flat_map(strings).collect();
    let scratch = Scratch::new();
    for (l, line) in lines.iter().enumerate() {
        scratch.write(&format!("src{l}.rs"), line);
    }
    let mut names = Vec::new();
    for p in 0..patterns.len() {
        for l in 0..lines.len() {
            names.push((format!("p{p:03}l{l:03}"), p, l));
        }
    }
    names.sort();
    let mut tags = SORTED_HEADER.to_owned();
    for (name, p, l) in &names {
        tags.push_str(&format!("{name}\tsrc{l}.rs\t/{}/;\"\tf\n", patterns[*p]));
    }
    scratch.write("tags", tags);
    let tags = scratch.open();
    for (name, p, l) in &names {
        assert_eq!(
            !tags.lookup(name).is_empty(),
            lines[*l].contains(patterns[*p].as_str()),
            "{} in {}",
            patterns[*p],
            lines[*l]
        );
    }
}
