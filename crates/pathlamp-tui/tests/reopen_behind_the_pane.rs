//! A file closed and opened again counts as another text, also when the
//! view did not see it closed (release 2, reopen-in-one-request-stale):
//! while the directory pane has the focus the document area keeps the
//! file, which is closed and changed behind it and then shown again. It
//! starts at revision 1 again, as the text the area holds.

mod one_request_common;

use one_request_common::*;
use serde_json::json;

/// The pane shows the directory, and the file in the area was closed and
/// changed to `new`.
fn closed_behind_the_pane(new: &str) -> Viewer {
    let mut viewer = Viewer::new(&documents(), &text());
    let commands = [
        goto(40),
        ("pane.open", json!({"name": "dir"})),
        ("pane.focus", json!({"name": "dir"})),
        ("doc.close", json!({"path": path()})),
    ];
    for answer in viewer.run(&commands, &[1; 4]) {
        assert!(answer.get("error").is_none(), "{answer}");
    }
    let info = ok(&mut viewer.view, "session.info", json!({}));
    assert_eq!(info["current"], viewer.dir.to_str().unwrap(), "the premise");
    viewer.write(new);
    viewer
}

fn shows(viewer: &mut Viewer, wanted: &str) {
    let rows = screen(&mut viewer.view);
    assert!(rows.iter().any(|row| row.contains(wanted)), "{rows:#?}");
}

#[test]
fn a_file_opened_again_from_the_pane_shows_its_new_text() {
    let mut viewer = closed_behind_the_pane("the new text\n");
    let answers = viewer.run(&[("doc.open", json!({"path": path()}))], &[1]);
    assert_eq!(answers[0]["result"]["revision"], 1, "the premise");
    shows(&mut viewer, "the new text");
}

#[test]
fn closing_the_pane_shows_the_new_text_of_the_file_closed_behind_it() {
    let mut viewer = closed_behind_the_pane(&text().replace("para", "PARA"));
    viewer.run(&[("pane.close", json!({"name": "dir"}))], &[1]);
    let at = ok(&mut viewer.view, "view.cursor", json!({}));
    assert_eq!(at["line"], 40, "the place left: {at}");
    shows(&mut viewer, "PARA");
}
