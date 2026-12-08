//! A line longer than a block is skipped, and the entries around it
//! are still found: in a sorted file the bisection must not take a
//! long line for one that sorts before everything.

use std::fs;
use std::path::PathBuf;

use codeless_index::TagsFile;

const SORTED: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n";

/// A tag line of `name` with a file name of `pad` bytes.
fn line(name: &str, pad: usize) -> String {
    format!("{name}\t{}\t1;\"\tf\n", "x".repeat(pad.max(1)))
}

fn open(tag: &str, text: &str) -> (PathBuf, TagsFile) {
    let dir = std::env::temp_dir().join(format!(
        "codeless-index-long-lines-{}-{tag}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("tags"), text).unwrap();
    let tags = TagsFile::open(&dir.join("tags")).unwrap();
    (dir, tags)
}

#[test]
fn a_long_line_after_the_probed_line_hides_no_entry_before_it() {
    // The probe at the middle of the file falls in `b1`, and the line
    // after it is the long one.
    let text = format!(
        "{SORTED}{}{}{}{}{}",
        line("a1", 0),
        line("b0", 60_000),
        line("b1", 60_000),
        line("z1", 66_000),
        line("zz", 0),
    );
    let (dir, tags) = open("after", &text);
    for name in ["a1", "b0", "b1", "zz"] {
        assert_eq!(tags.lookup(name).len(), 1, "{name}");
    }
    assert!(tags.lookup("z1").is_empty(), "the long line is skipped");
    assert_eq!(tags.prefix("b", 10).len(), 2);
    let _ = fs::remove_dir_all(dir);
}

#[test]
fn long_lines_first_in_the_middle_and_last_hide_no_other_entry() {
    let text = format!(
        "{SORTED}{}{}{}{}{}{}{}",
        line("a0", 70_000),
        line("a1", 0),
        line("b0", 60_000),
        line("c0", 70_000),
        line("c1", 0),
        line("d0", 70_000),
        line("d1", 0),
    );
    let (dir, tags) = open("around", &text);
    for name in ["a1", "b0", "c1", "d1"] {
        assert_eq!(tags.lookup(name).len(), 1, "{name}");
    }
    for name in ["a0", "c0", "d0"] {
        assert!(tags.lookup(name).is_empty(), "{name}");
    }
    let _ = fs::remove_dir_all(dir);
}
