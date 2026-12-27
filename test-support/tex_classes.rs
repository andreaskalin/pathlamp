// The classes of TeX, for the tests of the colours of formulas (markdown 6,
// tex-colours). No crate has this file as part of it: a test takes it in with
// `#[path]`.
//
// What the colours of a formula are to be is asked of the highlighter itself:
// those that a fence of `latex` gives the same TeX between dollar signs
// ([`Reader::tex`]). They are the signs the formula has, for a `$$…$$` stays
// one with a `$` in it; a `math` fence, which has none, counts as a `$$…$$`.
//
// A class is told of each byte of a text ([`Classes`]), by its place, so that
// it does not matter in how many spans or chunks the job gives it.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use pathlamp_core::Session;
use serde_json::{Value, json};

/// The class of each byte that has one, by its place.
pub type Classes = BTreeMap<usize, String>;

/// Asks a session what the highlighting job says of a markdown text.
pub struct Reader {
    session: Session,
    dir: tempfile::TempDir,
    known: HashMap<String, Classes>,
    asked: usize,
}

impl Default for Reader {
    fn default() -> Self {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-tex-classes-")
            .tempdir()
            .unwrap();
        Reader {
            session: Session::new(),
            dir,
            known: HashMap::new(),
            asked: 0,
        }
    }
}

impl Reader {
    /// The classes that the one job of a file `md` gives. Every token is on
    /// the lines its chunk says, and none is given twice.
    #[track_caller]
    pub fn tokens(&mut self, md: &str) -> Classes {
        self.asked += 1;
        let path = self.dir.path().join(format!("{}.md", self.asked));
        std::fs::write(&path, md).unwrap();
        let path = path.to_str().unwrap();
        let opened = self.session.dispatch("doc.open", json!({ "path": path }));
        opened.unwrap();
        let bus = self.session.registry().bus();
        let events = bus.subscribe_in_process("doc.progressed");
        let job = self.session.highlight(None, None).unwrap().job;
        self.session.wait_job(&job, None).unwrap();
        self.session.dispatch("doc.close", json!({})).unwrap();
        let mut classes = Classes::new();
        for event in events.try_iter() {
            let progress = &event.data["progress"];
            for token in progress["tokens"].as_array().unwrap() {
                add(md, progress, token, &mut classes);
            }
        }
        classes
    }

    /// The classes of the bytes of `tex` in a fence of `latex`, between
    /// `signs`.
    pub fn tex(&mut self, tex: &str, signs: &str) -> Classes {
        let fence = format!("```latex\n{signs}{tex}{signs}\n```\n");
        if let Some(known) = self.known.get(&fence) {
            return known.clone();
        }
        let start = "```latex\n".len() + signs.len();
        let within = self.tokens(&fence).into_iter();
        let within: Classes = within
            .filter(|(at, _)| (start..start + tex.len()).contains(at))
            .map(|(at, class)| (at - start, class))
            .collect();
        self.known.insert(fence, within.clone());
        within
    }

    /// The classes of the TeX of the formula written at `source` in `md`,
    /// whose TeX is `tex`.
    #[track_caller]
    pub fn formula(&mut self, md: &str, source: Range<usize>, tex: &str) -> Classes {
        let classes = self.tex(tex, signs_of(&md[source.clone()]));
        let mut placed = Classes::new();
        for (at, bytes) in places(md, source, tex) {
            if let Some(class) = classes.get(&at) {
                placed.extend(bytes.map(|at| (at, class.clone())));
            }
        }
        placed
    }

    /// The classes of all of `formulas` in `md`, each what is written, which
    /// `md` has once, and its TeX.
    #[track_caller]
    pub fn formulas(&mut self, md: &str, formulas: &[(&str, &str)]) -> Classes {
        let mut classes = Classes::new();
        for (written, tex) in formulas {
            assert_eq!(md.matches(written).count(), 1, "{written:?} in {md:?}");
            let start = md.find(written).unwrap();
            classes.extend(self.formula(md, start..start + written.len(), tex));
        }
        classes
    }
}

#[track_caller]
fn add(md: &str, progress: &Value, token: &Value, classes: &mut Classes) {
    let number = |value: &Value| usize::try_from(value.as_u64().unwrap()).unwrap();
    let (start, end) = (number(&token["start"]), number(&token["end"]));
    assert!(start < end && md.get(start..end).is_some(), "{token}");
    let line = md[..start].matches('\n').count() + 1;
    let lines = number(&progress["first_line"])..=number(&progress["last_line"]);
    assert!(lines.contains(&line), "{token} on line {line} of {lines:?}");
    for at in start..end {
        let class = token["class"].as_str().unwrap().to_owned();
        let given = classes.insert(at, class);
        assert_eq!(given, None, "{token} is over another");
    }
}

/// The dollar signs of the formula `written`.
pub fn signs_of(written: &str) -> &'static str {
    match written.strip_prefix('$') {
        Some(rest) if !rest.starts_with('$') => "$",
        _ => "$$",
    }
}

/// Where each byte of `tex`, but its line endings, is in `md`, in the formula
/// written at `source`. What a container puts before a line is of none, and an
/// escaped bar in a table is one with its backslash.
#[track_caller]
pub fn places(md: &str, source: Range<usize>, tex: &str) -> Vec<(usize, Range<usize>)> {
    let mut start = source.start;
    let mut written = Vec::new();
    for line in md[source].split('\n') {
        written.push((start, line));
        start += line.len() + 1;
    }
    let lines = tex.split('\n').count();
    // The marks may have lines of their own.
    let own = usize::from(written.len() > lines);
    let mut places = Vec::new();
    let mut at = 0;
    for (n, line) in tex.split('\n').enumerate() {
        let (start, on) = written[n + own];
        let bar = if on.contains(line) { "|" } else { "\\|" };
        let line_written = line.replace('|', bar);
        let found = match n + own {
            0 => on.find(&line_written),
            _ => on.rfind(&line_written),
        };
        let mut place = start + found.unwrap_or_else(|| panic!("{line:?} is not in {on:?}"));
        for c in line.chars() {
            let len = if c == '|' { bar.len() } else { c.len_utf8() };
            if c == '|' {
                places.push((at, place..place + len));
            } else {
                places.extend((0..len).map(|i| (at + i, place + i..place + i + 1)));
            }
            at += c.len_utf8();
            place += len;
        }
        at += 1;
    }
    places
}

/// `classes` as a reader of a failed test wants them: each text of one class.
pub fn told(md: &str, classes: &Classes) -> Vec<String> {
    let mut runs: Vec<(Range<usize>, &str)> = Vec::new();
    for (&at, class) in classes {
        match runs.last_mut() {
            Some((run, of)) if run.end == at && of == class => run.end = at + 1,
            _ => runs.push((at..at + 1, class)),
        }
    }
    let run = |(run, class): (Range<usize>, &str)| {
        let text = String::from_utf8_lossy(&md.as_bytes()[run.clone()]).into_owned();
        format!("{} {text:?} {class}", run.start)
    };
    runs.into_iter().map(run).collect()
}
