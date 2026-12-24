//! Shared by the tests of a job that ends while another document than
//! the area's is current (release 2, toc-blank-after-dir-pane): a
//! document whose job is held at a gate, gone away from, the job let end,
//! and come back to. The headings are far down, off the screen, so that
//! a row that names one is a row of the table of contents.
#![allow(dead_code, unused_imports)]

#[path = "../job_gate_common/mod.rs"]
mod job_gate_common;

use std::path::PathBuf;

pub use job_gate_common::{Gate, SIZE, batch, ok, rows, session, settle, viewing};
use pathlamp_term::ColorDepth;
use pathlamp_tui::view::render_screen;
use pathlamp_tui::{EventLoop, Viewing};
use ratatui::buffer::Buffer;
use serde_json::{Value, json};
use tempfile::TempDir;

/// What has a job whose result the view takes when it ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Made {
    /// The outline of a large JSON file.
    JsonOutline,
    /// The definitions of a source file, with colour.
    CodeOutline,
    /// The same without colour, where the outline asks for the job.
    PlainCodeOutline,
    /// A markdown file, whose headings no job makes.
    MarkdownOutline,
    /// The token colours of a source file.
    Colours,
    /// The implicit links of a markdown file.
    Links,
    /// The rows of a large minified JSON file.
    Rows,
}

impl Made {
    fn name(self) -> &'static str {
        match self {
            Made::JsonOutline | Made::Rows => "data.json",
            Made::CodeOutline | Made::PlainCodeOutline | Made::Colours => "code.rs",
            Made::MarkdownOutline | Made::Links => "notes.md",
        }
    }

    fn job(self) -> Option<&'static str> {
        match self {
            Made::JsonOutline => Some("doc.data_outline"),
            Made::CodeOutline | Made::PlainCodeOutline | Made::Colours => Some("doc.highlight"),
            Made::Links => Some("doc.implicit_links"),
            Made::Rows => Some("doc.format"),
            Made::MarkdownOutline => None,
        }
    }

    fn text(self) -> String {
        match self {
            Made::JsonOutline => {
                let filler = format!("    \"{}\",\n", "x".repeat(100)).repeat(3000);
                format!(
                    "{{\n  \"first\": [\n{filler}    0\n  ],\n  \"alpha\": 1,\n  \"omega\": 2\n}}\n"
                )
            }
            Made::CodeOutline | Made::PlainCodeOutline => {
                let above = "// filler\n".repeat(60);
                format!("{above}fn alpha() {{}}\n\nfn omega() {{}}\n")
            }
            Made::Colours => "fn alpha() {}\n".to_owned(),
            Made::MarkdownOutline => {
                let above = "filler\n\n".repeat(40);
                format!("{above}## alpha\n\ntext\n\n## omega\n\ntext\n")
            }
            Made::Links => "See [one](other.md) and docs.md here.\n".to_owned(),
            Made::Rows => {
                // Lines long enough to open formatted, none past
                // `format.max_line`, in a file large enough for a job.
                let line = vec!["\"xxxxxxxxxxxxxxxxxxxx\""; 40].join(",");
                let lines = vec![line; 300].join(",\n");
                format!("{{\"alpha\":1,\"filler\":[\n{lines}]}}\n")
            }
        }
    }

    fn has_outline(self) -> bool {
        matches!(
            self,
            Made::JsonOutline | Made::CodeOutline | Made::PlainCodeOutline | Made::MarkdownOutline
        )
    }
}

/// Where the reader is while the job ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Away {
    /// In the directory pane, left by `pane.close`.
    PaneThenClose,
    /// In the pane, left by `pane.focus` on the document.
    PaneThenFocus,
    /// In the pane, left by `doc.open` of the file.
    PaneThenOpen,
    /// In the pane, left by `nav.back`.
    PaneThenBack,
    /// In the pane, the table of contents opened only after it.
    PaneThenToc,
    /// The directory in the document area, no pane.
    Listing,
    /// The help.
    Help,
    /// Another file.
    OtherFile,
    /// A results list.
    Results,
}

pub struct Held {
    pub view: EventLoop,
    pub gate: Gate,
    made: Made,
    path: String,
    dir: PathBuf,
    _tmp: TempDir,
}

/// A viewer on the file for `made`, its job at the closed gate.
pub fn held(made: Made) -> Held {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-job-held-")
        .tempdir()
        .unwrap();
    std::fs::create_dir(tmp.path().join(".git")).unwrap();
    let dir = tmp.path().canonicalize().unwrap();
    std::fs::write(dir.join(made.name()), made.text()).unwrap();
    std::fs::write(dir.join("docs.md"), "# Docs\n").unwrap();
    std::fs::write(dir.join("other.md"), "# Other\n").unwrap();
    let path = dir.join(made.name()).to_str().unwrap().to_owned();
    let gate = Gate::default();
    gate.close();
    let mut session = session();
    match made {
        Made::JsonOutline => session.hold_outlining(gate.hook()),
        Made::CodeOutline | Made::PlainCodeOutline | Made::Colours => {
            session.hold_highlighting(gate.hook());
        }
        Made::Links => session.hold_implicit_links(gate.hook()),
        Made::Rows => session.hold_formatting(gate.hook()),
        Made::MarkdownOutline => {}
    }
    let color = if made == Made::PlainCodeOutline {
        ColorDepth::None
    } else {
        ColorDepth::Rgb
    };
    let view = viewing(session, &path, color);
    Held {
        view,
        gate,
        made,
        path,
        dir,
        _tmp: tmp,
    }
}

impl Held {
    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        ok(&mut self.view, method, params)
    }

    fn current(&mut self) -> Value {
        self.ok("session.info", json!({}))["current"].clone()
    }

    /// Lets the job end and takes it, where the reader is.
    pub fn end_job(&mut self) {
        self.gate.open();
        if let Some(job) = self.made.job() {
            settle(&mut self.view, job);
        }
    }

    pub fn go(&mut self, away: Away) {
        match away {
            Away::PaneThenClose
            | Away::PaneThenFocus
            | Away::PaneThenOpen
            | Away::PaneThenBack
            | Away::PaneThenToc => {
                self.ok("pane.open", json!({"name": "dir"}));
                self.ok("pane.focus", json!({"name": "dir"}));
            }
            Away::Listing => {
                let dir = self.dir.to_str().unwrap().to_owned();
                self.ok("dir.open", json!({ "path": dir }));
            }
            Away::Help => {
                self.ok("help.open", json!({}));
            }
            Away::OtherFile => {
                let other = self.dir.join("other.md").to_str().unwrap().to_owned();
                self.ok("doc.open", json!({ "path": other }));
            }
            Away::Results => {
                let target = self.dir.join("other.md").to_str().unwrap().to_owned();
                self.view
                    .session_mut()
                    .open_list("results:files", &[("other".to_owned(), target)]);
                // A turn, so that the view follows.
                self.ok("doc.info", json!({}));
            }
        }
        assert_ne!(self.current(), self.path.as_str(), "the premise: {away:?}");
    }

    pub fn come_back(&mut self, away: Away) {
        match away {
            Away::PaneThenClose => {
                self.ok("pane.close", json!({"name": "dir"}));
            }
            Away::PaneThenFocus => {
                self.ok("pane.focus", json!({"name": "document"}));
            }
            Away::PaneThenOpen => {
                let path = self.path.clone();
                self.ok("doc.open", json!({ "path": path }));
            }
            Away::PaneThenToc => {
                self.ok("pane.close", json!({"name": "dir"}));
                self.ok("pane.open", json!({"name": "toc"}));
            }
            Away::PaneThenBack | Away::Listing | Away::Help | Away::OtherFile | Away::Results => {
                self.ok("nav.back", json!({}));
            }
        }
        assert_eq!(self.current(), self.path.as_str(), "the premise: {away:?}");
    }

    /// The first cell of the first place the screen says `needle`.
    fn find(buffer: &Buffer, needle: &str) -> Option<(u16, u16)> {
        let area = buffer.area;
        (0..area.height).find_map(|y| {
            let cells: Vec<&str> = (0..area.width).map(|x| buffer[(x, y)].symbol()).collect();
            (0..cells.len()).find_map(|x| {
                cells[x..]
                    .concat()
                    .starts_with(needle)
                    .then(|| (u16::try_from(x).unwrap(), y))
            })
        })
    }

    /// Whether the screen shows what the job makes.
    pub fn shows_it(&mut self) -> bool {
        if self.made.has_outline() {
            let rows = rows(&mut self.view);
            let lists = |name: &str| rows.iter().any(|row| row.contains(name));
            let (alpha, omega) = (lists("alpha"), lists("omega"));
            assert_eq!(alpha, omega, "the whole outline or none: {rows:#?}");
            return alpha;
        }
        match self.made {
            Made::Colours => {
                let screen = render_screen(self.view.view_mut(), SIZE);
                let buffer = &screen.buffer;
                let keyword = Held::find(buffer, "fn alpha").expect("the code is shown");
                // The keyword, in another colour than the brace.
                let brace = Held::find(buffer, "{}").expect("the code is shown");
                buffer[keyword].fg != buffer[brace].fg
            }
            Made::Links => {
                let screen = render_screen(self.view.view_mut(), SIZE);
                let (x, y) = Held::find(&screen.buffer, "docs.md here").expect("the text is shown");
                screen.link_at(x, y).is_some()
            }
            Made::Rows => self.ok("view.info", json!({}))["format"]["formatted"] == true,
            _ => unreachable!("an outline"),
        }
    }
}

/// The job of `made` ends while the reader is `away`; back, the view
/// shows what it made.
pub fn kept(made: Made, away: Away) {
    let mut f = held(made);
    if made.has_outline() && away != Away::PaneThenToc {
        f.ok("pane.open", json!({"name": "toc"}));
    }
    if let Some(job) = made.job() {
        assert!(!f.shows_it(), "the premise: {job} is held");
        f.gate.wait_arrived(1);
    }
    f.go(away);
    f.end_job();
    f.come_back(away);
    assert!(
        f.shows_it(),
        "{made:?} after {away:?}: {:#?}",
        rows(&mut f.view)
    );
}

/// The job of `made` still runs when the reader comes back from `away`,
/// and ends then.
pub fn ends_after_the_return(made: Made, away: Away) {
    let mut f = held(made);
    if made.has_outline() && away != Away::PaneThenToc {
        f.ok("pane.open", json!({"name": "toc"}));
    }
    f.go(away);
    f.come_back(away);
    f.end_job();
    assert!(
        f.shows_it(),
        "{made:?} after {away:?}: {:#?}",
        rows(&mut f.view)
    );
}
