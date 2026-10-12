//! `classify` on real files in a temporary directory.

use std::fs;
use std::path::PathBuf;

use codeless_fs::{Class, classify};

fn dir(name: &str) -> PathBuf {
    let base = std::env::temp_dir().join(format!(
        "codeless-fs-classify-{name}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

#[test]
fn extension_decides_before_content() {
    let d = dir("ext");
    fs::write(d.join("README.md"), "# x\n").unwrap();
    fs::write(d.join("main.rs"), "fn main() {}\n").unwrap();
    fs::write(d.join("notes.txt"), "hi\n").unwrap();
    // A source extension wins over content, binary or not.
    fs::write(d.join("odd.rs"), b"a\0b").unwrap();
    assert_eq!(classify(&d.join("README.md")).unwrap(), Class::Markdown);
    assert_eq!(classify(&d.join("main.rs")).unwrap(), Class::Source);
    assert_eq!(classify(&d.join("odd.rs")).unwrap(), Class::Source);
    assert_eq!(classify(&d.join("notes.txt")).unwrap(), Class::Text);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn csv_and_tsv_are_tables_without_the_file_being_read() {
    let d = dir("table");
    // The files do not exist: reading them would fail.
    for name in ["a.csv", "a.tsv", "A.CSV", "b.Tsv"] {
        assert_eq!(classify(&d.join(name)).unwrap(), Class::Table, "{name}");
    }
    assert!(Class::Table.is_text());
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn known_binary_extension_is_not_read() {
    let d = dir("png");
    // The file does not exist: reading it would fail.
    assert_eq!(classify(&d.join("icon.png")).unwrap(), Class::Binary);
    assert_eq!(classify(&d.join("ICON.PNG")).unwrap(), Class::Binary);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn unknown_extension_is_sniffed_for_a_nul_byte() {
    let d = dir("sniff");
    fs::write(d.join("blob.xyz"), b"ab\0cd").unwrap();
    fs::write(d.join("plain.xyz"), "just text\n").unwrap();
    fs::write(d.join("empty.xyz"), "").unwrap();
    fs::write(d.join("Makefile"), "all:\n").unwrap();
    assert_eq!(classify(&d.join("blob.xyz")).unwrap(), Class::Binary);
    assert_eq!(classify(&d.join("plain.xyz")).unwrap(), Class::Text);
    assert_eq!(classify(&d.join("empty.xyz")).unwrap(), Class::Text);
    assert_eq!(classify(&d.join("Makefile")).unwrap(), Class::Text);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn only_the_first_block_is_sniffed() {
    let d = dir("block");
    let mut data = vec![b'a'; 1 << 20];
    data.push(0);
    fs::write(d.join("late.xyz"), &data).unwrap();
    assert_eq!(classify(&d.join("late.xyz")).unwrap(), Class::Text);
    let mut early = vec![0u8];
    early.extend(vec![b'a'; 1 << 20]);
    fs::write(d.join("early.xyz"), &early).unwrap();
    assert_eq!(classify(&d.join("early.xyz")).unwrap(), Class::Binary);
    fs::remove_dir_all(d).unwrap();
}

#[test]
fn a_missing_file_with_an_unknown_extension_is_an_error() {
    let d = dir("missing");
    let err = classify(&d.join("nope.xyz")).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::NotFound);
    fs::remove_dir_all(d).unwrap();
}
