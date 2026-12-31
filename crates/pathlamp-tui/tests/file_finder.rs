//! The file finder on the virtual client: `prompt.open kind=files`, the
//! candidate list beneath the prompt, the selection, and what accept
//! and abort do.
//!
//! The project is a throwaway tree with a `.git` directory:
//! `docs/architecture.md`, `docs/command-api.md` and `src/main.rs`, the
//! file the viewer shows first. Walks are waited for by their
//! `search.finished` on the bus, turning the loop until it has come,
//! never for a time.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use pathlamp_core::Session;
use pathlamp_core::command::{CommandSpec, Error, Event as Published, Layer, Registry, Stability};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, ColorDepth, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, ViewState, Viewing};
use serde_json::{Value, json};

const SIZE: Size = Size {
    width: 60,
    height: 12,
};

fn caps() -> Caps {
    detect(
        &|_| None,
        &Overrides {
            color: Some(ColorDepth::Rgb),
            synchronized_output: Some(false),
            ..Overrides::default()
        },
    )
    .caps
}

fn project(files: &[(String, String)]) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-tui-file-finder-")
        .tempdir()
        .unwrap();
    let root = tmp.path();
    std::fs::create_dir_all(root.join(".git")).unwrap();
    for (file, text) in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let root = std::fs::canonicalize(root).unwrap();
    (tmp, root)
}

fn three() -> Vec<(String, String)> {
    [
        ("docs/architecture.md", "# Architecture\n"),
        ("docs/command-api.md", "# Commands\n"),
        ("src/main.rs", "fn main() {}\n"),
    ]
    .map(|(f, t)| (f.to_owned(), t.to_owned()))
    .to_vec()
}

struct Fixture {
    view: EventLoop,
    root: PathBuf,
    finished: Receiver<Published>,
    progressed: Receiver<Published>,
}

/// A viewer on `src/main.rs` of a project made of `files`.
fn viewing_files(files: &[(String, String)]) -> (Fixture, tempfile::TempDir) {
    viewing_sized(files, SIZE)
}

/// As [`viewing_files`], on a screen of `size`.
fn viewing_sized(files: &[(String, String)], size: Size) -> (Fixture, tempfile::TempDir) {
    let (tmp, root) = project(files);
    (viewing_root(root, size), tmp)
}

/// A viewer on `src/main.rs` of the project at `root`.
fn viewing_root(root: PathBuf, size: Size) -> Fixture {
    let session = Session::with_extensions(&[pathlamp_tui::register]);
    let finished = session
        .registry()
        .bus()
        .subscribe_in_process("search.finished");
    let progressed = session
        .registry()
        .bus()
        .subscribe_in_process("search.progressed");
    let mut view = EventLoop::new(session, Client::new_virtual(caps()), size);
    view.open(root.join("src/main.rs").to_str().unwrap(), Glyphs::Unicode)
        .unwrap();
    view.draw().unwrap();
    Fixture {
        view,
        root,
        finished,
        progressed,
    }
}

fn viewing() -> (Fixture, tempfile::TempDir) {
    viewing_files(&three())
}

fn dispatch(view: &mut EventLoop, method: &str, params: Value) -> Result<Value, Value> {
    let (reply, answer) = mpsc::channel();
    view.sender()
        .send(Event::Command {
            method: method.into(),
            params,
            reply: Some(reply),
        })
        .unwrap();
    loop {
        view.turn().unwrap();
        if let Ok(result) = answer.try_recv() {
            return result.map_err(|error| serde_json::to_value(error).unwrap());
        }
    }
}

fn ok(view: &mut EventLoop, method: &str, params: Value) -> Value {
    dispatch(view, method, params).unwrap_or_else(|e| panic!("{method}: {e}"))
}

fn screen(view: &mut EventLoop) -> Vec<String> {
    let lines = ok(view, "view.render", json!({}))["lines"].clone();
    serde_json::from_value(lines).unwrap()
}

fn current(view: &mut EventLoop) -> String {
    ok(view, "doc.info", json!({}))["path"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn history_len(view: &mut EventLoop) -> usize {
    ok(view, "nav.history", json!({}))["entries"]
        .as_array()
        .unwrap()
        .len()
}

fn insert(view: &mut EventLoop, text: &str) {
    ok(
        view,
        "prompt.edit",
        json!({"action": "insert", "text": text}),
    );
}

fn select(view: &mut EventLoop, direction: &str) -> Result<Value, Value> {
    dispatch(
        view,
        "prompt.edit",
        json!({"action": "select", "direction": direction}),
    )
}

impl Fixture {
    /// Turns the loop until a `search.finished` has been published,
    /// then once more so that the client has taken it.
    fn wait_finished(&mut self) {
        loop {
            if self.finished.try_recv().is_ok() {
                break;
            }
            self.view.turn().unwrap();
        }
        ok(&mut self.view, "view.info", json!({}));
    }

    /// Opens the finder and waits for its walk.
    fn open_finder(&mut self) {
        ok(&mut self.view, "prompt.open", json!({"kind": "files"}));
        self.wait_finished();
    }

    /// The list: the rows above the prompt row, top to bottom, as far
    /// as they are candidates (rows of the document, the message and
    /// the status line are not).
    fn list(&mut self) -> Vec<String> {
        let rows = screen(&mut self.view);
        let prompt = rows.len() - 1;
        rows[..prompt]
            .iter()
            .rev()
            .map(|row| row.trim().to_owned())
            .skip_while(|row| row.starts_with("walking: ") || row == "no file matches")
            .take_while(|row| row.contains('/') || row.ends_with(".md") || row.ends_with(".rs"))
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect()
    }

    /// What `search.files` answers for `pattern` now: the paths in order.
    fn ranked(&mut self, pattern: &str) -> Vec<String> {
        ok(
            &mut self.view,
            "search.files",
            json!({"pattern": pattern, "path": self.root}),
        )["matches"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m["path"].as_str().unwrap().to_owned())
            .collect()
    }

    fn absolute(&self, relative: &str) -> String {
        self.root.join(relative).to_str().unwrap().to_owned()
    }
}

// Opening, listing, narrowing.

#[test]
fn opening_lists_the_files_above_the_prompt_with_the_first_selected() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    let mut listed = fixture.list();
    let first = listed[0].clone();
    listed.sort();
    assert_eq!(
        listed,
        ["docs/architecture.md", "docs/command-api.md", "src/main.rs"]
    );
    let all = fixture.ranked("");
    assert_eq!(first, all[0], "the first row is the first match");
    let info = ok(&mut fixture.view, "doc.info", json!({}));
    assert_eq!(info["path"], fixture.absolute("src/main.rs"));
}

#[test]
fn opening_starts_a_walk_with_refresh() {
    let (mut fixture, _tmp) = viewing();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "files"}));
    let jobs = ok(&mut fixture.view, "job.list", json!({}));
    let walks = jobs["jobs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|job| job["command"] == "search.files")
        .count();
    assert_eq!(walks, 1, "{jobs}");
    fixture.wait_finished();
}

#[test]
fn typing_narrows_the_list_in_the_order_search_files_ranks() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    insert(&mut fixture.view, "arch");
    assert_eq!(fixture.list(), ["docs/architecture.md"]);
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    insert(&mut fixture.view, "ma");
    let ranked = fixture.ranked("ma");
    assert!(ranked.len() >= 2, "{ranked:?}");
    assert_eq!(fixture.list(), ranked);
}

// Drawing.

/// For each list row: a mask, `R` where the cell is reversed and `.`
/// where it is not, then `|` and the row's text.
fn masks(fixture: &mut Fixture) -> Vec<String> {
    let rows = screen(&mut fixture.view);
    let message = usize::from(
        rows[rows.len() - 2].starts_with(' ') && rows[rows.len() - 2].trim().starts_with("walking"),
    );
    let first = rows.len() - 1 - message - fixture.list().len();
    (first..rows.len() - 1 - message)
        .map(|y| {
            let mask: String = (0..40u16)
                .map(|x| {
                    let style = fixture
                        .view
                        .front_end()
                        .style_at(x, u16::try_from(y).unwrap())
                        .unwrap();
                    if style.reverse { 'R' } else { '.' }
                })
                .collect();
            format!("{mask}|{}", rows[y].trim_end())
        })
        .collect()
}

#[test]
fn the_matched_cells_are_set_apart_and_the_selected_row_is_reversed() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    insert(&mut fixture.view, "arch");
    let rows = masks(&mut fixture);
    assert_eq!(rows.len(), 1);
    // The selected row is reversed, the matched cells the other way round.
    let mask = rows[0].split('|').next().unwrap();
    let text = rows[0].split('|').nth(1).unwrap();
    let at = text.find("docs/architecture.md").unwrap();
    let matched = [at + 5, at + 6, at + 7, at + 8];
    for (x, c) in mask.chars().enumerate() {
        let want = if matched.contains(&x) { '.' } else { 'R' };
        assert_eq!(c, want, "column {x} of {rows:?}");
    }
    insta::assert_snapshot!("finder_arch_selected", rows.join("\n"));
}

#[test]
fn in_a_row_that_is_not_selected_only_the_matched_cells_are_reversed() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    insert(&mut fixture.view, "ma");
    let rows = masks(&mut fixture);
    assert!(rows.len() >= 2, "{rows:?}");
    let all = ok(
        &mut fixture.view,
        "search.files",
        json!({"pattern": "ma", "path": fixture.root}),
    );
    let second = &all["matches"][1];
    let positions: Vec<usize> = second["positions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| usize::try_from(p.as_u64().unwrap()).unwrap())
        .collect();
    let mask = rows[1].split('|').next().unwrap();
    let text = rows[1].split('|').nth(1).unwrap();
    let at = text.find(second["path"].as_str().unwrap()).unwrap();
    for (x, c) in mask.chars().enumerate() {
        let want = if positions.iter().any(|p| at + p == x) {
            'R'
        } else {
            '.'
        };
        assert_eq!(c, want, "column {x} of {rows:?}");
    }
}

#[test]
fn a_control_character_in_a_path_is_drawn_replaced_with_the_positions_aligned() {
    let mut files = three();
    files.push(("odd\u{7}name.md".to_owned(), "# x\n".to_owned()));
    let (mut fixture, _tmp) = viewing_files(&files);
    fixture.open_finder();
    insert(&mut fixture.view, "oddn");
    let rows = masks(&mut fixture);
    assert_eq!(rows.len(), 1, "{rows:?}");
    let text = rows[0].split('|').nth(1).unwrap();
    assert!(text.contains("odd\u{FFFD}name.md"), "{text:?}");
    assert!(!text.contains('\u{7}'));
    let mask = rows[0].split('|').next().unwrap();
    let at = text.find("odd").unwrap();
    // `o`, `d`, `d` and `n` are matched: the selected row's cells there
    // are not reversed, the replaced character's is.
    for (offset, want) in [(0, '.'), (1, '.'), (2, '.'), (3, 'R'), (4, '.'), (5, 'R')] {
        assert_eq!(
            mask.chars().nth(at + offset).unwrap(),
            want,
            "offset {offset} of {rows:?}"
        );
    }
}

// Selecting and accepting.

#[test]
fn select_next_then_accept_opens_the_second_and_pushes_history() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    let ranked = fixture.ranked("");
    let before = history_len(&mut fixture.view);
    ok(
        &mut fixture.view,
        "prompt.edit",
        json!({"action": "select", "direction": "next"}),
    );
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(current(&mut fixture.view), fixture.absolute(&ranked[1]));
    assert_eq!(history_len(&mut fixture.view), before + 1);
    let shown = screen(&mut fixture.view);
    assert!(
        shown.iter().all(|row| !row.contains("walking")),
        "{shown:?}"
    );
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.not_open", "{error}");
}

#[test]
fn select_stops_at_the_last_row_and_at_the_first() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    let ranked = fixture.ranked("");
    for _ in 0..5 {
        select(&mut fixture.view, "next").unwrap();
    }
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(
        current(&mut fixture.view),
        fixture.absolute(ranked.last().unwrap())
    );
    fixture.open_finder();
    select(&mut fixture.view, "prev").unwrap();
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(current(&mut fixture.view), fixture.absolute(&ranked[0]));
}

#[test]
fn select_in_the_command_prompt_is_no_list() {
    let (mut fixture, _tmp) = viewing();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "command"}));
    let error = select(&mut fixture.view, "next").unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.no_list", "{error}");
    assert_eq!(error["code"], 1002, "{error}");
}

#[test]
fn editing_selects_the_first_again() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    select(&mut fixture.view, "next").unwrap();
    insert(&mut fixture.view, "m");
    let ranked = fixture.ranked("m");
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(current(&mut fixture.view), fixture.absolute(&ranked[0]));
}

// Abort and the empty list.

#[test]
fn abort_leaves_the_document_and_the_view_as_they_were() {
    let (mut fixture, _tmp) = viewing();
    let doc = ok(&mut fixture.view, "doc.info", json!({}));
    let view = ok(&mut fixture.view, "view.info", json!({}));
    let history = history_len(&mut fixture.view);
    fixture.open_finder();
    select(&mut fixture.view, "next").unwrap();
    ok(&mut fixture.view, "prompt.abort", json!({}));
    assert_eq!(ok(&mut fixture.view, "doc.info", json!({})), doc);
    assert_eq!(ok(&mut fixture.view, "view.info", json!({})), view);
    assert_eq!(history_len(&mut fixture.view), history);
    let error = dispatch(&mut fixture.view, "prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["data"]["kind"], "prompt.not_open", "{error}");
}

#[test]
fn accepting_a_line_that_matches_nothing_keeps_the_prompt_open() {
    let (mut fixture, _tmp) = viewing();
    fixture.open_finder();
    let doc = ok(&mut fixture.view, "doc.info", json!({}));
    insert(&mut fixture.view, "zzzzq");
    assert!(fixture.list().is_empty());
    let _ = dispatch(&mut fixture.view, "prompt.accept", json!({}));
    let rows = screen(&mut fixture.view);
    assert!(
        rows.iter().any(|row| row.contains("no file matches")),
        "{rows:?}"
    );
    assert_eq!(ok(&mut fixture.view, "doc.info", json!({})), doc);
    // The prompt is still open: it takes another edit and then aborts.
    insert(&mut fixture.view, "x");
    ok(&mut fixture.view, "prompt.abort", json!({}));
}

// A walk that is not done.

#[test]
fn the_list_grows_while_the_walk_runs_without_a_key() {
    let files: Vec<(String, String)> = (0..1500)
        .map(|n| (format!("many/file{n:04}.md"), "x\n".to_owned()))
        .chain(three())
        .collect();
    let (mut fixture, _tmp) = viewing_files(&files);
    ok(&mut fixture.view, "prompt.open", json!({"kind": "files"}));
    let mut seen = 0;
    // It looks before it turns: a walk that has ended sends no more,
    // and a turn would wait for ever.
    loop {
        while let Ok(event) = fixture.progressed.try_recv() {
            seen += 1;
            let reported = event.data["progress"]["files"].as_u64().unwrap_or(0);
            ok(&mut fixture.view, "view.info", json!({}));
            let rows = screen(&mut fixture.view);
            assert!(
                !fixture.list().is_empty(),
                "no list after progress of {reported}: {rows:?}"
            );
            let walking = rows
                .iter()
                .find_map(|row| row.trim().strip_prefix("walking: "))
                .map(|rest| rest.trim_end_matches(" files").parse::<u64>().unwrap());
            if let Some(walking) = walking {
                assert!(walking >= reported, "{walking} < {reported}");
                assert!(walking > 0);
            }
        }
        if fixture.finished.try_recv().is_ok() {
            break;
        }
        fixture.view.turn().unwrap();
    }
    assert!(seen >= 3, "progress events: {seen}");
    ok(&mut fixture.view, "view.info", json!({}));
    let rows = screen(&mut fixture.view);
    assert!(rows.iter().all(|row| !row.contains("walking")), "{rows:?}");
}

/// A turn in which the walk reported nothing new, and the screen of
/// it; `None` while the walk keeps reporting.
///
/// The walk's events are published, and taken by the finder, inside the
/// turns that dispatch commands, so none is in flight between turns.
/// What is queued for this thread has been taken, and may have replaced
/// the refusal with the walk's words: so the events are dropped first,
/// and the refusal is said again after that. Then the words on the
/// screen can only be replaced by an event this thread sees.
fn quiet_turn(fixture: &mut Fixture) -> Option<Vec<String>> {
    for _ in 0..200 {
        while fixture.progressed.try_recv().is_ok() {}
        let _ = dispatch(&mut fixture.view, "prompt.accept", json!({}));
        let rows = screen(&mut fixture.view);
        if fixture.progressed.try_recv().is_err() && fixture.finished.try_recv().is_err() {
            return Some(rows);
        }
    }
    None
}

/// A project of `many` files besides the three.
fn many_files(many: usize) -> (tempfile::TempDir, PathBuf) {
    let files: Vec<(String, String)> = (0..many)
        .map(|n| (format!("many/file{n:04}.md"), "x\n".to_owned()))
        .chain(three())
        .collect();
    project(&files)
}

/// A viewer on `root` whose finder has refused an accept of a line
/// that matches nothing, while the walk runs.
fn refused_while_walking(root: &Path) -> Fixture {
    let mut fixture = viewing_root(root.to_path_buf(), SIZE);
    ok(&mut fixture.view, "prompt.open", json!({"kind": "files"}));
    insert(&mut fixture.view, "zzzzq");
    // A long list is scored by a job, and the finder keeps the list it
    // had until the job is done: an accept before that follows a row of
    // the old list. Turn until the list is the empty one of `zzzzq`.
    while !fixture.list().is_empty() {
        fixture.view.turn().unwrap();
    }
    let refused = dispatch(&mut fixture.view, "prompt.accept", json!({}));
    assert!(refused.is_err(), "nothing matches: {refused:?}");
    fixture
}

#[test]
fn a_refused_accept_keeps_its_message_while_the_walk_makes_no_progress() {
    let (_tmp, root) = many_files(1500);
    let mut fixture = refused_while_walking(&root);
    if let Some(rows) = quiet_turn(&mut fixture) {
        assert!(
            rows.iter().any(|row| row.contains("no file matches")),
            "{rows:?}"
        );
    }
}

#[test]
fn a_walk_event_published_while_the_accept_is_refused_is_not_a_quiet_turn() {
    let (_tmp, root) = many_files(5000);
    for _ in 0..20 {
        let mut fixture = refused_while_walking(&root);
        // Say the refusal again until the walk is over. When the walk
        // reports within that very dispatch, the finder has taken the
        // event and its words are on the status line, replacing the
        // refusal's: a quiet turn after that must say the refusal again.
        for _ in 0..2000 {
            while fixture.progressed.try_recv().is_ok() {}
            let _ = dispatch(&mut fixture.view, "prompt.accept", json!({}));
            if fixture.finished.try_recv().is_ok() {
                break;
            }
            if fixture.progressed.try_recv().is_ok()
                && let Some(rows) = quiet_turn(&mut fixture)
            {
                assert!(
                    rows.iter().any(|row| row.contains("no file matches")),
                    "the quiet turn kept the walk's words: {rows:?}"
                );
            }
        }
    }
}

#[test]
fn a_failed_open_leaves_the_command_prompt_as_it_was() {
    let mut registry = pathlamp_core::command::Registry::new();
    pathlamp_tui::register(&mut registry).unwrap();
    registry
        .register(
            pathlamp_core::command::CommandSpec::new(
                "search.files",
                pathlamp_core::command::Layer::Primitive,
                pathlamp_core::command::Stability::Unstable,
                "Refuses: the root does not exist.",
            ),
            |_: Value| -> Result<Value, pathlamp_core::command::Error> {
                Err(pathlamp_core::command::Error::not_found(
                    "search.root_not_found",
                    "cannot search `/nowhere`: No such file or directory",
                ))
            },
        )
        .unwrap();
    registry
        .state_mut::<pathlamp_tui::ViewState>()
        .unwrap()
        .attach(Size {
            width: 60,
            height: 6,
        });
    registry
        .dispatch("prompt.open", json!({"kind": "command"}))
        .unwrap();
    registry
        .dispatch("prompt.edit", json!({"action": "insert", "text": "goto"}))
        .unwrap();
    let refused = registry
        .dispatch("prompt.open", json!({"kind": "files"}))
        .unwrap_err();
    assert_eq!(refused.kind(), "search.root_not_found");
    let rows: Vec<String> = serde_json::from_value(
        registry.dispatch("view.render", json!({})).unwrap()["lines"].clone(),
    )
    .unwrap();
    assert_eq!(rows.last().unwrap().trim(), ":goto", "{rows:#?}");
    let no_list = registry
        .dispatch(
            "prompt.edit",
            json!({"action": "select", "direction": "next"}),
        )
        .unwrap_err();
    assert_eq!(no_list.kind(), "prompt.no_list", "still a command prompt");
}

/// Registers a command that answers `answer` whatever it is asked.
fn answering(registry: &mut Registry, name: &'static str, answer: Value) {
    let spec = CommandSpec::new(name, Layer::Primitive, Stability::Unstable, "A stub.");
    registry
        .register(spec, move |_: Value| Ok::<_, Error>(answer.clone()))
        .unwrap();
}

/// A finder whose walk has listed `paths` and never ends: nothing runs
/// it, and nothing tells of it again.
fn walking_for_ever(paths: &[&str]) -> Registry {
    let mut registry = Registry::new();
    pathlamp_tui::register(&mut registry).unwrap();
    let matches: Vec<Value> = paths
        .iter()
        .map(|path| json!({"path": path, "positions": []}))
        .collect();
    let found = json!({
        "matches": matches, "root": "/nowhere", "files": 3, "complete": false, "job": "walk",
    });
    answering(&mut registry, "search.files", found);
    answering(&mut registry, "doc.list", json!({"documents": []}));
    answering(&mut registry, "nav.goto", json!({}));
    registry.state_mut::<ViewState>().unwrap().attach(Size {
        width: 60,
        height: 12,
    });
    registry
        .dispatch("prompt.open", json!({"kind": "files"}))
        .unwrap();
    assert!(drawn(&mut registry).contains("walking: 3 files"));
    registry
}

fn drawn(registry: &mut Registry) -> String {
    registry.dispatch("view.render", json!({})).unwrap()["lines"].to_string()
}

#[test]
fn closing_the_finder_before_its_walk_has_ended_takes_the_walks_words_back() {
    for close in ["prompt.abort", "prompt.accept"] {
        let mut registry = walking_for_ever(&["src/main.rs"]);
        registry.dispatch(close, json!({})).unwrap();
        let shown = drawn(&mut registry);
        assert!(!shown.contains("walking:"), "{close}: {shown}");
    }
}

#[test]
fn a_prompt_opened_over_a_walking_finder_takes_the_words_back_when_its_line_has_run() {
    let mut registry = walking_for_ever(&[]);
    registry
        .dispatch("prompt.open", json!({"kind": "command"}))
        .unwrap();
    registry
        .dispatch(
            "prompt.edit",
            json!({"action": "insert", "text": "doc.list"}),
        )
        .unwrap();
    registry.dispatch("prompt.accept", json!({})).unwrap();
    let shown = drawn(&mut registry);
    assert!(!shown.contains("walking:"), "{shown}");
}

#[test]
fn closing_the_finder_leaves_a_refusals_message() {
    let mut registry = walking_for_ever(&[]);
    registry.dispatch("prompt.accept", json!({})).unwrap_err();
    registry.dispatch("prompt.abort", json!({})).unwrap();
    let shown = drawn(&mut registry);
    assert!(shown.contains("no file matches"), "{shown}");
}

#[test]
fn a_list_scored_by_a_job_shows_its_result_once_the_job_is_done() {
    // More paths than `search.files` scores on the loop: the answer to
    // each question is then a job's handle, and the finder keeps the
    // list it has until the job has finished.
    let files: Vec<(String, String)> = (0..2600)
        .map(|n| (format!("many/file{n:04}.md"), "x\n".to_owned()))
        .chain(three())
        .collect();
    let (mut fixture, _tmp) = viewing_files(&files);
    fixture.open_finder();
    insert(&mut fixture.view, "arch");
    while fixture.list() != ["docs/architecture.md"] {
        fixture.view.turn().unwrap();
    }
    ok(&mut fixture.view, "prompt.accept", json!({}));
    assert_eq!(
        current(&mut fixture.view),
        fixture.absolute("docs/architecture.md")
    );
}

// Keys.

fn feed(view: &mut EventLoop, keys: &str) -> Vec<String> {
    let result = ok(view, "keys.feed", json!({"keys": keys}));
    result["dispatched"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| d["command"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn g_f_opens_the_finder_and_up_and_down_select() {
    let (mut fixture, _tmp) = viewing();
    assert_eq!(feed(&mut fixture.view, "g f"), ["prompt.open kind=files"]);
    fixture.wait_finished();
    assert_eq!(
        feed(&mut fixture.view, "down"),
        ["prompt.edit action=select direction=next"]
    );
    assert_eq!(
        feed(&mut fixture.view, "up"),
        ["prompt.edit action=select direction=prev"]
    );
    assert_eq!(feed(&mut fixture.view, "esc"), ["prompt.abort"]);
}

#[test]
fn up_in_the_command_prompt_still_recalls_history() {
    let (mut fixture, _tmp) = viewing();
    feed(&mut fixture.view, ":");
    assert_eq!(
        feed(&mut fixture.view, "up"),
        ["prompt.edit action=history direction=back"]
    );
}

#[test]
fn keys_lint_is_clean() {
    let (mut fixture, _tmp) = viewing();
    assert_eq!(
        ok(&mut fixture.view, "keys.lint", json!({}))["errors"],
        json!([])
    );
}

// The rows of the list, the words of the walk, and the origin.

/// `count` markdown files in `many/`, besides the three of every
/// project.
fn crowd(count: usize) -> Vec<(String, String)> {
    (0..count)
        .map(|n| (format!("many/file{n:02}.md"), "x\n".to_owned()))
        .chain(three())
        .collect()
}

#[test]
fn the_list_has_at_most_a_third_of_the_screen_rows() {
    let (mut fixture, _tmp) = viewing_files(&crowd(12));
    fixture.open_finder();
    let shown = fixture.list().len();
    assert!((1..=4).contains(&shown), "12 rows: a third of them at most");
}

#[test]
fn the_list_of_a_tall_screen_has_more_rows_up_to_ten() {
    let tall = Size {
        width: 60,
        height: 30,
    };
    let (mut fixture, _tmp) = viewing_sized(&crowd(14), tall);
    fixture.open_finder();
    // The walk is done: the question of the typed line is the one that
    // sets the limit.
    insert(&mut fixture.view, "file");
    let shown = fixture.list().len();
    assert!(
        (5..=10).contains(&shown),
        "30 rows: more than 4, at most 10"
    );
}

#[test]
fn a_walk_that_is_not_done_is_told_on_the_row_above_the_prompt() {
    let files: Vec<(String, String)> = (0..4000)
        .map(|n| (format!("many/file{n:04}.md"), "x\n".to_owned()))
        .chain(three())
        .collect();
    let (mut fixture, _tmp) = viewing_files(&files);
    ok(&mut fixture.view, "prompt.open", json!({"kind": "files"}));
    let rows = screen(&mut fixture.view);
    let done = fixture.finished.try_recv().is_ok();
    assert!(
        done || rows.iter().any(|row| row.trim().starts_with("walking: ")),
        "{rows:?}"
    );
}

/// A long document of `fn main` lines, with `needle` on line 20.
fn tall_main() -> Vec<(String, String)> {
    let text: String = (1..=40)
        .map(|n| {
            if n == 20 {
                "needle\n".to_owned()
            } else {
                format!("line {n}\n")
            }
        })
        .collect();
    let mut files = three();
    files.retain(|(f, _)| f != "src/main.rs");
    files.push(("src/main.rs".to_owned(), text));
    files
}

#[test]
fn opening_a_finder_over_the_search_prompt_ends_the_search_and_gives_the_view_back() {
    let (mut fixture, _tmp) = viewing_files(&tall_main());
    let start = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
    ok(&mut fixture.view, "prompt.open", json!({"kind": "search"}));
    insert(&mut fixture.view, "needle");
    let moved = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
    assert_ne!(moved, start, "the search moved the view");
    ok(&mut fixture.view, "prompt.open", json!({"kind": "files"}));
    let opened = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
    assert_eq!(opened, start, "the search was aborted");
}

#[test]
fn a_path_as_wide_as_the_row_allows_is_drawn_whole_and_a_wider_one_is_cut_with_dots() {
    // The room of a row is the width less a cell at each side: 58.
    let whole = format!("dir/{}.md", "a".repeat(51));
    let wider = format!("dir/{}.md", "b".repeat(53));
    assert_eq!((whole.len(), wider.len()), (58, 60));
    let mut files = three();
    files.push((whole.clone(), "x\n".to_owned()));
    files.push((wider.clone(), "x\n".to_owned()));
    let (mut fixture, _tmp) = viewing_files(&files);
    fixture.open_finder();
    insert(&mut fixture.view, "dir/");
    let rows: Vec<String> = screen(&mut fixture.view)
        .iter()
        .filter(|row| row.starts_with(" dir/"))
        .cloned()
        .collect();
    let cut = format!(" {}\u{2026}", &wider[..57]);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.contains(&format!(" {whole}")), "{rows:?}");
    assert!(rows.contains(&cut), "{rows:?}");
}

#[test]
fn aborting_a_finder_opened_over_a_search_puts_the_view_where_the_search_began() {
    for kind in ["files", "headings"] {
        let (mut fixture, _tmp) = viewing_files(&tall_main());
        let start = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
        ok(&mut fixture.view, "prompt.open", json!({"kind": "search"}));
        insert(&mut fixture.view, "needle");
        let moved = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
        assert_ne!(moved, start, "the search moved the view");
        ok(&mut fixture.view, "prompt.open", json!({"kind": kind}));
        ok(&mut fixture.view, "prompt.abort", json!({}));
        let after = ok(&mut fixture.view, "view.info", json!({}))["top"].clone();
        assert_eq!(after, start, "kind={kind}");
    }
}

#[test]
fn the_list_draws_as_many_rows_as_the_rule_gives_for_the_screen() {
    for (height, rows) in [(3, 1), (12, 4), (30, 10), (60, 10)] {
        let size = Size { width: 60, height };
        let (mut fixture, _tmp) = viewing_sized(&crowd(20), size);
        fixture.open_finder();
        insert(&mut fixture.view, "file");
        let drawn = screen(&mut fixture.view)
            .iter()
            .filter(|row| row.trim().starts_with("many/file"))
            .count();
        assert_eq!(drawn, rows, "height {height}");
    }
}
