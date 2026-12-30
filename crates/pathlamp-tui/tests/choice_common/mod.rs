//! Shared by the tests of the choice kept for a file of data (markdown 6,
//! format-choice-kept): the files, the ways to leave one and come back,
//! and readers for what the view says of it.
//!
//! The viewer is the one of `written_common`, which the test file declares
//! beside this module.
#![allow(dead_code)]

use std::sync::{Arc, Condvar, Mutex};

use pathlamp_tui::Size;
use serde_json::{Value, json};

use crate::written_common::{SIZE, Viewer, read_whole, viewer_with};

/// The size over which a job makes the plan (`INLINE_BYTES` of the core).
pub const JOB_BYTES: usize = 256 * 1024;

/// A kind of data, with the texts and rows of its files here: a record
/// `n` to each source line, none longer than `format.auto_min_line`, so
/// that `minified` shows them as written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Data {
    Json,
    JsonLines,
    Xml,
}

pub const KINDS: [Data; 3] = [Data::Json, Data::JsonLines, Data::Xml];

impl Data {
    pub fn kind(self) -> &'static str {
        match self {
            Data::Json => "json",
            Data::JsonLines => "jsonl",
            Data::Xml => "xml",
        }
    }

    /// The name of the file shown first.
    pub fn name(self) -> String {
        format!("doc.{}", self.kind())
    }

    /// `records` records, each on a line of its own. The first is on line
    /// 2, but for JSON Lines.
    pub fn text(self, records: usize) -> String {
        let lines: Vec<String> = (0..records).map(|n| self.written(n)).collect();
        match self {
            Data::Json => format!("[\n{}\n]\n", lines.join(",\n")),
            Data::JsonLines => format!("{}\n", lines.join("\n")),
            Data::Xml => format!("<list>\n{}\n</list>\n", lines.join("\n")),
        }
    }

    /// Record `n` as the file has it: on one row only as written.
    pub fn written(self, n: usize) -> String {
        match self {
            Data::Json | Data::JsonLines => format!("{{\"id\":{n},\"label\":\"item {n}\"}}"),
            Data::Xml => format!("<item id=\"{n}\"><name>item {n}</name><at/></item>"),
        }
    }

    /// A whole row of record `n`, its indent off, that only the formatted
    /// view has.
    pub fn row(self, n: usize) -> String {
        match self {
            Data::Json | Data::JsonLines => format!("\"label\": \"item {n}\""),
            Data::Xml => format!("<name>item {n}</name>"),
        }
    }

    pub fn formatted(self) -> Value {
        json!({"kind": self.kind(), "enabled": true, "formatted": true})
    }

    pub fn as_written(self) -> Value {
        json!({"kind": self.kind(), "enabled": false, "formatted": false})
    }

    /// Asked for formatted, and shown as written because of `reason`.
    pub fn held_back(self, reason: &str) -> Value {
        json!({
            "kind": self.kind(), "enabled": true, "formatted": false, "reason": reason
        })
    }

    pub fn shown(self, enabled: bool) -> Value {
        if enabled {
            self.formatted()
        } else {
            self.as_written()
        }
    }
}

/// A viewer on `text` saved as `doc.` and the kind, beside `other.md`,
/// with `format.auto` at `auto`.
pub fn viewer_on(data: Data, text: &str, auto: &str) -> Viewer {
    viewer_of(data, text, SIZE, &[("format.auto", json!(auto))])
}

pub fn viewer_of(data: Data, text: &str, size: Size, options: &[(&str, Value)]) -> Viewer {
    let other = "# Other\n\nbody of **other**\n";
    let files = [(&*data.name(), text), ("other.md", other)];
    viewer_with(&files, size, options)
}

/// `view.format` with `enabled`: the reader's choice.
pub fn choose(v: &mut Viewer, enabled: bool) -> Value {
    v.ok("view.format", json!({"enabled": enabled}))
}

pub type Step = (&'static str, Value);

/// The steps, a large file read whole before the next, with `$DOC` as the path of the file `name`, `$OTHER` as the
/// path of another one and `$DIR` as their directory.
pub fn walk(v: &mut Viewer, name: &str, steps: &[Step]) {
    let (doc, other) = (v.path(name), v.path("other.md"));
    let dir = v.dir.to_str().unwrap().to_owned();
    for (method, params) in steps {
        let params = params.to_string();
        let params = params.replace("$DOC", &doc).replace("$OTHER", &other);
        let params = params.replace("$DIR", &dir);
        v.ok(method, serde_json::from_str(&params).unwrap());
        read_whole(&mut v.view);
    }
}

/// A way to leave a document and come back to it. The last step is the one
/// that shows it again.
pub struct Way {
    pub name: &'static str,
    /// Whether the document is closed on the way.
    pub closes: bool,
    pub steps: Vec<Step>,
}

impl Way {
    /// Whether it is a way back in the history, to the place left; a file
    /// opened is shown from its first line, as any is.
    pub fn is_back(&self) -> bool {
        self.steps.last().unwrap().0 != "doc.open"
    }
}

pub fn ways() -> Vec<Way> {
    let other = ("doc.open", json!({"path": "$OTHER"}));
    let open = ("doc.open", json!({"path": "$DOC"}));
    let close = ("doc.close", json!({"path": "$DOC"}));
    let back = ("nav.back", json!({}));
    let help = ("help.open", json!({}));
    let way = |name, steps: &[&Step]| Way {
        name,
        closes: steps.iter().any(|step| step.0 == "doc.close"),
        steps: steps.iter().map(|step| (*step).clone()).collect(),
    };
    vec![
        way("the help", &[&help, &back]),
        way("another document and back", &[&other, &back]),
        way("another document, opened again", &[&other, &open]),
        way(
            "two steps back",
            &[&other, &help, &("nav.back", json!({"count": 2}))],
        ),
        way(
            "a jump in the history",
            &[&other, &("nav.jump", json!({"index": 0}))],
        ),
        way(
            "a list and back",
            &[
                &("search.filter_lines", json!({"pattern": "item 1"})),
                &back,
            ],
        ),
        way(
            "the directory and back",
            &[&("doc.open", json!({"path": "$DIR"})), &back],
        ),
        way("closed, and opened again", &[&other, &close, &open]),
        way("closed, and back", &[&other, &close, &back]),
        way("closed when shown, and opened", &[&close, &open]),
    ]
}

/// The rows of the last turn's frame, and the cursor's and the top's rows
/// and the cursor's source line. Asked between two turns, so that what the
/// view would mend in a later turn is seen here as it is.
pub fn seen(v: &mut Viewer) -> (Vec<String>, Value) {
    let frame = v.frame();
    let session = v.view.session_mut();
    let info = session.dispatch("view.info", json!({})).unwrap();
    let cursor = session.dispatch("view.cursor", json!({})).unwrap();
    let place = json!({
        "top": info["top"], "cursor": info["cursor"], "line": cursor["line"],
        "format": info["format"]["formatted"],
    });
    (frame, place)
}

/// Whether a row of the document is `row`, its indent off.
pub fn has_row(rows: &[String], row: &str) -> bool {
    rows.iter()
        .any(|shown| shown.trim().trim_end_matches(',') == row)
}

/// The file is shown formatted, or as written, with record `n` on the
/// screen: `view.info` says so and so do the rows.
#[track_caller]
pub fn assert_shown(v: &mut Viewer, data: Data, enabled: bool, n: usize, what: &str) {
    assert_eq!(v.format(), data.shown(enabled), "{what}");
    let row = if enabled {
        data.row(n)
    } else {
        data.written(n)
    };
    let body = v.body();
    assert!(has_row(&body, &row), "{what}: no row is {row:?}: {body:#?}");
}

/// The ids of the jobs that made or make a plan, with their states.
pub fn plan_jobs(v: &mut Viewer) -> Vec<(String, String)> {
    let jobs = v.ok("job.list", json!({}))["jobs"].clone();
    let jobs = jobs.as_array().unwrap().iter();
    jobs.filter(|job| job["command"] == "doc.format")
        .map(|job| {
            let word = |name: &str| job[name].as_str().unwrap().to_owned();
            (word("job"), word("state"))
        })
        .collect()
}

type Door = Arc<(Mutex<bool>, Condvar)>;

/// The gate a job waits at before it makes a plan: open until a test
/// closes it, and opened when it is dropped, so that a failed test leaves
/// no worker waiting. Made after its viewer, it is dropped before it.
pub struct Gate(Door);

impl Gate {
    /// The gate of the jobs of `v`.
    pub fn of(v: &mut Viewer) -> Gate {
        let gate = Gate(Arc::new((Mutex::new(true), Condvar::new())));
        let at = Arc::clone(&gate.0);
        v.view.session_mut().hold_formatting(move || {
            let mut open = at.0.lock().unwrap();
            while !*open {
                open = at.1.wait(open).unwrap();
            }
        });
        gate
    }

    pub fn open(&self) {
        self.set(true);
    }

    pub fn close(&self) {
        self.set(false);
    }

    fn set(&self, open: bool) {
        *self.0.0.lock().unwrap() = open;
        self.0.1.notify_all();
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        self.open();
    }
}
