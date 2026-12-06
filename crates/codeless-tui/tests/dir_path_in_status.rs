//! The status line while the directory pane has focus (tui 12,
//! dir-path-in-status): the file part shows the path of the entry under
//! the pane's cursor, relative to the project root, sanitised as a file
//! name is anywhere in the status line. Leaving the pane shows the
//! current file again.
//!
//! The project is a fresh directory with a `.git` directory (what marks
//! its root) and `src/` holding `a.rs`, an entry whose name has an
//! escape character, and the parser/printer pair, whose names the pane
//! cuts in the middle. The viewer is 100 columns by 15 rows.

mod mouse_common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use codeless_tui::{EventLoop, Size};
use mouse_common::*;
use serde_json::json;

const SIZE: Size = Size {
    width: 100,
    height: 15,
};

const PARSER: &str = "src/very-long-module-name-for-parser.rs";
const PRINTER: &str = "src/very-long-module-name-for-printer.rs";

/// A fresh project; its root, canonical.
fn project() -> PathBuf {
    static TREES: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "codeless-tui-dir-path-in-status-{}-{}",
        std::process::id(),
        TREES.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".git")).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    for name in ["a.rs", "e\u{1b}[31mvil.rs", PARSER, PRINTER] {
        let name = name.trim_start_matches("src/");
        std::fs::write(root.join("src").join(name), "fn main() {}\n").unwrap();
    }
    std::fs::canonicalize(root).unwrap()
}

/// The viewer on `src/a.rs` with the directory pane open and focused:
/// the cursor on `a.rs`.
fn pane(root: &Path) -> EventLoop {
    let mut view = viewing_path(&root.join("src").join("a.rs"), SIZE, true);
    ok(&mut view, "pane.toggle", json!({"name": "dir"}));
    assert_eq!(focus(&mut view), "dir");
    view
}

fn shown(view: &mut EventLoop) -> String {
    status(view)
}

#[test]
fn the_status_line_shows_the_full_relative_path_of_the_entry_under_the_cursor() {
    let mut view = pane(&project());
    assert!(
        shown(&mut view).contains(" src/a.rs "),
        "{}",
        shown(&mut view)
    );
    key(&mut view, "j");
    key(&mut view, "j");
    assert!(shown(&mut view).contains(PARSER), "{}", shown(&mut view));
    key(&mut view, "j");
    assert!(shown(&mut view).contains(PRINTER), "{}", shown(&mut view));
    key(&mut view, "k");
    assert!(shown(&mut view).contains(PARSER), "{}", shown(&mut view));
}

#[test]
fn the_path_is_relative_to_the_project_root() {
    let root = project();
    let mut view = pane(&root);
    let line = shown(&mut view);
    assert!(!line.contains(root.to_str().unwrap()), "{line}");
}

#[test]
fn leaving_the_pane_shows_the_file_again() {
    let mut view = pane(&project());
    key(&mut view, "j");
    key(&mut view, "j");
    assert!(shown(&mut view).contains(PARSER));
    ok(&mut view, "pane.focus", json!({"name": "document"}));
    assert_eq!(focus(&mut view), "document");
    let line = shown(&mut view);
    assert!(line.contains("a.rs"), "{line}");
    assert!(!line.contains("parser"), "{line}");
}

#[test]
fn a_name_with_an_escape_character_is_sanitised_in_the_status_line() {
    let mut view = pane(&project());
    key(&mut view, "j");
    let line = shown(&mut view);
    assert!(line.contains("src/e\u{fffd}[31mvil.rs"), "{line}");
    assert!(!line.contains('\u{1b}'), "{line:?}");
}
