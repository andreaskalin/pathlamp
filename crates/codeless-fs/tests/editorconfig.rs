//! `editorconfig` on fixture trees: `fixtures/editorconfig`, and
//! temporary ones for the files that are wrong. Every tree has
//! `root = true` at its top, so nothing above it is read.

use std::fs;
use std::path::{Path, PathBuf};

use codeless_fs::{EditorConfig, editorconfig};

fn fixture(relative: &str) -> PathBuf {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/editorconfig"
    ))
    .join(relative)
}

/// A temporary tree: each `(path, content)` written under a new
/// directory, removed when dropped.
struct Tree(PathBuf);

impl Tree {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!(
            "codeless-fs-editorconfig-{name}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&root);
        for (path, content) in files {
            let path = root.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        Tree(root)
    }

    fn tab_width(&self, file: &str) -> Option<u8> {
        editorconfig(&self.0.join(file)).tab_width
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_section_gives_its_files_a_tab_width_and_no_other_file() {
    assert_eq!(
        editorconfig(&fixture("project/tabs.py")),
        EditorConfig {
            tab_width: Some(2),
            latin1: false
        }
    );
    assert_eq!(
        editorconfig(&fixture("project/main.go")),
        EditorConfig::default()
    );
}

#[test]
fn charset_latin1_is_reported_for_the_files_of_its_section() {
    assert_eq!(
        editorconfig(&fixture("project/latin1.txt")),
        EditorConfig {
            tab_width: None,
            latin1: true
        }
    );
}

#[test]
fn a_later_section_wins_over_an_earlier_one_in_the_same_file() {
    assert_eq!(
        editorconfig(&fixture("precedence/Makefile")).tab_width,
        Some(3)
    );
    assert_eq!(
        editorconfig(&fixture("precedence/other.c")).tab_width,
        Some(8)
    );
}

#[test]
fn the_order_of_the_sections_decides_not_how_specific_they_are() {
    let tree = Tree::new(
        "order",
        &[
            (
                ".editorconfig",
                "root = true\n[Makefile]\ntab_width = 3\n[*]\ntab_width = 8\n",
            ),
            ("Makefile", "all:\n"),
        ],
    );
    assert_eq!(tree.tab_width("Makefile"), Some(8));
}

#[test]
fn the_files_above_apply_until_one_is_the_root() {
    assert_eq!(
        editorconfig(&fixture("precedence/nested/Makefile")).tab_width,
        Some(3)
    );
    let tree = Tree::new(
        "root",
        &[
            (".editorconfig", "[*]\ntab_width = 8\n"),
            (
                "project/.editorconfig",
                "root = true\n[*.py]\ntab_width = 2\n",
            ),
            ("project/src/a.py", "x\n"),
            ("project/src/a.go", "x\n"),
            ("beside/a.go", "x\n"),
        ],
    );
    assert_eq!(tree.tab_width("project/src/a.py"), Some(2));
    assert_eq!(tree.tab_width("project/src/a.go"), None);
    assert_eq!(tree.tab_width("beside/a.go"), Some(8));
}

#[test]
fn tab_width_wins_over_indent_size_which_counts_when_it_is_a_number() {
    assert_eq!(
        editorconfig(&fixture("precedence/nested/deep.c")).tab_width,
        Some(8)
    );
    let tree = Tree::new(
        "indent",
        &[
            (
                ".editorconfig",
                "root = true\n[*.rb]\nindent_size = 2\n[*.go]\nindent_size = tab\n\
                 [*.js]\nindent_size = 2\ntab_width = 6\n",
            ),
            ("a.rb", "x\n"),
            ("a.go", "x\n"),
            ("a.js", "x\n"),
        ],
    );
    assert_eq!(tree.tab_width("a.rb"), Some(2));
    assert_eq!(tree.tab_width("a.go"), None);
    assert_eq!(tree.tab_width("a.js"), Some(6));
}

#[test]
fn a_width_outside_1_to_16_is_no_width() {
    let tree = Tree::new(
        "range",
        &[
            (
                ".editorconfig",
                "root = true\n[*]\ntab_width = 16\n[zero]\ntab_width = 0\n\
                 [wide]\ntab_width = 17\n[huge]\ntab_width = 99999999999999999999\n\
                 [word]\ntab_width = wide\n[one]\ntab_width = 1\n\
                 [indent]\ntab_width = 0\nindent_size = 4\n",
            ),
            ("zero", ""),
            ("wide", ""),
            ("huge", ""),
            ("word", ""),
            ("one", ""),
            ("indent", ""),
            ("other", ""),
        ],
    );
    assert_eq!(tree.tab_width("other"), Some(16));
    assert_eq!(tree.tab_width("one"), Some(1));
    for file in ["zero", "wide", "huge", "word"] {
        assert_eq!(tree.tab_width(file), None, "{file}");
    }
    assert_eq!(tree.tab_width("indent"), Some(4));
}

#[test]
fn only_latin1_is_a_charset_that_changes_decoding() {
    let tree = Tree::new(
        "charset",
        &[
            (
                ".editorconfig",
                "root = true\n[*]\ncharset = Latin1\n[*.8]\ncharset = utf-8\n\
                 [*.bom]\ncharset = utf-8-bom\n[*.16]\ncharset = utf-16le\n",
            ),
            ("a.txt", ""),
            ("a.8", ""),
            ("a.bom", ""),
            ("a.16", ""),
        ],
    );
    let latin1 = |file: &str| editorconfig(&tree.0.join(file)).latin1;
    assert!(latin1("a.txt"));
    assert!(!latin1("a.8"));
    assert!(!latin1("a.bom"));
    assert!(!latin1("a.16"));
}

#[test]
fn a_file_that_cannot_be_parsed_or_read_is_as_if_absent() {
    let tree = Tree::new(
        "broken",
        &[
            (".editorconfig", "root = true\n[*]\ntab_width = 8\n"),
            (
                "broken/.editorconfig",
                "[*]\ntab_width = 2\n[\nthis is not a line\n",
            ),
            ("broken/a.go", "x\n"),
            ("directory/.editorconfig/placeholder", ""),
            ("directory/a.go", "x\n"),
        ],
    );
    assert_eq!(tree.tab_width("broken/a.go"), Some(8));
    assert_eq!(tree.tab_width("directory/a.go"), Some(8));
}

#[test]
fn a_file_that_does_not_exist_still_gets_what_its_name_matches() {
    let tree = Tree::new(
        "missing",
        &[(".editorconfig", "root = true\n[*.py]\ntab_width = 2\n")],
    );
    assert_eq!(tree.tab_width("not/there.py"), Some(2));
}
