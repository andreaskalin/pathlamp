//! Which documents have hyperlinks in the viewer: markdown only. In a
//! document of another kind a link's target is not a URL or a path from
//! the document's directory (a search hit is `path:line`, a directory
//! entry a path of its own), so its links stay plain text.

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use pathlamp_term::{Overrides, detect};
use pathlamp_tui::{Client, EventLoop, Size, Viewing};

fn first_redraw(path: &std::path::Path) -> String {
    let caps = detect(
        &|_| None,
        &Overrides {
            osc8: Some(true),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps;
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let size = Size {
        width: 60,
        height: 8,
    };
    let mut event_loop = EventLoop::new(session, Client::new_virtual(caps), size);
    event_loop
        .open(path.to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    event_loop.draw().unwrap();
    String::from_utf8(event_loop.front_end().redraws()[0].bytes.clone()).unwrap()
}

#[test]
fn a_directory_listing_has_no_hyperlinks_and_a_markdown_file_in_it_has() {
    let tmp = tempfile::Builder::new()
        .prefix("codeless hl kinds ")
        .tempdir()
        .unwrap();
    let dir = tmp.path();
    std::fs::write(dir.join("entry.md"), "[docs](https://example.com/x)\n").unwrap();
    let listing = first_redraw(dir);
    assert!(listing.contains("entry.md"), "{listing:?}");
    assert!(!listing.contains("\x1b]8"), "{listing:?}");
    let file = first_redraw(&dir.join("entry.md"));
    assert!(
        file.contains("\x1b]8;;https://example.com/x\x1b\\docs\x1b]8;;\x1b\\"),
        "{file:?}"
    );
}
