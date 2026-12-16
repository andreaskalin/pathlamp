//! `view.format` on XML (code 6, format-xml-layout), on the virtual
//! client through the dispatcher: a one-line `.xml` file is shown one
//! element per row, and an invalid one as written with the message.
//!
//! The viewer is 60 columns by 20 rows: the breadcrumbs bar, 18 rows of
//! document and the status line.

mod mouse_common;

use mouse_common::*;
use pathlamp_tui::{EventLoop, Size};
use serde_json::json;

const SIZE: Size = Size {
    width: 60,
    height: 20,
};

fn viewing_xml(name: &str, text: &str) -> (EventLoop, tempfile::TempDir) {
    viewing_file(name, text, SIZE, false)
}

#[test]
fn a_one_line_xml_file_is_shown_one_element_per_row() {
    let text = concat!(
        r#"<?xml version="1.0"?>"#,
        r#"<catalog lang="en"><book id="b1"><title>Rust &amp; XML</title>"#,
        r#"<tags><tag>one</tag><tag>two</tag></tags><cover href="c.png"/>"#,
        r#"</book><!-- end --></catalog>"#,
        "\n",
    );
    let (mut view, _tmp) = viewing_xml("data.xml", text);
    let on = ok(&mut view, "view.format", json!({}));
    assert_eq!(
        on,
        json!({"kind": "xml", "enabled": true, "formatted": true})
    );
    let shown = screen(&mut view);
    let expected = [
        r#"<?xml version="1.0"?>"#,
        r#"<catalog lang="en">"#,
        r#"  <book id="b1">"#,
        r#"    <title>Rust &amp; XML</title>"#,
        r#"    <tags>"#,
        r#"      <tag>one</tag>"#,
        r#"      <tag>two</tag>"#,
        r#"    </tags>"#,
        r#"    <cover href="c.png"/>"#,
        r#"  </book>"#,
        r#"  <!-- end -->"#,
        r#"</catalog>"#,
    ];
    assert_eq!(&shown[1..=expected.len()], expected, "{shown:?}");
    assert!(status(&mut view).contains("formatted"), "{shown:?}");
}

#[test]
fn invalid_xml_is_shown_as_written_with_the_message() {
    let text = "<a>\n  <b>x</c>\n</a>\n";
    // Wide, so that the whole message fits on the status line.
    let size = Size {
        width: 200,
        height: 20,
    };
    let (mut view, _tmp) = viewing_file("bad.xml", text, size, false);
    // An `.xml` file asks for formatting when it opens (format-xml-claimed),
    // so the call names the state rather than toggling it.
    let answer = ok(&mut view, "view.format", json!({"enabled": true}));
    assert_eq!(
        answer,
        json!({"kind": "xml", "enabled": true, "formatted": false, "reason": "invalid"})
    );
    let shown = screen(&mut view);
    assert_eq!(&shown[1..4], ["<a>", "  <b>x</c>", "</a>"], "{shown:?}");
    let last = status(&mut view);
    assert!(last.contains("not formatted: invalid"), "{last}");
    assert!(last.contains(" at 2:"), "{last}");
    assert!(!last.contains("JSON"), "{last}");
}
