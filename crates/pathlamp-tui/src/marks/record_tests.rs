//! The marks of a record of several source lines, each on the row that shows
//! the start of its line, on the drawn screen. The core compares no delimited
//! file yet, so the result of its `git.marks` job is handed to the client
//! here, as the event of a finished job would.

use std::collections::BTreeSet;

use pathlamp_core::Session;
use pathlamp_layout::Glyphs;
use serde_json::{Value, json};

use crate::view::{Size, ViewState, render_screen};

struct Viewer {
    session: Session,
    size: Size,
    _dir: tempfile::TempDir,
}

impl Viewer {
    /// A viewer on the CSV file `text`, which has the `marks`: a line, from
    /// 1, and its kind each.
    fn new(text: &str, marks: &[(usize, &str)], size: Size) -> Viewer {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f.csv");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::with_extensions(&[crate::register]);
        session
            .dispatch("doc.open", json!({ "path": path }))
            .unwrap();
        let view = session.state_mut::<ViewState>().unwrap();
        view.attach(size);
        crate::view::follow(&mut session);
        let view = session.state_mut::<ViewState>().unwrap();
        let runs: Vec<Value> = marks
            .iter()
            .map(|(line, kind)| json!({ "start": line, "end": line, "kind": kind }))
            .collect();
        let area = view.area();
        let (path, edition) = (area.path.clone().unwrap(), area.edition());
        let revision = edition.unwrap().revision;
        let finished = json!({
            "command": "git.marks",
            "state": "done",
            "result": { "path": path, "revision": revision, "marks": runs },
        });
        view.change_marks.take(&finished, edition);
        super::refresh(&mut session);
        Viewer {
            session,
            size,
            _dir: dir,
        }
    }

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.session
            .dispatch(method, params.clone())
            .unwrap_or_else(|error| panic!("{method} {params}: {error:?}"))
    }

    fn screen(&mut self) -> Vec<String> {
        let view = self.session.state_mut::<ViewState>().unwrap();
        let screen = render_screen(view, self.size);
        let area = screen.buffer.area;
        (0..area.height)
            .map(|y| {
                (0..area.width)
                    .map(|x| screen.buffer[(x, y)].symbol().to_owned())
                    .collect::<String>()
                    .trim_end()
                    .to_owned()
            })
            .collect()
    }
}

/// A record whose quoted field has the lines `L00` to `L11` and `END`, each
/// begun by a word of its own, with `NEW` among them.
fn lines() -> Vec<String> {
    let line = |i| format!("L{i:02} aaaa bbbb cccc dddd");
    let mut lines: Vec<String> = (0..12).map(line).chain(["END".to_owned()]).collect();
    lines.insert(3, "NEW aaaa bbbb cccc dddd".to_owned());
    lines
}

fn text(lines: &[String], end: &str) -> String {
    format!(
        "k,wide{end}a,first{end}b,\"{}\"{end}z,last{end}",
        lines.join(end)
    )
}

/// The words with a mark, and it.
const MARKS: [(&str, &str, char); 5] = [
    ("L00", "changed", '~'),
    ("NEW", "added", '+'),
    ("L04", "changed", '~'),
    ("L09", "removed", '-'),
    ("END", "changed", '~'),
];

fn line_of(text: &str, word: &str) -> usize {
    text[..text.find(word).unwrap()].matches('\n').count() + 1
}

fn viewer(end: &str, size: Size) -> (Viewer, String) {
    let text = text(&lines(), end);
    let marks = MARKS.map(|(word, kind, _)| (line_of(&text, word), kind));
    (Viewer::new(&text, &marks, size), text)
}

/// Each row with a word of [`MARKS`] has its mark, every other row a blank.
/// The words seen.
#[track_caller]
fn assert_marked(rows: &[String]) -> BTreeSet<&'static str> {
    let mut seen = BTreeSet::new();
    // The breadcrumbs and the status line are no rows of the document.
    for row in &rows[1..rows.len() - 1] {
        let here = MARKS.iter().filter(|(word, ..)| row.contains(word));
        let here: Vec<_> = here.collect();
        seen.extend(here.iter().map(|(word, ..)| *word));
        // Of a row with two, the strongest: changed, added, removed.
        let strongest = ['~', '+', '-']
            .into_iter()
            .find(|mark| here.iter().any(|(.., of)| of == mark));
        let drawn = row.chars().next().unwrap_or(' ');
        assert_eq!(drawn, strongest.unwrap_or(' '), "{row:?} in {rows:#?}");
    }
    seen
}

const TALL: Size = Size {
    width: 30,
    height: 40,
};

#[test]
fn the_marks_of_a_wrapped_record_are_on_the_rows_that_show_their_lines() {
    for end in ["\n", "\r\n"] {
        let (mut viewer, _) = viewer(end, TALL);
        viewer.ok("view.wrap", json!({ "enabled": true }));
        for width in [30, 44, 23, 70] {
            viewer.ok("view.resize", json!({ "width": width, "height": 40 }));
            viewer.size.width = width;
            let rows = viewer.screen();
            assert_eq!(assert_marked(&rows).len(), 5, "{rows:#?}");
        }
    }
}

#[test]
fn a_record_partly_above_the_screen_has_its_marks_on_the_same_rows() {
    let size = Size {
        width: 30,
        height: 8,
    };
    let (mut viewer, _) = viewer("\n", size);
    viewer.ok("view.wrap", json!({ "enabled": true }));
    let mut seen = BTreeSet::new();
    for _ in 0..30 {
        seen.extend(assert_marked(&viewer.screen()));
        viewer.ok("view.scroll", json!({ "unit": "line", "count": 1 }));
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
}

#[test]
fn going_to_a_changed_line_of_a_record_goes_to_the_row_with_the_mark() {
    let (mut viewer, text) = viewer("\n", TALL);
    viewer.ok("view.wrap", json!({ "enabled": true }));
    let back = MARKS.iter().rev();
    for (word, _, mark) in MARKS.iter().chain(back) {
        let line = line_of(&text, word);
        viewer.ok("view.goto", json!({ "target": "line", "value": line }));
        let index = viewer.ok("view.cursor", json!({}))["index"]
            .as_u64()
            .unwrap();
        let top = viewer.ok("view.info", json!({}))["top"].as_u64().unwrap();
        let rows = viewer.screen();
        let row = &rows[usize::try_from(index - top).unwrap() + 1];
        assert!(row.contains(word), "{word}: {row:?} in {rows:#?}");
        assert!(row.starts_with(*mark), "{word}: {row:?} in {rows:#?}");
    }
}

/// An empty line of a field is drawn as nothing but a blank: its mark is on
/// one row all the same.
#[test]
fn an_added_empty_line_of_a_field_is_marked_on_one_row() {
    let mut lines = lines();
    lines.insert(6, String::new());
    let text = text(&lines, "\n");
    let line = line_of(&text, "\n\nL0") + 1;
    let mut viewer = Viewer::new(&text, &[(line, "added")], TALL);
    viewer.ok("view.wrap", json!({ "enabled": true }));
    for width in 20..50 {
        viewer.ok("view.resize", json!({ "width": width, "height": 40 }));
        viewer.size.width = width;
        let rows = viewer.screen();
        let marked: Vec<_> = rows.iter().filter(|row| row.starts_with('+')).collect();
        assert_eq!(marked.len(), 1, "{width}: {rows:#?}");
        assert!(!marked[0].contains(" b "), "{width}: {rows:#?}");
    }
}

#[test]
fn a_record_that_is_not_wrapped_has_the_strongest_of_its_marks() {
    let (mut viewer, _) = viewer("\n", TALL);
    let rows = viewer.screen();
    let marked: Vec<_> = rows
        .iter()
        .filter(|row| row.starts_with(['+', '-', '~']))
        .collect();
    assert_eq!(marked.len(), 1, "{rows:#?}");
    assert!(marked[0].starts_with("~  b "), "{rows:#?}");
}
