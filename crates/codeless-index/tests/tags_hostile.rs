//! A hostile `tags` file cannot stall a lookup; ordinary patterns still resolve.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use codeless_index::TagsFile;
use std::sync::mpsc;
use std::time::Duration;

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


const SORTED: &str = "!_TAG_FILE_SORTED\t1\t/0=unsorted, 1=sorted, 2=foldcase/\n";

#[test]
fn a_thousand_long_almost_matching_patterns_do_not_stall_a_lookup() {
    let scratch = Scratch::new();
    // One line, as long as a source file may be.
    scratch.write("big.rs", "a".repeat((2 << 20) - 1));
    // Tens of KiB that match all but the last byte, at every offset.
    let pattern = format!("{}b", "a".repeat(30_000));
    let mut tags = SORTED.to_owned();
    for _ in 0..1000 {
        tags.push_str(&format!("hostile\tbig.rs\t/{pattern}/;\"\tf\n"));
    }
    scratch.write("tags", tags);
    let file = scratch.open();
    let (done, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(file.lookup("hostile"));
    });
    let hints = wait
        .recv_timeout(Duration::from_secs(10))
        .expect("the lookup finishes");
    assert!(hints.is_empty());
}

#[test]
fn ordinary_patterns_still_resolve() {
    let scratch = Scratch::new();
    scratch.write(
        "src/main.rs",
        "use std::fmt;\nfn dispatch(command: &str) {\n    display(command);\n}\npub struct Table;\n",
    );
    scratch.write(
        "tags",
        format!(
            "{SORTED}both\tsrc/main.rs\t/^fn dispatch(command: &str) {{$/;\"\tf\n\
             head\tsrc/main.rs\t/^pub struct/;\"\ts\n\
             middle\tsrc/main.rs\t/display(/;\"\tf\n\
             tail\tsrc/main.rs\t/Table;$/;\"\ts\n"
        ),
    );
    let tags = scratch.open();
    assert_eq!(tags.lookup("both")[0].line, 2);
    assert_eq!(tags.lookup("head")[0].line, 5);
    assert_eq!(tags.lookup("tail")[0].line, 5);
    assert_eq!(tags.lookup("middle")[0].line, 3);
}

#[test]
fn a_pattern_over_the_limit_stays_unresolved_while_a_line_number_still_works() {
    let scratch = Scratch::new();
    let long = "x".repeat(2000);
    scratch.write("a.rs", format!("{long}\nfn f() {{}}\n"));
    scratch.write(
        "tags",
        format!("{SORTED}f\ta.rs\t/^{long}$/;\"\tf\nf\ta.rs\t2;\"\tf\n"),
    );
    let hints = scratch.open().lookup("f");
    assert_eq!(hints.iter().map(|h| h.line).collect::<Vec<_>>(), [2]);
}
