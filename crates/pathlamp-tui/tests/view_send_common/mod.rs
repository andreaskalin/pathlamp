//! Shared by the tests of `view.send` and of the key `S` that runs it
//! (release 5, send-key).
//!
//! `zellij`, `tmux`, `wezterm`, `kitten` and `declared` are stubs that
//! record every call, its arguments and its input. Each test runs again
//! in a process of its own whose environment is made from nothing, with
//! the stubs' directory as the whole of `PATH`: no multiplexer or
//! terminal of the machine can be reached. The viewer's own panes are
//! zellij's `terminal_3` and tmux's `%1`.
#![allow(dead_code)]

use std::cell::RefCell;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_core::command::{CommandSpec, Layer, RegisterError, Registry, Stability};
use pathlamp_core::config_files::{ConfigSpec, load};
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::mouse_select_common::*;

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_VIEW_SEND";

const TIMEOUT: Duration = Duration::from_secs(20);

const SIZE: Size = Size {
    width: 200,
    height: 30,
};

/// Longer than the second within which a call of `view.send`, or an
/// Enter after a delivery, is dropped. A sleep is never shorter.
pub const APART: Duration = Duration::from_millis(1200);

/// A gap that may have been a second as the viewer saw it, so that what
/// follows it may rightly not be dropped. It only ever excuses.
pub const LATE: Duration = Duration::from_millis(950);

/// The first pause of a key held down, longer than half a second.
pub const FIRST_REPEAT: Duration = Duration::from_millis(600);

/// The pause between the repeats of a key held down.
pub const REPEAT: Duration = Duration::from_millis(33);

/// How long a key is held down.
pub const HELD: Duration = Duration::from_secs(3);

/// The multiplexers the viewer runs in.
#[derive(Clone, Copy)]
pub enum Mux {
    Zellij,
    Tmux,
    Neither,
}

/// Runs `body`, the test `name`, in a process of its own with nothing
/// in its environment but what is set here.
pub fn isolated_in(mux: Mux, name: &str, body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-vs-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    for sub in ["bin", "calls", ".git"] {
        fs::create_dir(dir.join(sub)).unwrap();
    }
    Scratch { dir: dir.clone() }.stubs();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &dir)
        .env("HOME", &dir)
        .env("PATH", dir.join("bin"))
        .current_dir(&dir);
    match mux {
        Mux::Zellij => {
            command.env("ZELLIJ", "0").env("ZELLIJ_PANE_ID", "3");
        }
        Mux::Tmux => {
            command.env("TMUX", "stub").env("TMUX_PANE", "%1");
        }
        Mux::Neither => {}
    }
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{stderr}"
    );
}

pub fn isolated(name: &str, body: impl FnOnce(Scratch)) {
    isolated_in(Mux::Zellij, name, body);
}

/// One call a stub saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub argv: Vec<String>,
    pub input: String,
}

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

/// The call that pastes `text` into the zellij pane `pane`.
pub fn paste(pane: &str, text: &str) -> Seen {
    Seen {
        argv: words(&["zellij", "action", "paste", "--pane-id", pane, "--", text]),
        input: String::new(),
    }
}

/// The call of `wezterm` that gets `text`.
pub fn wezterm_paste(pane: &str, text: &str) -> Seen {
    Seen {
        argv: words(&["wezterm", "cli", "send-text", "--pane-id", pane]),
        input: text.to_owned(),
    }
}

/// What the shipped `refactor` template makes of `selection`, which
/// begins on `line` of `doc.txt`: one blank line before the place.
pub fn refactor(selection: &str, line: usize) -> String {
    let selection = selection.strip_suffix('\n').unwrap_or(selection);
    format!("Refactor this code:\n\n{selection}\n\ndoc.txt:{line}")
}

/// A terminal pane as zellij lists it.
pub fn pane(id: u64, command: &str, cwd: &str) -> Value {
    json!({
        "id": id, "is_plugin": false, "exited": false, "title": "t",
        "tab_name": "agents", "pane_command": command, "pane_cwd": cwd,
    })
}

/// Two agents, `terminal_2` first in the list, a shell and the viewer's
/// own pane.
pub fn panes() -> Vec<Value> {
    vec![
        pane(0, "/bin/bash", "/srv/tools"),
        pane(2, "claude --resume", "/srv/sub"),
        pane(3, "pathlamp", "/srv/own"),
        pane(4, "claude", "/srv/proj"),
    ]
}

pub struct Scratch {
    pub dir: PathBuf,
}

impl Scratch {
    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    /// The lines every stub starts with: the call is recorded, under a
    /// number that no other stub running now can take.
    fn record(&self, name: &str) -> String {
        format!(
            "#!/bin/sh\n\
             PATH=/usr/bin:/bin\n\
             d='{calls}'\n\
             n=$(ls \"$d\" | wc -l); n=$((n))\n\
             until (set -C; : > \"$d/$n.claim\") 2>/dev/null; do n=$((n+1)); done\n\
             mkdir \"$d/$n.tmp\"\n\
             for a in {name} \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
             cat > \"$d/$n.tmp/input\"\n\
             mv \"$d/$n.tmp\" \"$d/$n\"\n",
            calls = self.path("calls").display()
        )
    }

    fn write_stub(&self, name: &str, script: &str) {
        let path = self.path("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn stubs(&self) {
        // A list call waits while the file `hold` is there, at most some
        // 8 s.
        let before_list = format!(
            "i=0; while [ -e '{hold}' ] && [ $i -lt 400 ]; do sleep 0.02; i=$((i+1)); done\n",
            hold = self.path("hold").display(),
        );
        self.write_stub(
            "zellij",
            &format!(
                "{record}\
                 if [ \"$2\" = list-panes ]; then\n{before_list}cat '{panes}'; exit 0\nfi\n\
                 exit 0\n",
                record = self.record("zellij"),
                panes = self.path("panes.json").display(),
            ),
        );
        self.write_stub(
            "tmux",
            &format!(
                "{record}\
                 if [ \"$1\" = list-panes ]; then\n{before_list}\
                 m=${{4%%'#'*}}\n\
                 while IFS='|' read -r id cmd dir title; do\n\
                 printf '%s\\n' \"$m$id${{m}}0$m$cmd$m$dir$m$title${{m}}win$m\"\n\
                 done < '{panes}'\n\
                 exit 0\nfi\n\
                 exit 0\n",
                record = self.record("tmux"),
                panes = self.path("tmux-panes").display(),
            ),
        );
        for name in ["wezterm", "kitten", "declared"] {
            self.write_stub(name, &format!("{}exit 0\n", self.record(name)));
        }
        self.panes(&panes());
    }

    pub fn panes(&self, panes: &[Value]) {
        fs::write(self.path("panes.json"), json!(panes).to_string()).unwrap();
    }

    /// The panes tmux lists, each `(id, command, directory)`.
    pub fn tmux_panes(&self, panes: &[(&str, &str, &str)]) {
        let lines: String = panes
            .iter()
            .map(|(id, command, dir)| format!("{id}|{command}|{dir}|t\n"))
            .collect();
        fs::write(self.path("tmux-panes"), lines).unwrap();
    }

    /// Makes every list call wait until [`release`](Scratch::release).
    pub fn hold(&self) {
        fs::write(self.path("hold"), "").unwrap();
    }

    pub fn release(&self) {
        let _ = fs::remove_file(self.path("hold"));
    }

    pub fn calls(&self) -> Vec<Seen> {
        let mut numbered: Vec<(usize, PathBuf)> = fs::read_dir(self.path("calls"))
            .unwrap()
            .filter_map(|entry| {
                let entry = entry.unwrap();
                let n = entry.file_name().to_str()?.parse().ok()?;
                Some((n, entry.path()))
            })
            .collect();
        numbered.sort();
        numbered
            .into_iter()
            .map(|(_, dir)| Seen {
                argv: fs::read_to_string(dir.join("args"))
                    .unwrap()
                    .split_terminator('\0')
                    .map(str::to_owned)
                    .collect(),
                input: fs::read_to_string(dir.join("input")).unwrap(),
            })
            .collect()
    }

    /// The calls that were not a pane list: what reached a pane or a
    /// declared command.
    pub fn sent(&self) -> Vec<Seen> {
        self.calls()
            .into_iter()
            .filter(|seen| !seen.argv.iter().any(|a| a == "list-panes"))
            .collect()
    }

    pub fn clear_calls(&self) {
        fs::remove_dir_all(self.path("calls")).unwrap();
        fs::create_dir(self.path("calls")).unwrap();
    }

    /// A viewer on `text` saved as `name`, in `profile`, with `config`
    /// as the user's configuration file.
    pub fn viewer_on(&self, name: &str, text: &str, profile: &str, config: &str) -> Viewer {
        COPIED.with(|copied| copied.borrow_mut().clear());
        fs::write(self.path("config.toml"), config).unwrap();
        let document = self.path(name);
        fs::write(&document, text).unwrap();
        let mut session = Session::with_config(
            &[pathlamp_tui::register, stand_in_clip_copy],
            load(ConfigSpec {
                file: Some(self.path("config.toml")),
                ..ConfigSpec::default()
            }),
        );
        session.set_cache_dir(None);
        session
            .state_mut::<SendEnv>()
            .unwrap()
            .install(Box::new(|name| std::env::var_os(name)));
        assert_eq!(session.config_issues(), []);
        no_watch::unwatched(&mut session);
        let mut view = EventLoop::new(session, Client::new_virtual(caps(true)), SIZE);
        view.open(document.to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.draw().unwrap();
        let mut viewer = Viewer {
            view,
            document: document.display().to_string(),
        };
        viewer.ok("keys.profile", json!({ "name": profile }));
        viewer
    }

    /// A viewer in the vi profile on `doc.txt`, holding [`TEXT`].
    ///
    /// [`TEXT`]: crate::prompt_keeps_selection_common::TEXT
    pub fn viewer(&self) -> Viewer {
        self.viewer_with("vi", "")
    }

    pub fn viewer_with(&self, profile: &str, config: &str) -> Viewer {
        self.viewer_on(
            "doc.txt",
            crate::prompt_keeps_selection_common::TEXT,
            profile,
            config,
        )
    }
}

thread_local! {
    static COPIED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

#[derive(Deserialize, JsonSchema)]
struct CopyParams {
    text: String,
    #[serde(default)]
    #[allow(dead_code)]
    truncate: bool,
}

#[derive(Serialize, JsonSchema)]
struct Copied {
    bytes: usize,
    truncated: bool,
}

/// A stand-in for `clip.copy`, so that an Enter that copies is seen.
fn stand_in_clip_copy(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register(
        CommandSpec::new(
            "clip.copy",
            Layer::Primitive,
            Stability::Unstable,
            "Test stand-in: records the text.",
        ),
        |params: CopyParams| {
            COPIED.with(|copied| copied.borrow_mut().push(params.text.clone()));
            Ok(Copied {
                bytes: params.text.len(),
                truncated: false,
            })
        },
    )
}

/// What `clip.copy` was handed since the viewer was made.
pub fn copied() -> Vec<String> {
    COPIED.with(|copied| copied.borrow().clone())
}

/// What `view.send` answers when it has no job to tell of.
pub fn is_nothing(result: &Value) -> bool {
    result.is_null() || *result == json!({})
}

pub struct Viewer {
    pub view: EventLoop,
    pub document: String,
}

impl Viewer {
    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = std::sync::mpsc::channel();
        self.view
            .sender()
            .send(Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            })
            .unwrap();
        loop {
            self.view.turn().unwrap();
            if let Ok(result) = answer.try_recv() {
                return result.map_err(|error| serde_json::to_value(error).unwrap());
            }
        }
    }

    pub fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params)
            .unwrap_or_else(|e| panic!("{method}: {e}"))
    }

    pub fn send(&mut self) -> Value {
        self.ok("view.send", json!({}))
    }

    pub fn screen(&mut self) -> Vec<String> {
        let lines = self.ok("view.render", json!({}));
        serde_json::from_value(lines["lines"].clone()).unwrap()
    }

    pub fn all(&mut self) -> String {
        self.screen().join("\n")
    }

    /// The last row: the prompt's while one is open, else the status
    /// line.
    pub fn last(&mut self) -> String {
        self.screen().pop().unwrap()
    }

    /// A key as the terminal delivers it, handled when this returns.
    pub fn key(&mut self, notation: &str) {
        self.view
            .sender()
            .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
            .unwrap();
        self.view.turn().unwrap();
        self.ok("view.info", json!({}));
    }

    pub fn keys(&mut self, keys: &str) {
        for notation in keys.split(' ') {
            self.key(notation);
        }
    }

    /// Holds `notation` down: a press, another after [`FIRST_REPEAT`],
    /// then one every [`REPEAT`] until [`HELD`] has passed. `meanwhile`
    /// is told the time since the first press before each repeat.
    /// Returns how many gaps were [`LATE`]: that many presses may
    /// rightly not have been dropped.
    pub fn hold_key(
        &mut self,
        notation: &str,
        meanwhile: impl FnMut(&mut Viewer, Duration),
    ) -> usize {
        self.hold_key_down_since(Instant::now(), notation, meanwhile)
    }

    /// [`Self::hold_key`] of a key that is down already, last pressed at
    /// `pressed`: the gap from then to the first press here counts too.
    pub fn hold_key_down_since(
        &mut self,
        pressed: Instant,
        notation: &str,
        mut meanwhile: impl FnMut(&mut Viewer, Duration),
    ) -> usize {
        let first = Instant::now();
        self.key(notation);
        let mut late = usize::from(pressed.elapsed() >= LATE);
        let mut before = first;
        std::thread::sleep(FIRST_REPEAT);
        while first.elapsed() < HELD {
            meanwhile(self, first.elapsed());
            let start = Instant::now();
            self.key(notation);
            if before.elapsed() >= LATE {
                late += 1;
            }
            before = start;
            std::thread::sleep(REPEAT);
        }
        late
    }

    /// Turns the loop, never blocking, until `done` holds.
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&mut Viewer) -> bool) {
        let give_up = Instant::now() + TIMEOUT;
        while !done(self) {
            assert!(
                Instant::now() < give_up,
                "timed out waiting for {what}:\n{}",
                self.all()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    pub fn wait(&mut self, what: &str) {
        self.until(what, |v| v.all().contains(what));
    }

    /// Turns the loop for a while, for what should not come to come.
    pub fn settle(&mut self) {
        let end = Instant::now() + Duration::from_millis(400);
        while Instant::now() < end {
            self.ok("view.info", json!({}));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Whether the list of panes is open, told by what its line starts
    /// with.
    pub fn list_is_open(&mut self) -> bool {
        self.last().trim_start().starts_with("send to:")
    }

    /// Waits for the list of panes and its rows, which are then drawn.
    pub fn listed(&mut self) {
        self.until("the list of panes", |v| {
            let all = v.all();
            v.list_is_open() && all.contains("/srv/") && !all.contains("listing panes")
        });
    }

    /// The rows of the list of panes: each names a directory of
    /// [`panes`].
    pub fn rows(&mut self) -> usize {
        let mut screen = self.screen();
        screen.pop();
        screen.iter().filter(|row| row.contains("/srv/")).count()
    }

    /// The row of the list that is drawn as the selected one.
    pub fn selected(&mut self) -> Option<String> {
        let mut screen = self.screen();
        screen.pop();
        screen.into_iter().enumerate().find_map(|(y, row)| {
            let y = u16::try_from(y).ok()?;
            let style = self.view.front_end().style_at(0, y)?;
            (row.contains("/srv/") && style.reverse).then_some(row)
        })
    }

    pub fn insert(&mut self, text: &str) {
        self.ok("prompt.edit", json!({"action": "insert", "text": text}));
    }

    /// Pairs with `pane` of `tool` by hand, and forgets the calls made.
    pub fn pair(&mut self, s: &Scratch, tool: &str, pane: &str) {
        self.ok("user.send_pane", json!({"tool": tool, "pane": pane}));
        self.until("the pairing", |v| v.paired(tool) == pane);
        self.settle();
        s.clear_calls();
    }

    pub fn paired(&mut self, tool: &str) -> Value {
        self.ok("user.send_pane", json!({"tool": tool}))["pane"].clone()
    }

    pub fn set_selection(&mut self, start: usize, end: usize) {
        self.ok(
            "sel.set",
            json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
        );
    }

    /// Selects the first two lines of [`TEXT`], both whole.
    ///
    /// [`TEXT`]: crate::prompt_keeps_selection_common::TEXT
    pub fn select(&mut self) {
        self.set_selection(0, 20);
    }

    /// Waits for `count` calls that are no pane list, and then a while
    /// for more, and returns them.
    pub fn sent(&mut self, s: &Scratch, count: usize) -> Vec<Seen> {
        self.until("what is sent", |_| s.sent().len() >= count);
        self.settle();
        s.sent()
    }
}
