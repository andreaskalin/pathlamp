//! `doc.reload` says where the text changed: its result and
//! `doc.reloaded` carry `line`, the first line of the new text that
//! differs from the revision before, and no `line` when none does.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_core::Session;
use serde_json::{Value, json};

/// A file in a directory of its own, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(text: &str) -> Scratch {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "cl-reload-line-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let scratch = Scratch(fs::canonicalize(dir).unwrap());
        scratch.write(text);
        scratch
    }

    fn path(&self) -> String {
        self.0.join("a.md").to_string_lossy().into_owned()
    }

    fn write(&self, text: &str) {
        fs::write(self.path(), text).unwrap();
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn call(session: &mut Session, method: &str, params: Value) -> Value {
    session
        .dispatch(method, params)
        .unwrap_or_else(|e| panic!("{method}: {e:?}"))
}

/// Opens the file, rewrites it as `after`, reloads it; the result and
/// the `doc.reloaded` event.
fn reload(before: &str, after: &str) -> (Value, Value) {
    let scratch = Scratch::new(before);
    let path = scratch.path();
    let mut session = Session::new();
    call(&mut session, "doc.open", json!({"path": path}));
    scratch.write(after);
    let rx = session.registry().bus().subscribe("doc.reloaded");
    let result = call(&mut session, "doc.reload", json!({"path": path}));
    let events: Vec<_> = rx.try_iter().collect();
    assert_eq!(events.len(), 1, "one doc.reloaded");
    (result, events[0].data.clone())
}

#[test]
fn a_changed_third_line_is_line_3_in_the_result_and_the_event() {
    let (result, event) = reload("# A\n\nold third\n\nfifth\n", "# A\n\nnew third\n\nfifth\n");
    assert_eq!(result["line"], 3, "{result}");
    assert_eq!(event["line"], 3, "{event}");
}

#[test]
fn a_line_appended_is_the_line_after_the_old_end() {
    let (result, event) = reload("# A\n\ntext\n", "# A\n\ntext\n\nmore\n");
    assert_eq!(result["line"], 4, "{result}");
    assert_eq!(event["line"], 4, "{event}");
}

/// Passes before the story too: there is no `line` yet.
#[test]
fn an_unchanged_file_has_no_line_in_the_result_or_the_event() {
    let text = "# A\n\nthird\n";
    let (result, event) = reload(text, text);
    assert!(result.get("line").is_none(), "{result}");
    assert!(event.get("line").is_none(), "{event}");
}
