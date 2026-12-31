//! The list of panes one picks from, on the virtual client:
//! `prompt.open kind=panes` with a selection, the rows beneath the
//! prompt, what is typed, and what Enter and Escape do.
//!
//! `zellij` and `tmux` are stubs that record every call, its arguments
//! and its input. Each test runs again in a process of its own whose
//! environment is made from nothing, with the stubs' directory as the
//! whole of `PATH`: no multiplexer of the machine can be reached. The
//! viewer's own panes are zellij's `terminal_3` and tmux's `%1`.

#![cfg(unix)]

mod no_watch;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use pathlamp_core::runtime::{Mouse, MouseButton};
use pathlamp_core::{SendEnv, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::{Caps, Overrides, detect};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_PANE_FINDER";

const SIZE: Size = Size {
    width: 200,
    height: 30,
};

const TIMEOUT: Duration = Duration::from_secs(20);

/// The multiplexers the viewer runs in.
#[derive(Clone, Copy)]
enum Mux {
    Zellij,
    Tmux,
    Both,
    Neither,
}

/// Runs `body`, the test `name`, in a process of its own with nothing
/// in its environment but what is set here.
fn isolated_in(mux: Mux, name: &str, body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-tui-pf-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(dir.join("bin")).unwrap();
    fs::create_dir(dir.join("calls")).unwrap();
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &dir)
        .env("HOME", &dir)
        .env("PATH", dir.join("bin"))
        .current_dir(&dir);
    if matches!(mux, Mux::Zellij | Mux::Both) {
        command.env("ZELLIJ", "0").env("ZELLIJ_PANE_ID", "3");
    }
    if matches!(mux, Mux::Tmux | Mux::Both) {
        command.env("TMUX", "stub").env("TMUX_PANE", "%1");
    }
    let output = command.output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{stderr}"
    );
}

fn isolated(name: &str, body: impl FnOnce(Scratch)) {
    isolated_in(Mux::Zellij, name, body);
}

/// One call a stub saw.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Seen {
    argv: Vec<String>,
    input: String,
}

struct Scratch {
    dir: PathBuf,
}

/// A terminal pane as zellij lists it.
fn pane(id: u64, command: &str, cwd: &str, title: &str) -> Value {
    json!({
        "id": id, "is_plugin": false, "exited": false, "title": title,
        "tab_name": "agents", "pane_command": command, "pane_cwd": cwd,
    })
}

/// Panes that lie outside the viewer's root, so that no random part of
/// the scratch directory's name is in what is matched against.
fn outside() -> Vec<Value> {
    vec![
        pane(0, "/bin/bash", "/srv/tools", "shell"),
        pane(1, "/usr/bin/vim notes", "/srv/notes", "claude"),
        pane(3, "pathlamp", "/srv/own", "pathlamp"),
        pane(4, "claude", "/srv/proj", "Review zebra"),
    ]
}

/// [`outside`] with a second agent, `terminal_2`.
fn agents() -> Vec<Value> {
    let mut panes = outside();
    panes.push(pane(2, "claude --resume", "/srv/sub", "Orchestrator"));
    panes
}

impl Scratch {
    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn under(&self, name: &str) -> String {
        self.path(name).display().to_string()
    }

    /// A plugin and five panes besides the viewer's own: in the order
    /// of the list `terminal_2`, `4` (agents, the one under the root
    /// first), `0`, `5` (under the root) and `1`.
    fn five(&self) -> Vec<Value> {
        let root = self.dir.display().to_string();
        vec![
            json!({"id": 2, "is_plugin": true, "exited": false, "title": "tab-bar"}),
            pane(0, "/bin/bash", &root, "shell"),
            pane(1, "/usr/bin/vim notes", "/srv/notes", "claude"),
            pane(
                2,
                "claude --resume",
                &self.under("work/sub"),
                "Orchestrator",
            ),
            pane(3, "pathlamp", &root, "pathlamp"),
            pane(4, "claude", "/srv/proj", "Review"),
            pane(5, "/bin/sh", &self.under("work"), "zebra"),
        ]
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

    /// Makes the next list call, and that one only, wait until
    /// [`release_first`](Scratch::release_first).
    fn hold_first(&self) {
        fs::write(self.path("hold_first"), "").unwrap();
    }

    fn first_is_held(&self) -> bool {
        self.path("held_first").exists()
    }

    fn release_first(&self) {
        fs::remove_file(self.path("held_first")).unwrap();
    }

    /// What a stub does with its list call before it answers: waits
    /// while the file `hold` is there (at most some 8 s), and fails when
    /// `fail_list` is.
    fn before_list(&self) -> String {
        format!(
            "if mv '{first}' '{held}' 2>/dev/null; then\n\
             i=0; while [ -e '{held}' ] && [ $i -lt 400 ]; do sleep 0.02; i=$((i+1)); done\n\
             fi\n\
             i=0; while [ -e '{hold}' ] && [ $i -lt 400 ]; do sleep 0.02; i=$((i+1)); done\n\
             if [ -e '{fail}' ]; then echo 'no session' >&2; exit 1; fi\n",
            first = self.path("hold_first").display(),
            held = self.path("held_first").display(),
            hold = self.path("hold").display(),
            fail = self.path("fail_list").display(),
        )
    }

    fn write_stub(&self, name: &str, script: &str) {
        let path = self.path("bin").join(name);
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// The stub `zellij`, listing `panes`.
    fn zellij(&self, panes: &[Value]) {
        self.panes(panes);
        self.write_stub(
            "zellij",
            &format!(
                "{record}\
                 if [ \"$2\" = list-panes ]; then\n{before}cat '{panes}'; exit 0\nfi\n\
                 if [ -e '{fail}' ]; then echo boom >&2; exit 1; fi\n\
                 exit 0\n",
                record = self.record("zellij"),
                before = self.before_list(),
                panes = self.path("panes.json").display(),
                fail = self.path("fail_paste").display(),
            ),
        );
    }

    fn panes(&self, panes: &[Value]) {
        fs::write(self.path("panes.json"), json!(panes).to_string()).unwrap();
    }

    /// The stub `tmux`, listing `panes`, each `(id, command, directory,
    /// title)`.
    fn tmux(&self, panes: &[(&str, &str, &str, &str)]) {
        self.tmux_panes(panes);
        self.write_stub(
            "tmux",
            &format!(
                "{record}\
                 if [ \"$1\" = list-panes ]; then\n{before}\
                 m=${{4%%'#'*}}\n\
                 while IFS='|' read -r id cmd dir title; do\n\
                 printf '%s\\n' \"$m$id${{m}}0$m$cmd$m$dir$m$title${{m}}win$m\"\n\
                 done < '{panes}'\n\
                 exit 0\nfi\n\
                 exit 0\n",
                record = self.record("tmux"),
                before = self.before_list(),
                panes = self.path("tmux-panes").display(),
            ),
        );
    }

    fn tmux_panes(&self, panes: &[(&str, &str, &str, &str)]) {
        let lines: String = panes
            .iter()
            .map(|(id, command, dir, title)| format!("{id}|{command}|{dir}|{title}\n"))
            .collect();
        fs::write(self.path("tmux-panes"), lines).unwrap();
    }

    fn hold(&self) {
        fs::write(self.path("hold"), "").unwrap();
    }

    fn release(&self) {
        fs::remove_file(self.path("hold")).unwrap();
    }

    fn calls(&self) -> Vec<Seen> {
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

    /// The calls that were not a pane list: what reached a pane.
    fn sent(&self) -> Vec<Seen> {
        self.calls()
            .into_iter()
            .filter(|seen| !seen.argv.iter().any(|a| a == "list-panes"))
            .collect()
    }

    /// The argument lists of [`sent`](Scratch::sent).
    fn pasted(&self) -> Vec<Vec<String>> {
        self.sent().into_iter().map(|seen| seen.argv).collect()
    }

    fn clear_calls(&self) {
        fs::remove_dir_all(self.path("calls")).unwrap();
        fs::create_dir(self.path("calls")).unwrap();
    }

    fn document_text() -> String {
        (1..=60).map(|n| format!("line {n}\n\n")).collect()
    }

    /// A viewer on a document of sixty lines.
    fn viewer(&self) -> Viewer {
        self.viewer_with("")
    }

    fn viewer_with(&self, config: &str) -> Viewer {
        self.viewer_made(config, &|_| None)
    }

    /// A viewer whose terminal `NO_COLOR` is set for.
    fn viewer_without_colour(&self) -> Viewer {
        self.viewer_made("", &|name| (name == "NO_COLOR").then(|| "1".to_owned()))
    }

    fn viewer_made(&self, config: &str, env: &dyn Fn(&str) -> Option<String>) -> Viewer {
        use pathlamp_core::config_files::{ConfigSpec, load};

        fs::write(self.path("config.toml"), config).unwrap();
        let document = self.path("doc.md");
        fs::write(&document, Self::document_text()).unwrap();
        let mut session = Session::with_config(
            &[pathlamp_tui::register],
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
        let caps: Caps = detect(
            &|name| env(name),
            &Overrides {
                synchronized_output: Some(false),
                mouse: Some(true),
                ..Overrides::default()
            },
        )
        .caps;
        let mut view = EventLoop::new(session, Client::new_virtual(caps), SIZE);
        view.open(document.to_str().unwrap(), Glyphs::Unicode)
            .unwrap();
        view.view_mut().set_path(Some("story.md".to_owned()));
        view.draw().unwrap();
        Viewer {
            view,
            document: document.display().to_string(),
        }
    }
}

fn paste(pane: &str, text: &str) -> Vec<String> {
    ["zellij", "action", "paste", "--pane-id", pane, "--", text]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// The pane id `row` holds, when it holds one.
fn id_in(row: &str) -> Option<String> {
    let at = row.find("terminal_")?;
    let digits: String = row[at + "terminal_".len()..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    Some(format!("terminal_{digits}"))
}

/// The words of `row`, one blank between them: how far apart the columns
/// stand is the heading tests' matter.
fn words(row: &str) -> String {
    row.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `row` is a message and not a row of the list.
fn is_message(row: &str) -> bool {
    ["`", "sent to ", "paired with "]
        .iter()
        .any(|part| row.contains(part))
}

/// Whether nothing in `row` could act on a terminal.
fn is_safe(row: &str) -> bool {
    row.chars()
        .all(|c| !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

struct Viewer {
    view: EventLoop,
    document: String,
}

impl Viewer {
    fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Value> {
        let (reply, answer) = mpsc::channel();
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

    fn ok(&mut self, method: &str, params: Value) -> Value {
        self.dispatch(method, params)
            .unwrap_or_else(|e| panic!("{method}: {e}"))
    }

    fn screen(&mut self) -> Vec<String> {
        let lines = self.ok("view.render", json!({}));
        serde_json::from_value(lines["lines"].clone()).unwrap()
    }

    fn all(&mut self) -> String {
        self.screen().join("\n")
    }

    /// The last row: the prompt's while one is open, else the status
    /// line.
    fn last(&mut self) -> String {
        self.screen().pop().unwrap()
    }

    /// The rows of the list: those that name a pane, but not a message
    /// (which names its command in backquotes, or says where a send
    /// went or what was paired).
    fn rows(&mut self) -> Vec<String> {
        let mut screen = self.screen();
        // The prompt's own line shows what is typed, an id too.
        screen.pop();
        screen
            .into_iter()
            .filter(|row| id_in(row).is_some() && !is_message(row))
            .collect()
    }

    /// The pane of the row that is drawn as the selected one.
    fn selected(&mut self) -> Option<String> {
        let mut screen = self.screen();
        screen.pop();
        screen.iter().enumerate().find_map(|(y, row)| {
            let id = id_in(row).filter(|_| !is_message(row))?;
            let y = u16::try_from(y).ok()?;
            let style = self.view.front_end().style_at(0, y)?;
            style.reverse.then_some(id)
        })
    }

    /// Enter as a key held down gives it, `times` times.
    fn hold_enter(&mut self, times: usize) {
        for _ in 0..times {
            self.key("enter");
            std::thread::sleep(Duration::from_millis(33));
        }
    }

    fn ids(&mut self) -> Vec<String> {
        self.rows().iter().filter_map(|row| id_in(row)).collect()
    }

    /// The row of the list that names `id`.
    fn row(&mut self, id: &str) -> String {
        self.rows()
            .into_iter()
            .find(|row| id_in(row).as_deref() == Some(id))
            .unwrap_or_else(|| panic!("no row of {id}:\n{}", self.all()))
    }

    /// Turns the loop, never blocking, until `done` holds.
    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Viewer) -> bool) {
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

    /// Turns the loop for a while, for what should not come to come.
    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_millis(400);
        while Instant::now() < end {
            self.ok("view.info", json!({}));
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn select_range(&mut self, start: usize, end: usize) {
        self.ok(
            "sel.set",
            json!({"range": {"start": {"offset": start}, "end": {"offset": end}}}),
        );
    }

    /// Selects the first two lines.
    fn select(&mut self) {
        self.select_range(0, 14);
    }

    /// The text a send of the selection as it is would deliver.
    fn rendered(&mut self, template: Option<&str>) -> String {
        let mut params = json!({"target": "zellij", "pane": "terminal_2", "dry": true});
        if let Some(template) = template {
            params["template"] = json!(template);
        }
        let text = self.ok("user.send", params)["text"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(text.contains("line 1"), "{text:?}");
        text
    }

    /// Opens the list and waits for its rows.
    fn open_list(&mut self) {
        self.ok("prompt.open", json!({"kind": "panes"}));
        self.listed();
    }

    fn listed(&mut self) {
        self.until("the rows of the list", |v| {
            !v.all().contains("listing panes") && !v.rows().is_empty()
        });
    }

    fn insert(&mut self, text: &str) {
        self.ok("prompt.edit", json!({"action": "insert", "text": text}));
    }

    /// Empties the line.
    fn clear_line(&mut self) {
        self.ok(
            "prompt.edit",
            json!({"action": "move_line", "direction": "forward"}),
        );
        self.ok("prompt.edit", json!({"action": "kill_to_start"}));
    }

    /// Whether a prompt with a list is open, told by what its line
    /// starts with, so that asking changes nothing in the list.
    fn is_open(&mut self) -> bool {
        let last = self.last();
        ["send to:", ">", "#"]
            .iter()
            .any(|lead| last.trim_start().starts_with(lead))
    }

    fn key(&mut self, notation: &str) {
        self.view
            .sender()
            .send(Event::Key(pathlamp_keymap::parse(notation).unwrap()))
            .unwrap();
        self.view.turn().unwrap();
    }

    fn mouse(&mut self, gesture: Mouse) {
        self.view.sender().send(Event::Mouse(gesture)).unwrap();
        self.view.turn().unwrap();
    }

    /// Accepts the row selected and waits until the status line says
    /// the text was sent to `to`.
    fn pick(&mut self, to: &str) {
        self.ok("prompt.accept", json!({}));
        self.sent_to(to);
    }

    fn sent_to(&mut self, to: &str) {
        let wanted = format!("sent to {to}");
        self.until(&wanted, |v| v.all().contains(&wanted));
    }

    fn paired(&mut self, tool: &str) -> Value {
        self.ok("user.send_pane", json!({"tool": tool}))["pane"].clone()
    }

    /// Where the view and the selection are.
    fn state(&mut self) -> (Value, Value, Value) {
        let info = self.ok("view.info", json!({}));
        (
            info["top"].clone(),
            info["cursor"].clone(),
            self.ok("sel.get", json!({})),
        )
    }

    fn history(&mut self) -> Value {
        self.ok("nav.history", json!({}))
    }

    fn documents(&mut self) -> Value {
        self.ok("doc.list", json!({}))
    }

    /// Waits for the prompt to be gone.
    fn closed(&mut self) {
        self.until("the prompt to close", |v| !v.is_open());
    }
}

// Opening.

#[test]
fn the_list_opens_over_the_document_with_the_agents_first() {
    isolated(
        "the_list_opens_over_the_document_with_the_agents_first",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            let history = v.history();
            let documents = v.documents();
            v.open_list();
            assert_eq!(
                v.ids(),
                [
                    "terminal_2",
                    "terminal_4",
                    "terminal_0",
                    "terminal_5",
                    "terminal_1"
                ]
            );
            let row = v.row("terminal_2");
            for part in ["claude --resume", "sub", "Orchestrator"] {
                assert!(row.contains(part), "{part} not in {row:?}");
            }
            assert!(!row.contains("paired"), "{row:?}");
            let row = v.row("terminal_1");
            for part in ["/usr/bin/vim notes", "/srv/notes", "claude"] {
                assert!(row.contains(part), "{part} not in {row:?}");
            }
            assert!(v.all().contains("line 1"), "the document is there still");
            assert_eq!(v.state(), state);
            assert_eq!(v.history(), history);
            assert_eq!(v.documents(), documents, "no document is opened");
            v.settle();
            assert_eq!(s.calls().len(), 1, "{:?}", s.calls());
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

#[test]
fn the_command_prompt_opens_the_list() {
    isolated("the_command_prompt_opens_the_list", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        v.ok("prompt.open", json!({"kind": "command"}));
        v.insert("prompt.open kind=panes");
        v.key("enter");
        v.listed();
        assert_eq!(v.ids()[0], "terminal_2");
        assert!(v.is_open());
    });
}

#[test]
fn the_line_that_opened_the_list_is_in_the_history_of_the_colon_prompt() {
    isolated(
        "the_line_that_opened_the_list_is_in_the_history_of_the_colon_prompt",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            for line in ["view.info", "prompt.open kind=panes"] {
                v.ok("prompt.open", json!({"kind": "command"}));
                v.insert(line);
                v.ok("prompt.accept", json!({}));
            }
            v.listed();
            let up = |v: &mut Viewer| v.ok("prompt.edit", json!({"action": "history"}));
            assert_eq!(up(&mut v)["text"], "", "in the history of the list");
            v.ok("prompt.abort", json!({}));
            v.ok("prompt.open", json!({"kind": "command"}));
            assert_eq!(up(&mut v)["text"], "prompt.open kind=panes");
            assert_eq!(up(&mut v)["text"], "view.info");
        },
    );
}

#[test]
fn while_the_list_is_read_it_says_so_and_enter_does_nothing() {
    isolated(
        "while_the_list_is_read_it_says_so_and_enter_does_nothing",
        |s| {
            s.zellij(&agents());
            s.hold();
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            v.ok("prompt.open", json!({"kind": "panes"}));
            assert!(v.all().contains("listing panes…"), "{}", v.all());
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            v.insert("cl");
            v.key("enter");
            assert!(v.is_open(), "Enter leaves the prompt open");
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            s.release();
            v.listed();
            v.settle();
            assert!(v.is_open());
            assert!(v.last().contains("cl"), "{:?}", v.last());
            let mut ids = v.ids();
            ids.sort();
            // `terminal_1` is titled `claude`.
            assert_eq!(ids, ["terminal_1", "terminal_2", "terminal_4"]);
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new(), "Enter is not kept");
            assert_eq!(v.paired("zellij"), Value::Null);
            assert_eq!(v.state(), state);
        },
    );
}

#[test]
fn with_no_other_pane_it_says_so_and_enter_does_nothing() {
    isolated(
        "with_no_other_pane_it_says_so_and_enter_does_nothing",
        |s| {
            s.zellij(&[pane(3, "pathlamp", "/srv/own", "pathlamp")]);
            let mut v = s.viewer();
            v.select();
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.until("the list to be read", |v| {
                let all = v.all().to_lowercase();
                !all.contains("listing panes")
                    && all
                        .lines()
                        .any(|row| row.contains("no ") && row.contains("pane"))
            });
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            v.key("enter");
            v.settle();
            assert!(v.is_open());
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(s.calls().len(), 1, "{:?}", s.calls());
            assert_eq!(v.paired("zellij"), Value::Null);
        },
    );
}

// Picking.

#[test]
fn enter_pairs_with_the_row_and_pastes_the_selection_there() {
    isolated(
        "enter_pairs_with_the_row_and_pastes_the_selection_there",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            let state = v.state();
            let history = v.history();
            let documents = v.documents();
            v.open_list();
            let accepted = v.ok("prompt.accept", json!({}));
            assert!(accepted["job"].is_string(), "{accepted}");
            v.sent_to("terminal_2 (claude --resume)");
            v.closed();
            v.settle();
            assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
            assert_eq!(v.paired("zellij"), "terminal_2");
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            assert_eq!(v.state(), state, "the selection and the view stay");
            assert_eq!(v.history(), history);
            assert_eq!(v.documents(), documents);
        },
    );
}

#[test]
fn with_one_agent_in_the_list_nothing_is_pasted_before_the_pick() {
    isolated(
        "with_one_agent_in_the_list_nothing_is_pasted_before_the_pick",
        |s| {
            s.zellij(&[pane(4, "claude", "/srv/proj", "Review")]);
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            v.settle();
            assert!(v.is_open());
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), Value::Null);
            v.key("enter");
            v.sent_to("terminal_4 (claude)");
            assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
        },
    );
}

#[test]
fn a_later_send_goes_to_the_paired_pane_without_the_list() {
    isolated(
        "a_later_send_goes_to_the_paired_pane_without_the_list",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            v.key("down");
            v.pick("terminal_4 (claude)");
            v.closed();
            s.clear_calls();
            v.select_range(8, 14);
            let text = v.ok("user.send", json!({"dry": true}))["text"]
                .as_str()
                .unwrap()
                .to_owned();
            v.ok("user.send", json!({}));
            v.until("the second paste", |_| !s.pasted().is_empty());
            v.settle();
            assert!(!v.is_open());
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
        },
    );
}

#[test]
fn up_down_and_ctrl_n_ctrl_p_move_and_stay_at_the_ends() {
    isolated("up_down_and_ctrl_n_ctrl_p_move_and_stay_at_the_ends", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        // The keys, and the pane Enter then takes.
        let cases: [(&[&str], &str); 5] = [
            (&["down", "down", "up"], "terminal_4"),
            (&["ctrl-n", "ctrl-n"], "terminal_0"),
            (&["ctrl-n", "ctrl-n", "ctrl-p"], "terminal_4"),
            (&["up", "ctrl-p"], "terminal_2"),
            (
                &["down", "down", "down", "down", "down", "down", "ctrl-n"],
                "terminal_1",
            ),
        ];
        for (keys, id) in cases {
            s.clear_calls();
            v.open_list();
            for key in keys {
                v.key(key);
            }
            v.key("enter");
            v.until("a paste", |_| !s.pasted().is_empty());
            v.closed();
            v.settle();
            assert_eq!(s.pasted().len(), 1, "{keys:?}: {:?}", s.pasted());
            assert_eq!(s.pasted()[0][4], id, "{keys:?}");
            assert_eq!(v.paired("zellij"), id, "{keys:?}");
        }
    });
}

#[test]
fn typing_cl_leaves_claude_and_enter_takes_it() {
    isolated("typing_cl_leaves_claude_and_enter_takes_it", |s| {
        s.zellij(&outside());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        assert_eq!(v.ids(), ["terminal_4", "terminal_0", "terminal_1"]);
        v.key("c");
        v.key("l");
        assert!(v.last().contains("cl"), "{:?}", v.last());
        // `terminal_1` is titled `claude`: after the one that runs it.
        assert_eq!(v.ids(), ["terminal_4", "terminal_1"]);
        v.key("enter");
        v.sent_to("terminal_4 (claude)");
        assert_eq!(v.paired("zellij"), "terminal_4");
    });
}

#[test]
fn all_that_a_row_shows_is_matched() {
    isolated("all_that_a_row_shows_is_matched", |s| {
        s.zellij(&outside());
        let mut v = s.viewer();
        v.select();
        v.ok(
            "user.send_pane",
            json!({"tool": "zellij", "pane": "terminal_0"}),
        );
        v.until("the pairing", |v| v.paired("zellij") == "terminal_0");
        v.open_list();
        for (typed, ids) in [
            ("vim", vec!["terminal_1"]),
            ("notes", vec!["terminal_1"]),
            ("proj", vec!["terminal_4"]),
            ("terminal_0", vec!["terminal_0"]),
            ("zebra", vec!["terminal_4"]),
            ("Review", vec!["terminal_4"]),
            ("shell", vec!["terminal_0"]),
            ("paired", vec!["terminal_0"]),
            ("(paired)", vec!["terminal_0"]),
            // Words in fields of their own, the title one of them.
            ("proj zebra", vec!["terminal_4"]),
            ("vim zebra", vec![]),
        ] {
            v.clear_line();
            v.insert(typed);
            assert_eq!(v.ids(), ids, "{typed}");
            assert!(v.is_open(), "{typed}");
        }
    });
}

#[test]
fn a_title_never_takes_the_first_place_from_the_command_or_the_directory() {
    isolated(
        "a_title_never_takes_the_first_place_from_the_command_or_the_directory",
        |s| {
            // By their ids the order of the list, the title first: the
            // shortest field, which `claude` matches best.
            s.zellij(&[
                pane(0, "/bin/bash", "/srv/a", "claude"),
                pane(1, "/bin/sh", "/srv/work/for/claude", "shell"),
                pane(4, "node /usr/lib/node_modules/claude", "/srv/b", "tool"),
                pane(5, "claude", "/srv/c", "Review"),
            ]);
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            assert_eq!(v.ids()[..2], ["terminal_5", "terminal_0"]);
            v.insert("claude");
            assert_eq!(
                v.ids(),
                ["terminal_5", "terminal_4", "terminal_1", "terminal_0"]
            );
            assert_eq!(v.selected().as_deref(), Some("terminal_5"));
            v.key("enter");
            v.sent_to("terminal_5 (claude)");
            assert_eq!(s.pasted(), [paste("terminal_5", &text)]);
        },
    );
}

#[test]
fn a_title_does_not_take_the_first_place_with_a_second_word() {
    isolated(
        "a_title_does_not_take_the_first_place_with_a_second_word",
        |s| {
            s.zellij(&[
                pane(0, "sh", "/srv/a", "claude"),
                pane(4, "claude", "/home/andreas/devel/shop", "Review"),
            ]);
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            v.insert("claude sh");
            assert_eq!(v.ids(), ["terminal_4", "terminal_0"]);
            assert_eq!(v.selected().as_deref(), Some("terminal_4"));
            v.key("enter");
            v.sent_to("terminal_4 (claude)");
            assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
        },
    );
}

#[test]
fn a_title_with_control_and_bidi_characters_is_matched_as_it_is_shown() {
    isolated(
        "a_title_with_control_and_bidi_characters_is_matched_as_it_is_shown",
        |s| {
            s.zellij(&[
                pane(0, "/bin/bash", "/srv/a", "ab\u{202e}cd\u{1b}[31m\u{7}wxyz"),
                pane(4, "claude", "/srv/proj", "Review"),
            ]);
            let mut v = s.viewer();
            v.select();
            v.open_list();
            let row = v.row("terminal_0");
            assert!(is_safe(&row), "{row:?}");
            let shown = row[row.find("ab").unwrap()..].trim_end().to_owned();
            assert!(shown.ends_with("wxyz") && shown.len() > 8, "{shown:?}");
            v.insert(&shown);
            assert_eq!(v.ids(), ["terminal_0"], "{shown:?}");
        },
    );
}

#[test]
fn what_a_narrow_list_cuts_off_is_matched_still() {
    isolated("what_a_narrow_list_cuts_off_is_matched_still", |s| {
        let directory = format!("/srv/hidden/{}/end", "d".repeat(40));
        s.zellij(&[
            pane(0, "/bin/bash", &directory, "shell"),
            pane(4, "claude", "/srv/proj", "Review zebra"),
        ]);
        let mut v = s.viewer();
        v.resize(24, 20);
        v.select();
        v.open_list();
        for (typed, id) in [("zebra", "terminal_4"), ("hidden", "terminal_0")] {
            v.clear_line();
            v.insert(typed);
            assert_eq!(v.ids(), [id], "{typed}");
            assert!(!v.row(id).contains(typed), "{}", v.row(id));
        }
    });
}

#[test]
fn j_and_k_are_typed_and_do_not_move() {
    isolated("j_and_k_are_typed_and_do_not_move", |s| {
        s.zellij(&outside());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.key("j");
        v.key("k");
        assert!(v.last().contains("jk"), "{:?}", v.last());
        assert!(v.rows().is_empty(), "{:?}", v.rows());
    });
}

#[test]
fn enter_with_no_row_left_sends_nothing_and_leaves_the_prompt_open() {
    isolated(
        "enter_with_no_row_left_sends_nothing_and_leaves_the_prompt_open",
        |s| {
            s.zellij(&outside());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            v.insert("qqq");
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            v.key("enter");
            v.settle();
            assert!(v.is_open());
            assert!(v.last().contains("qqq"), "{:?}", v.last());
            assert_eq!(s.calls().len(), 1, "{:?}", s.calls());
            assert_eq!(v.paired("zellij"), Value::Null);
        },
    );
}

#[test]
fn the_paired_pane_is_marked_and_another_row_replaces_it() {
    isolated(
        "the_paired_pane_is_marked_and_another_row_replaces_it",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            v.ok(
                "user.send_pane",
                json!({"tool": "zellij", "pane": "terminal_4"}),
            );
            v.until("the pairing", |v| v.paired("zellij") == "terminal_4");
            v.open_list();
            let marked: Vec<String> = v
                .rows()
                .iter()
                .filter(|row| row.contains("paired"))
                .filter_map(|row| id_in(row))
                .collect();
            assert_eq!(marked, ["terminal_4"]);
            assert_eq!(v.ids()[0], "terminal_2", "the order stays");
            v.pick("terminal_2");
            assert_eq!(v.paired("zellij"), "terminal_2");
        },
    );
}

#[test]
fn a_second_enter_while_the_pick_is_under_way_pastes_nothing_more() {
    isolated(
        "a_second_enter_while_the_pick_is_under_way_pastes_nothing_more",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            s.hold();
            v.key("enter");
            v.key("enter");
            s.release();
            v.sent_to("terminal_2");
            v.settle();
            assert_eq!(s.pasted().len(), 1, "{:?}", s.pasted());
        },
    );
}

#[test]
fn enter_that_comes_with_the_rows_before_they_were_drawn_sends_nothing() {
    isolated(
        "enter_that_comes_with_the_rows_before_they_were_drawn_sends_nothing",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            s.hold();
            v.ok("prompt.open", json!({"kind": "panes"}));
            s.release();
            // The loop is busy elsewhere while the list job ends: its
            // end and the key are then taken in one turn.
            std::thread::sleep(Duration::from_millis(600));
            v.key("enter");
            v.listed();
            v.settle();
            assert!(v.is_open());
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), Value::Null);
            v.key("enter");
            v.sent_to("terminal_2");
            assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
        },
    );
}

// What is sent is made at the opening.

#[test]
fn what_is_sent_is_made_when_the_list_opens() {
    isolated("what_is_sent_is_made_when_the_list_opens", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        let text = v.rendered(None);
        v.open_list();
        let changed: String = (1..=60).map(|n| format!("changed {n}\n\n")).collect();
        fs::write(s.path("doc.md"), changed).unwrap();
        let document = v.document.clone();
        v.ok("doc.reload", json!({"path": document}));
        v.select_range(40, 60);
        v.ok("view.scroll", json!({"unit": "page"}));
        assert!(v.is_open());
        v.pick("terminal_2");
        assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
    });
}

#[test]
fn template_names_another_template() {
    isolated("template_names_another_template", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        let text = v.rendered(Some("explain"));
        assert!(text.starts_with("Explain"), "{text:?}");
        v.ok(
            "prompt.open",
            json!({"kind": "panes", "template": "explain"}),
        );
        v.listed();
        v.pick("terminal_2");
        assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
    });
}

#[test]
fn the_template_is_the_last_one_used() {
    isolated("the_template_is_the_last_one_used", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        let text = v.rendered(Some("explain"));
        v.ok(
            "user.send",
            json!({"target": "zellij", "pane": "terminal_0", "template": "explain"}),
        );
        v.sent_to("terminal_0");
        s.clear_calls();
        v.open_list();
        v.pick("terminal_2");
        assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
    });
}

#[test]
fn a_delivery_from_the_list_sets_the_last_target_and_template() {
    isolated(
        "a_delivery_from_the_list_sets_the_last_target_and_template",
        |s| {
            s.zellij(&s.five());
            s.write_stub("wezterm", "#!/bin/sh\nexit 0\n");
            let mut v = s.viewer();
            v.select();
            v.ok("user.send_pane", json!({"tool": "wezterm", "pane": "1"}));
            v.ok(
                "user.send",
                json!({"target": "wezterm", "template": "explain"}),
            );
            v.ok("prompt.open", json!({"kind": "panes", "template": "fix"}));
            v.listed();
            v.pick("terminal_2");
            let next = v.ok("user.send", json!({"dry": true}));
            assert_eq!(next["target"], "zellij", "{next}");
            assert_eq!(next["template"], "fix", "{next}");
        },
    );
}

#[test]
fn an_unknown_template_opens_nothing() {
    isolated("an_unknown_template_opens_nothing", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        let error = v
            .dispatch(
                "prompt.open",
                json!({"kind": "panes", "template": "nothing"}),
            )
            .unwrap_err();
        assert_eq!(error["data"]["kind"], "send.unknown_template", "{error}");
        assert!(!v.is_open());
        v.settle();
        assert_eq!(s.calls(), []);
    });
}

// Escape.

#[test]
fn escape_sends_nothing_and_keeps_the_selection_and_the_place() {
    isolated(
        "escape_sends_nothing_and_keeps_the_selection_and_the_place",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            let history = v.history();
            let documents = v.documents();
            v.open_list();
            v.insert("cl");
            v.key("down");
            v.key("esc");
            assert!(!v.is_open());
            v.settle();
            assert!(v.rows().is_empty(), "{:?}", v.rows());
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), Value::Null);
            assert_eq!(v.state(), state);
            assert_eq!(v.history(), history);
            assert_eq!(v.documents(), documents);
        },
    );
}

#[test]
fn escape_keeps_an_earlier_pairing() {
    isolated("escape_keeps_an_earlier_pairing", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.pick("terminal_2");
        v.closed();
        s.clear_calls();
        v.open_list();
        v.key("down");
        v.key("esc");
        assert!(!v.is_open());
        v.settle();
        assert_eq!(v.paired("zellij"), "terminal_2");
        assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
    });
}

#[test]
fn escape_while_the_list_is_read_drops_it_all() {
    isolated("escape_while_the_list_is_read_drops_it_all", |s| {
        s.zellij(&s.five());
        s.hold();
        let mut v = s.viewer();
        v.select();
        let state = v.state();
        v.ok("prompt.open", json!({"kind": "panes"}));
        v.key("esc");
        assert!(!v.is_open());
        s.release();
        v.settle();
        assert!(!v.is_open(), "the list that arrives opens nothing");
        assert!(v.rows().is_empty(), "{:?}", v.rows());
        assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        assert_eq!(v.state(), state);
    });
}

// Refusals at the pick.

#[test]
fn a_pane_gone_at_the_pick_is_told_and_the_list_is_read_again_with_the_same_text() {
    isolated(
        "a_pane_gone_at_the_pick_is_told_and_the_list_is_read_again_with_the_same_text",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            v.insert("cl");
            v.key("down");
            let ids = v.ids();
            // The two agents, and `terminal_1`, titled `claude`.
            assert_eq!(ids.len(), 3, "{ids:?}");
            // Take away the one selected, the second.
            let gone = ids[1].clone();
            let left: Vec<Value> = agents()
                .into_iter()
                .filter(|p| format!("terminal_{}", p["id"]) != gone)
                .collect();
            s.panes(&left);
            v.key("enter");
            v.until("the list read again", |v| {
                v.all().contains(&format!("{gone} is no pane"))
                    && v.ids() == [ids[0].clone(), ids[2].clone()]
            });
            assert!(v.is_open());
            assert!(v.last().contains("cl"), "{:?}", v.last());
            v.settle();
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), Value::Null);
            // What was made at the opening is what a later pick sends.
            v.select_range(40, 60);
            v.key("down");
            v.pick(&ids[0]);
            assert_eq!(s.pasted(), [paste(&ids[0], &text)]);
            assert_eq!(v.paired("zellij"), ids[0].as_str());
        },
    );
}

#[test]
fn a_refused_pick_keeps_an_earlier_pairing() {
    isolated("a_refused_pick_keeps_an_earlier_pairing", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.pick("terminal_2");
        v.closed();
        s.clear_calls();
        v.open_list();
        v.key("down");
        s.panes(&[pane(2, "claude --resume", "/srv/a", "Orchestrator")]);
        v.key("enter");
        v.until("the refusal", |v| {
            v.all().contains("terminal_4 is no pane") && v.ids() == ["terminal_2"]
        });
        assert!(v.is_open());
        assert_eq!(v.paired("zellij"), "terminal_2");
        assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
    });
}

#[test]
fn a_list_that_cannot_be_read_at_the_opening_is_told_and_closes_the_prompt() {
    isolated(
        "a_list_that_cannot_be_read_at_the_opening_is_told_and_closes_the_prompt",
        |s| {
            s.zellij(&[]);
            fs::write(s.path("panes.json"), "not json").unwrap();
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.until("the error", |v| {
                v.all().contains("the pane list is not the JSON expected")
            });
            v.closed();
            assert_eq!(v.state(), state);
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

#[test]
fn a_list_call_that_fails_is_told_and_closes_the_prompt() {
    isolated(
        "a_list_call_that_fails_is_told_and_closes_the_prompt",
        |s| {
            s.zellij(&s.five());
            fs::write(s.path("fail_list"), "").unwrap();
            let mut v = s.viewer();
            v.select();
            v.ok("prompt.open", json!({"kind": "panes"}));
            v.closed();
            v.settle();
            let all = v.all();
            assert!(
                all.contains("no session")
                    || all.contains("exit 1")
                    || all.contains("cannot be read"),
                "{all}"
            );
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

#[test]
fn a_missing_program_is_told_and_leaves_no_prompt() {
    isolated("a_missing_program_is_told_and_leaves_no_prompt", |s| {
        let mut v = s.viewer();
        v.select();
        // Refused at once or by the job: either is told.
        v.ok("prompt.open", json!({"kind": "command"}));
        v.insert("prompt.open kind=panes");
        let _ = v.dispatch("prompt.accept", json!({}));
        v.until("the error", |v| v.all().contains("no program `zellij`"));
        v.settle();
        assert!(v.rows().is_empty(), "{:?}", v.rows());
        assert!(!v.all().contains("listing panes"), "{}", v.all());
    });
}

#[test]
fn a_list_that_cannot_be_read_at_the_pick_is_told_and_nothing_is_pasted() {
    isolated(
        "a_list_that_cannot_be_read_at_the_pick_is_told_and_nothing_is_pasted",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            fs::write(s.path("panes.json"), "not json").unwrap();
            v.key("enter");
            v.until("the error", |v| {
                v.all().contains("the pane list is not the JSON expected")
            });
            v.closed();
            v.settle();
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), Value::Null);
        },
    );
}

#[test]
fn a_paste_that_fails_keeps_the_pairing_and_is_told() {
    isolated("a_paste_that_fails_keeps_the_pairing_and_is_told", |s| {
        s.zellij(&s.five());
        fs::write(s.path("fail_paste"), "").unwrap();
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.key("enter");
        v.until("the failure", |v| v.all().contains("exit 1: boom"));
        v.settle();
        assert_eq!(v.paired("zellij"), "terminal_2");
        assert_eq!(s.pasted().len(), 1, "{:?}", s.pasted());
        assert!(!v.all().contains("sent to"), "{}", v.all());
    });
}

// A pane that runs something else than its row showed.

/// [`agents`] with `terminal_4` running `command` in `directory`,
/// titled `title`.
fn agents_with(command: &str, directory: &str, title: &str) -> Vec<Value> {
    let mut panes = agents();
    for p in &mut panes {
        if p["id"] == 4 {
            *p = pane(4, command, directory, title);
        }
    }
    panes
}

#[test]
fn a_pane_changed_since_its_row_was_shown_is_not_paired_and_gets_nothing() {
    isolated(
        "a_pane_changed_since_its_row_was_shown_is_not_paired_and_gets_nothing",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            v.insert("sub");
            v.pick("terminal_2");
            v.closed();
            s.clear_calls();
            v.open_list();
            v.insert("proj");
            assert_eq!(v.ids(), ["terminal_4"]);
            assert!(v.row("terminal_4").contains("claude"));
            s.panes(&agents_with("/bin/bash", "/srv/proj", "Review zebra"));
            v.key("enter");
            v.until("the refusal and the list read again", |v| {
                v.all().contains("now runs `/bin/bash`")
                    && v.ids() == ["terminal_4"]
                    && v.row("terminal_4").contains("/bin/bash")
            });
            let all = v.all();
            assert!(all.contains("terminal_4 ran `claude`"), "{all}");
            assert!(!v.row("terminal_4").contains("claude"));
            assert!(v.is_open());
            assert!(v.last().contains("proj"), "{:?}", v.last());
            v.settle();
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
            assert_eq!(v.paired("zellij"), "terminal_2");
            // The row now shows the shell: picking it is the reader's
            // choice, and sends what was made at the opening.
            v.select_range(40, 60);
            v.key("down");
            v.pick("terminal_4 (/bin/bash)");
            assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
            assert_eq!(v.paired("zellij"), "terminal_4");
        },
    );
}

#[test]
fn a_changed_title_or_directory_alone_is_no_refusal() {
    isolated("a_changed_title_or_directory_alone_is_no_refusal", |s| {
        s.zellij(&agents());
        let mut v = s.viewer();
        v.select();
        let text = v.rendered(None);
        v.open_list();
        v.insert("proj");
        assert_eq!(v.ids(), ["terminal_4"]);
        s.panes(&agents_with("claude", "/srv/elsewhere", "Another task"));
        v.key("enter");
        v.sent_to("terminal_4 (claude)");
        assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
        assert_eq!(v.paired("zellij"), "terminal_4");
    });
}

// After a refused pick no row is selected.

/// Selects `terminal_4`, the second row of [`agents`], and makes the
/// list be `now` before anything is picked.
fn select_the_second_of_agents(s: &Scratch, v: &mut Viewer, now: &[Value]) {
    v.open_list();
    assert_eq!(
        v.ids(),
        ["terminal_2", "terminal_4", "terminal_0", "terminal_1"]
    );
    assert_eq!(v.selected().as_deref(), Some("terminal_2"));
    v.key("down");
    assert_eq!(v.selected().as_deref(), Some("terminal_4"));
    s.panes(now);
}

/// Enter held over the refusal and the reading of the list anew, and
/// after it: nothing is sent or paired, and no row is selected.
fn a_held_enter_takes_nothing(s: &Scratch, now: &[Value], ids: &[&str]) {
    let mut v = s.viewer();
    v.select();
    select_the_second_of_agents(s, &mut v, now);
    v.hold_enter(45);
    v.until("the list read again, or the prompt gone", |v| {
        !v.is_open()
            || !v.all().contains("listing panes")
                && v.ids() == ids
                && !v.rows().iter().any(|row| row.contains("claude  /srv/proj"))
    });
    v.settle();
    assert_eq!(s.pasted(), Vec::<Vec<String>>::new(), "a held Enter");
    assert!(v.is_open(), "{}", v.all());
    let calls = s.calls().len();
    v.hold_enter(15);
    v.key("enter");
    v.key("enter");
    let error = v.dispatch("prompt.accept", json!({})).unwrap_err();
    assert_eq!(error["code"], 1002, "{error}");
    assert_eq!(error["data"]["kind"], "prompt.no_match", "{error}");
    v.settle();
    assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
    assert_eq!(v.paired("zellij"), Value::Null);
    assert_eq!(s.calls().len(), calls, "{:?}", s.calls());
    assert!(v.is_open());
    assert_eq!(v.ids(), ids);
    assert_eq!(v.selected(), None, "{}", v.all());
}

#[test]
fn a_held_enter_after_a_changed_pane_sends_and_pairs_nothing() {
    isolated(
        "a_held_enter_after_a_changed_pane_sends_and_pairs_nothing",
        |s| {
            s.zellij(&agents());
            // The shell is no agent: it comes after `terminal_2`, by id.
            a_held_enter_takes_nothing(
                &s,
                &agents_with("/bin/bash", "/srv/proj", "shell"),
                &["terminal_2", "terminal_0", "terminal_1", "terminal_4"],
            );
        },
    );
}

#[test]
fn a_held_enter_after_a_pane_that_is_gone_sends_and_pairs_nothing() {
    isolated(
        "a_held_enter_after_a_pane_that_is_gone_sends_and_pairs_nothing",
        |s| {
            s.zellij(&agents());
            let left: Vec<Value> = agents().into_iter().filter(|p| p["id"] != 4).collect();
            a_held_enter_takes_nothing(&s, &left, &["terminal_2", "terminal_0", "terminal_1"]);
        },
    );
}

#[test]
fn after_a_refused_pick_down_up_or_typing_selects_and_enter_then_picks() {
    isolated(
        "after_a_refused_pick_down_up_or_typing_selects_and_enter_then_picks",
        |s| {
            // What is done, the text then, and the row it selects, by
            // its place in the list.
            let cases = [
                ("down", "", 0),
                ("ctrl-n", "", 0),
                ("up", "", 3),
                ("ctrl-p", "", 3),
                ("", "srv", 0),
                ("", "proj", 0),
            ];
            for (key, typed, at) in cases {
                let case = format!("{key}{typed}");
                s.zellij(&agents());
                let mut v = s.viewer();
                v.select();
                let text = v.rendered(None);
                select_the_second_of_agents(
                    &s,
                    &mut v,
                    &agents_with("/bin/bash", "/srv/proj", "shell"),
                );
                v.key("enter");
                v.until("the list read again", |v| {
                    !v.all().contains("listing panes")
                        && v.rows()
                            .iter()
                            .any(|row| words(row).contains("/bin/bash /srv/proj"))
                });
                assert_eq!(v.selected(), None, "{case}:\n{}", v.all());
                s.clear_calls();
                if typed.is_empty() {
                    v.key(key);
                } else {
                    v.insert(typed);
                    assert!(v.last().contains(typed), "{case}: {:?}", v.last());
                }
                let id = v.ids()[at].clone();
                assert_eq!(v.selected(), Some(id.clone()), "{case}");
                v.key("enter");
                v.sent_to(&id);
                v.closed();
                assert_eq!(s.pasted(), [paste(&id, &text)], "{case}");
                assert_eq!(v.paired("zellij"), id.as_str(), "{case}");
            }
        },
    );
}

#[test]
fn the_typed_text_stays_when_no_row_is_selected() {
    isolated("the_typed_text_stays_when_no_row_is_selected", |s| {
        s.zellij(&agents());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.insert("proj");
        s.panes(&agents_with("/bin/bash", "/srv/proj", "shell"));
        v.key("enter");
        v.until("the list read again", |v| {
            !v.all().contains("listing panes")
                && v.rows().iter().any(|row| row.contains("/bin/bash"))
        });
        assert!(v.last().contains("proj"), "{:?}", v.last());
        assert_eq!(v.ids(), ["terminal_4"]);
        assert_eq!(v.selected(), None, "also the only row:\n{}", v.all());
        v.key("enter");
        v.settle();
        assert!(v.is_open());
        assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        assert_eq!(v.paired("zellij"), Value::Null);
    });
}

// Of several pairings the newest that succeeds holds.

impl Viewer {
    /// Starts `user.send_pane` for the zellij pane `pane` and returns
    /// its job.
    fn pairing(&mut self, pane: &str) -> Value {
        self.ok("user.send_pane", json!({"tool": "zellij", "pane": pane}))["job"].clone()
    }

    fn job_ended(&mut self, job: &Value) {
        let job = job.clone();
        self.until("the job to end", |v| {
            v.ok("job.status", json!({ "job": job }))["state"] != "running"
        });
    }

    /// Waits until no job runs, and a little more.
    fn all_ended(&mut self) {
        self.until("the jobs to end", |v| {
            let jobs = v.ok("job.list", json!({}));
            jobs["jobs"]
                .as_array()
                .unwrap()
                .iter()
                .all(|job| job["state"] != "running")
        });
        self.settle();
    }
}

#[test]
fn a_script_s_pairing_holds_when_a_pick_started_after_it_is_taken_back() {
    isolated(
        "a_script_s_pairing_holds_when_a_pick_started_after_it_is_taken_back",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            s.hold();
            v.pairing("terminal_1");
            v.key("enter");
            v.key("esc");
            s.release();
            v.all_ended();
            assert_eq!(v.paired("zellij"), "terminal_1");
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

#[test]
fn a_pick_holds_when_a_later_pairing_with_a_missing_pane_fails() {
    isolated(
        "a_pick_holds_when_a_later_pairing_with_a_missing_pane_fails",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            s.hold_first();
            v.key("enter");
            v.until("the pick's list call", |_| s.first_is_held());
            let failing = v.pairing("terminal_9");
            v.job_ended(&failing);
            s.release_first();
            v.all_ended();
            assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
            assert_eq!(v.paired("zellij"), "terminal_2");
        },
    );
}

#[test]
fn an_earlier_pairing_holds_when_a_later_one_fails_or_is_cancelled() {
    isolated(
        "an_earlier_pairing_holds_when_a_later_one_fails_or_is_cancelled",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            for (earlier, cancelled) in [("terminal_1", false), ("terminal_0", true)] {
                s.hold_first();
                let first = v.pairing(earlier);
                v.until("its list call", |_| s.first_is_held());
                if cancelled {
                    s.hold();
                    let later = v.pairing("terminal_4");
                    v.ok("job.cancel", json!({ "job": later }));
                    v.job_ended(&later);
                    s.release();
                } else {
                    let later = v.pairing("terminal_9");
                    v.job_ended(&later);
                }
                s.release_first();
                v.job_ended(&first);
                v.settle();
                assert_eq!(v.paired("zellij"), earlier, "cancelled: {cancelled}");
            }
        },
    );
}

// Refusals at the opening.

/// `prompt.open kind=panes` is refused with `kind`, nothing opens and
/// nothing is started.
fn refused_at_once(s: &Scratch, v: &mut Viewer, kind: &str) -> String {
    let error = v
        .dispatch("prompt.open", json!({"kind": "panes"}))
        .unwrap_err();
    assert_eq!(error["data"]["kind"], kind, "{error}");
    assert!(!v.is_open());
    v.settle();
    assert_eq!(s.calls(), []);
    error["message"].as_str().unwrap().to_owned()
}

#[test]
fn with_nothing_selected_it_is_sel_none_and_nothing_opens() {
    isolated(
        "with_nothing_selected_it_is_sel_none_and_nothing_opens",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            refused_at_once(&s, &mut v, "sel.none");
        },
    );
}

#[test]
fn template_with_another_kind_is_1002_naming_it_and_nothing_opens() {
    isolated(
        "template_with_another_kind_is_1002_naming_it_and_nothing_opens",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            for kind in ["command", "search", "lines", "files", "headings", "project"] {
                let error = v
                    .dispatch("prompt.open", json!({"kind": kind, "template": "explain"}))
                    .unwrap_err();
                assert_eq!(error["code"], 1002, "{kind}: {error}");
                let message = error["message"].as_str().unwrap();
                assert!(message.contains("template"), "{kind}: {error}");
                let closed = v.dispatch("prompt.abort", json!({})).unwrap_err();
                assert_eq!(closed["data"]["kind"], "prompt.not_open", "{kind}");
            }
            assert_eq!(s.calls(), []);
        },
    );
}

#[test]
fn with_no_document_it_is_sel_no_document_and_nothing_opens() {
    isolated(
        "with_no_document_it_is_sel_no_document_and_nothing_opens",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.ok("doc.close", json!({}));
            refused_at_once(&s, &mut v, "sel.no_document");
        },
    );
}

fn refused_without_a_list(mux: Mux, name: &str) {
    isolated_in(mux, name, |s| {
        s.zellij(&s.five());
        s.tmux(&[("%3", "claude", "/srv/a", "t")]);
        let mut v = s.viewer();
        v.select();
        let state = v.state();
        let message = refused_at_once(&s, &mut v, "send.no_pane_list");
        for part in ["user.send_pane ", "tool=", "pane="] {
            assert!(message.contains(part), "what to type: {message}");
        }
        assert_eq!(v.state(), state);
    });
}

#[test]
fn outside_a_multiplexer_it_is_send_no_pane_list() {
    refused_without_a_list(
        Mux::Neither,
        "outside_a_multiplexer_it_is_send_no_pane_list",
    );
}

#[test]
fn inside_both_multiplexers_it_is_send_no_pane_list() {
    refused_without_a_list(
        Mux::Both,
        "inside_both_multiplexers_it_is_send_no_pane_list",
    );
}

// What a pane says of itself is not trusted.

#[test]
fn a_pane_s_title_and_command_are_shown_made_safe() {
    isolated("a_pane_s_title_and_command_are_shown_made_safe", |s| {
        s.zellij(&[
            pane(
                1,
                "claude \u{1b}[31m\u{202e}red",
                "/srv/a\u{1b}[2J",
                "\u{1b}]0;x\u{7}evil\u{202e}",
            ),
            pane(5, "/bin/sh", "/srv/b", "claude"),
        ]);
        let mut v = s.viewer();
        v.select();
        v.open_list();
        assert_eq!(v.ids(), ["terminal_1", "terminal_5"]);
        for row in v.screen() {
            assert!(is_safe(&row), "{row:?}");
        }
        let row = v.row("terminal_1");
        assert!(row.contains("^[]0;x^Gevil"), "{row:?}");
        assert!(row.contains("claude ^[[31m"), "{row:?}");
        v.key("enter");
        v.until("the status", |v| v.all().contains("sent to terminal_1"));
        for row in v.screen() {
            assert!(is_safe(&row), "{row:?}");
        }
    });
}

// Nothing is left behind, and the mouse.

#[test]
fn the_document_of_user_send_panes_is_left_as_it_is() {
    isolated("the_document_of_user_send_panes_is_left_as_it_is", |s| {
        const DOC: &str = "results:user.send_panes";
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.ok("user.send_panes", json!({}));
        v.until("the results document", |v| {
            v.dispatch("doc.text", json!({"path": DOC})).is_ok()
        });
        let before = v.ok("doc.text", json!({"path": DOC}));
        v.ok("nav.back", json!({}));
        v.select();
        let history = v.history();
        s.panes(&[pane(4, "claude", "/srv/proj", "Review")]);
        v.open_list();
        v.pick("terminal_4");
        v.closed();
        assert_eq!(v.ok("doc.text", json!({"path": DOC})), before);
        assert_eq!(v.history(), history);
        assert_eq!(v.ok("doc.info", json!({}))["path"], v.document.as_str());
    });
}

#[test]
fn the_wheel_and_a_click_do_nothing_as_in_the_file_finder() {
    isolated(
        "the_wheel_and_a_click_do_nothing_as_in_the_file_finder",
        |s| {
            s.zellij(&s.five());
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            v.open_list();
            let screen = v.screen();
            let row = screen
                .iter()
                .position(|row| row.contains("terminal_4"))
                .unwrap();
            let row = u16::try_from(row + 1).unwrap();
            v.mouse(Mouse::Wheel {
                down: true,
                col: 5,
                row,
            });
            v.mouse(Mouse::Click {
                button: MouseButton::Left,
                col: 5,
                row,
            });
            v.settle();
            assert!(v.is_open());
            assert_eq!(v.screen(), screen);
            assert_eq!(v.state(), state);
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

// tmux.

const TMUX_PANES: [(&str, &str, &str, &str); 4] = [
    ("%0", "bash", "/srv/tools", "shell"),
    ("%1", "pathlamp", "/srv/own", "own"),
    ("%3", "claude", "/srv/proj", "Review"),
    ("%5", "vim", "/srv/notes", "claude"),
];

/// The tmux pane ids in the order the list's rows name them.
fn tmux_ids(v: &mut Viewer) -> Vec<String> {
    v.screen()
        .iter()
        .filter(|row| !is_message(row))
        .filter_map(|row| {
            row.split_whitespace()
                .find(|word| {
                    word.strip_prefix('%')
                        .is_some_and(|n| n.parse::<u64>().is_ok())
                })
                .map(str::to_owned)
        })
        .collect()
}

fn open_tmux_list(v: &mut Viewer) {
    v.ok("prompt.open", json!({"kind": "panes"}));
    v.until("the rows of the list", |v| !tmux_ids(v).is_empty());
}

#[test]
fn in_tmux_the_picked_pane_gets_the_text_through_a_buffer() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_the_picked_pane_gets_the_text_through_a_buffer",
        |s| {
            s.tmux(&TMUX_PANES);
            let mut v = s.viewer();
            v.select();
            let text = v.ok(
                "user.send",
                json!({"target": "tmux", "pane": "%3", "dry": true}),
            )["text"]
                .as_str()
                .unwrap()
                .to_owned();
            open_tmux_list(&mut v);
            assert_eq!(tmux_ids(&mut v), ["%3", "%0", "%5"]);
            v.settle();
            assert_eq!(s.sent(), []);
            v.key("enter");
            v.sent_to("%3 (claude)");
            v.closed();
            v.settle();
            let sent = s.sent();
            assert_eq!(sent.len(), 2, "{sent:?}");
            assert_eq!(sent[0].argv[1], "load-buffer", "{sent:?}");
            assert_eq!(sent[0].input, text);
            let buffer = &sent[0].argv[3];
            assert_eq!(
                sent[1].argv,
                ["tmux", "paste-buffer", "-p", "-d", "-b", buffer, "-t", "%3"]
            );
            assert_eq!(v.paired("tmux"), "%3");
        },
    );
}

#[test]
fn in_tmux_a_pane_gone_at_the_pick_is_told_and_escape_sends_nothing() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_a_pane_gone_at_the_pick_is_told_and_escape_sends_nothing",
        |s| {
            s.tmux(&TMUX_PANES);
            let mut v = s.viewer();
            v.select();
            let state = v.state();
            open_tmux_list(&mut v);
            s.tmux_panes(&TMUX_PANES[..2]);
            v.key("enter");
            v.until("the refusal", |v| {
                v.all().contains("%3 is no pane") && tmux_ids(v) == ["%0"]
            });
            assert!(v.is_open());
            v.key("esc");
            assert!(!v.is_open());
            v.settle();
            assert_eq!(s.sent(), []);
            assert_eq!(v.paired("tmux"), Value::Null);
            assert_eq!(v.state(), state);
        },
    );
}

#[test]
fn in_tmux_a_pane_changed_since_its_row_was_shown_is_not_paired_and_gets_nothing() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_a_pane_changed_since_its_row_was_shown_is_not_paired_and_gets_nothing",
        |s| {
            s.tmux(&TMUX_PANES);
            let mut v = s.viewer();
            v.select();
            let text = v.ok(
                "user.send",
                json!({"target": "tmux", "pane": "%3", "dry": true}),
            )["text"]
                .as_str()
                .unwrap()
                .to_owned();
            open_tmux_list(&mut v);
            v.insert("proj");
            assert_eq!(tmux_ids(&mut v), ["%3"]);
            let mut panes = TMUX_PANES;
            panes[2].1 = "bash";
            s.tmux_panes(&panes);
            v.key("enter");
            v.until("the refusal and the list read again", |v| {
                v.all().contains("now runs `bash`")
                    && tmux_ids(v) == ["%3"]
                    && v.screen()
                        .iter()
                        .any(|row| !is_message(row) && row.contains("%3") && row.contains("bash"))
            });
            let all = v.all();
            assert!(all.contains("%3 ran `claude`"), "{all}");
            assert!(v.is_open());
            assert!(v.last().contains("proj"), "{:?}", v.last());
            v.settle();
            assert_eq!(s.sent(), []);
            assert_eq!(v.paired("tmux"), Value::Null);
            v.select_range(40, 60);
            v.key("down");
            v.key("enter");
            v.sent_to("%3 (bash)");
            assert_eq!(s.sent()[0].input, text);
            assert_eq!(v.paired("tmux"), "%3");
        },
    );
}

#[test]
fn in_tmux_a_changed_title_or_directory_alone_is_no_refusal() {
    isolated_in(
        Mux::Tmux,
        "in_tmux_a_changed_title_or_directory_alone_is_no_refusal",
        |s| {
            s.tmux(&TMUX_PANES);
            let mut v = s.viewer();
            v.select();
            open_tmux_list(&mut v);
            v.insert("proj");
            let mut panes = TMUX_PANES;
            panes[2].2 = "/srv/elsewhere";
            panes[2].3 = "Another task";
            s.tmux_panes(&panes);
            v.key("enter");
            v.sent_to("%3 (claude)");
            assert_eq!(v.paired("tmux"), "%3");
        },
    );
}

// Guards: what stays.

#[test]
fn guard_the_heading_finder_and_the_file_finder_still_open() {
    isolated(
        "guard_the_heading_finder_and_the_file_finder_still_open",
        |s| {
            let mut v = s.viewer();
            for kind in ["headings", "files"] {
                v.ok("prompt.open", json!({"kind": kind}));
                assert!(v.is_open(), "{kind}");
                v.key("esc");
                assert!(!v.is_open(), "{kind}");
            }
        },
    );
}

#[test]
fn guard_a_send_with_nothing_paired_lists_nothing_and_pastes_nothing() {
    isolated(
        "guard_a_send_with_nothing_paired_lists_nothing_and_pastes_nothing",
        |s| {
            s.zellij(&[pane(4, "claude", "/srv/proj", "Review")]);
            let mut v = s.viewer();
            v.select();
            let error = v.dispatch("user.send", json!({})).unwrap_err();
            assert_eq!(error["data"]["kind"], "send.no_target", "{error}");
            v.settle();
            assert_eq!(s.calls(), []);
        },
    );
}

#[test]
fn a_script_s_pairing_holds_when_a_pick_started_before_it_is_taken_back() {
    isolated(
        "a_script_s_pairing_holds_when_a_pick_started_before_it_is_taken_back",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            v.open_list();
            s.hold();
            v.key("enter");
            v.pairing("terminal_1");
            v.key("esc");
            s.release();
            v.all_ended();
            assert_eq!(v.paired("zellij"), "terminal_1");
            assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        },
    );
}

#[test]
fn a_later_pairing_that_succeeds_wins_over_an_earlier_one_that_ends_after_it() {
    isolated(
        "a_later_pairing_that_succeeds_wins_over_an_earlier_one_that_ends_after_it",
        |s| {
            s.zellij(&agents());
            let mut v = s.viewer();
            v.select();
            let text = v.rendered(None);
            v.open_list();
            s.hold_first();
            v.key("enter");
            v.until("the pick's list call", |_| s.first_is_held());
            let later = v.pairing("terminal_1");
            v.job_ended(&later);
            s.release_first();
            v.all_ended();
            assert_eq!(s.pasted(), [paste("terminal_2", &text)]);
            assert_eq!(v.paired("zellij"), "terminal_1");
        },
    );
}

// The heading over the columns.

/// The columns of a terminal that `text` takes: the wide characters
/// these tests use are the CJK ones.
fn cells(text: &str) -> usize {
    text.chars()
        .map(|c| {
            if ('\u{3000}'..='\u{9fff}').contains(&c) {
                2
            } else {
                1
            }
        })
        .sum()
}

/// The column of the screen that `part` of `row` starts at.
#[track_caller]
fn column(row: &str, part: &str) -> usize {
    let at = row
        .find(part)
        .unwrap_or_else(|| panic!("{part:?} not in {row:?}"));
    cells(&row[..at])
}

fn is_heading(row: &str) -> bool {
    row.trim_start().starts_with("pane ")
}

impl Viewer {
    /// The row of the screen that is the heading, and where it is.
    fn heading(&mut self) -> Option<(u16, String)> {
        let screen = self.screen();
        let at = screen.iter().position(|row| is_heading(row))?;
        Some((u16::try_from(at).unwrap(), screen[at].clone()))
    }

    fn resize(&mut self, width: u16, height: u16) {
        self.ok("view.resize", json!({"width": width, "height": height}));
    }

    /// The heading is the row right above the first of the list, and its
    /// names stand where the columns of `panes`, each `(id, command,
    /// directory, title)`, begin. Of those three the ones in `seen` are on
    /// the screen, in the heading and in every row.
    #[track_caller]
    fn assert_columns(&mut self, panes: &[(&str, &str, &str, &str)], seen: &[&str]) {
        let screen = self.screen();
        let (at, heading) = self
            .heading()
            .unwrap_or_else(|| panic!("no heading:\n{}", screen.join("\n")));
        let below = &screen[usize::from(at) + 1];
        assert!(id_in(below).is_some(), "{below:?} under {heading:?}");
        for &(id, command, directory, title) in panes {
            let row = self.row(id);
            assert_eq!(column(&heading, "pane"), column(&row, id), "{row:?}");
            for (name, part) in [
                ("command", command),
                ("directory", directory),
                ("title", title),
            ] {
                if seen.contains(&name) {
                    assert_eq!(
                        column(&heading, name),
                        column(&row, part),
                        "{name}:\n{heading}\n{row}"
                    );
                }
            }
        }
    }
}

/// Panes whose fields are of different lengths, one of them wide.
fn uneven() -> Vec<Value> {
    vec![
        pane(2, "claude --resume", "/srv/sub", "Orchestrator"),
        pane(4, "claude", "/srv/日本語のとても長い", "Review"),
        pane(5, "sh", "/a", "zebra"),
    ]
}

/// The columns after that of the id.
const ALL: [&str; 3] = ["command", "directory", "title"];

const UNEVEN: [(&str, &str, &str, &str); 3] = [
    ("terminal_2", "claude --resume", "/srv/sub", "Orchestrator"),
    ("terminal_4", "claude", "/srv/", "Review"),
    ("terminal_5", "sh", "/a", "zebra"),
];

#[test]
fn a_heading_names_the_columns_at_80_and_at_40_columns() {
    isolated("a_heading_names_the_columns_at_80_and_at_40_columns", |s| {
        s.zellij(&uneven());
        let mut v = s.viewer();
        v.resize(80, 24);
        v.select();
        v.ok(
            "user.send_pane",
            json!({"tool": "zellij", "pane": "terminal_4"}),
        );
        v.until("the pairing", |v| v.paired("zellij") == "terminal_4");
        v.open_list();
        v.assert_columns(&UNEVEN, &ALL);
        let (_, heading) = v.heading().unwrap();
        assert_eq!(
            heading.split_whitespace().collect::<Vec<_>>(),
            ["pane", "command", "directory", "title"]
        );
        for &(id, _, directory, title) in &UNEVEN {
            let row = v.row(id);
            assert!(row.contains(directory) && row.contains(title), "{row:?}");
        }
        v.resize(40, 24);
        // The pane column is as wide as `terminal_4 (paired)`.
        v.assert_columns(&UNEVEN, &["command"]);
        let (_, heading) = v.heading().unwrap();
        assert!(cells(heading.trim_end()) <= 40, "{heading:?}");
        v.resize(20, 24);
        let (_, heading) = v.heading().unwrap();
        assert!(heading.trim_end().ends_with('…'), "cut: {heading:?}");
    });
}

#[test]
fn a_long_command_and_directory_leave_the_other_columns_on_80() {
    isolated(
        "a_long_command_and_directory_leave_the_other_columns_on_80",
        |s| {
            let command = format!("claude {}", "x".repeat(60));
            let directory = format!("/{}/end", "d".repeat(60));
            s.zellij(&[
                pane(2, &command, "/srv/sub", "Orchestrator"),
                pane(4, "claude", &directory, "Review"),
                pane(5, "sh", "/a", "zebra"),
            ]);
            let mut v = s.viewer();
            v.resize(80, 24);
            v.select();
            v.open_list();
            v.assert_columns(
                &[
                    ("terminal_2", "claude x", "/srv/sub", "Orchestrator"),
                    ("terminal_4", "claude", "…", "Review"),
                    ("terminal_5", "sh", "/a", "zebra"),
                ],
                &ALL,
            );
            let row = v.row("terminal_4");
            assert!(row.contains("/end"), "the directory's end: {row:?}");
        },
    );
}

#[test]
fn the_heading_is_dim_in_every_theme_and_plain_without_colour() {
    isolated(
        "the_heading_is_dim_in_every_theme_and_plain_without_colour",
        |s| {
            s.zellij(&uneven());
            for name in pathlamp_theme::BUILTIN_THEMES {
                let mut v = s.viewer();
                let theme = pathlamp_theme::Theme::builtin(name).unwrap();
                v.view.view_mut().set_theme(theme);
                v.select();
                v.open_list();
                v.assert_columns(&UNEVEN, &ALL);
                let (at, _) = v.heading().unwrap();
                let heading = v.view.front_end().style_at(1, at).unwrap();
                // The second row of the list: not the selected one.
                let row = v.view.front_end().style_at(1, at + 2).unwrap();
                assert!(heading.fg.is_some(), "{name}: {heading:?}");
                assert_ne!(heading.fg, row.fg, "{name}");
                assert!(!heading.reverse && !heading.bold, "{name}: {heading:?}");
            }
            let mut v = s.viewer_without_colour();
            v.select();
            v.open_list();
            v.assert_columns(&UNEVEN, &ALL);
            let (at, _) = v.heading().unwrap();
            let heading = v.view.front_end().style_at(1, at).unwrap();
            assert_eq!(heading.fg, None, "{heading:?}");
            assert!(!heading.reverse, "{heading:?}");
        },
    );
}

#[test]
fn up_down_enter_and_a_click_never_take_the_heading() {
    isolated("up_down_enter_and_a_click_never_take_the_heading", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        let text = v.rendered(None);
        v.open_list();
        let (at, _) = v.heading().expect("a heading");
        for key in ["up", "up", "ctrl-p"] {
            v.key(key);
            assert_eq!(v.selected().as_deref(), Some("terminal_2"), "{key}");
        }
        let screen = v.screen();
        v.mouse(Mouse::Click {
            button: MouseButton::Left,
            col: 2,
            row: at,
        });
        v.settle();
        assert!(v.is_open());
        assert_eq!(v.screen(), screen);
        assert_eq!(s.pasted(), Vec::<Vec<String>>::new());
        v.insert("proj");
        v.key("up");
        assert_eq!(v.selected().as_deref(), Some("terminal_4"));
        v.key("enter");
        v.sent_to("terminal_4 (claude)");
        assert_eq!(s.pasted(), [paste("terminal_4", &text)]);
    });
}

#[test]
fn the_heading_stays_above_a_list_that_scrolls() {
    isolated("the_heading_stays_above_a_list_that_scrolls", |s| {
        let panes: Vec<Value> = (10..30)
            .map(|id| pane(id, "claude", "/srv/proj", "Review"))
            .collect();
        s.zellij(&panes);
        let mut v = s.viewer();
        v.select();
        v.open_list();
        let (at, _) = v.heading().expect("a heading");
        assert_eq!(v.rows().len(), 10, "it takes none of the list's rows");
        for _ in 0..19 {
            v.key("down");
        }
        assert_eq!(v.selected().as_deref(), Some("terminal_29"));
        assert_eq!(v.heading().expect("a heading").0, at);
        assert_eq!(v.rows().len(), 10);
    });
}

#[test]
fn without_rows_to_name_there_is_no_heading() {
    isolated("without_rows_to_name_there_is_no_heading", |s| {
        s.zellij(&[pane(3, "pathlamp", "/srv/own", "pathlamp")]);
        let mut v = s.viewer();
        v.select();
        v.ok("prompt.open", json!({"kind": "panes"}));
        v.until("the list to be read", |v| v.all().contains("no other pane"));
        assert_eq!(v.heading(), None);
        v.ok("prompt.abort", json!({}));
        s.panes(&outside());
        s.hold();
        v.ok("prompt.open", json!({"kind": "panes"}));
        assert!(v.all().contains("listing panes"), "{}", v.all());
        assert_eq!(v.heading(), None);
        s.release();
        v.listed();
        assert!(v.heading().is_some(), "{}", v.all());
        v.insert("qqq");
        assert_eq!(v.heading(), None);
    });
}

#[test]
fn in_a_low_screen_the_heading_goes_first() {
    isolated("in_a_low_screen_the_heading_goes_first", |s| {
        s.zellij(&s.five());
        let mut v = s.viewer();
        v.select();
        v.open_list();
        v.resize(80, 6);
        assert!(v.heading().is_some(), "{}", v.all());
        assert_eq!(v.rows().len(), 2, "{}", v.all());
        for (height, rows) in [(5, 1), (4, 1), (3, 1)] {
            v.resize(80, height);
            assert_eq!(v.heading(), None, "{height}: {}", v.all());
            assert_eq!(v.rows().len(), rows, "{height}: {}", v.all());
        }
    });
}

#[test]
fn the_other_finders_have_no_heading() {
    isolated("the_other_finders_have_no_heading", |s| {
        let mut v = s.viewer();
        std::fs::write(s.path("doc.md"), "# One\n\n## Two\n").unwrap();
        v.ok("doc.reload", json!({"path": v.document.clone()}));
        for kind in ["files", "headings"] {
            v.ok("prompt.open", json!({"kind": kind}));
            v.until("its list", |v| {
                v.all().contains(if kind == "files" {
                    "config.toml"
                } else {
                    "Two"
                })
            });
            assert_eq!(v.heading(), None, "{kind}: {}", v.all());
            v.ok("prompt.abort", json!({}));
        }
    });
}

// What lies under the prompt and its lists does not show through.

/// A long code block, a line of the document on every row of the screen,
/// with a heading over it for the heading finder.
fn filled() -> String {
    let code: String = (0..80)
        .map(|n| format!("fn filler_{n}() {{ let filler = \"{n}\"; }}\n"))
        .collect();
    format!("# One\n\n## Two\n\n```rust\n{code}```\n")
}

/// The rows at the bottom of the screen that the document is not seen
/// on, each with the styles of its cells.
fn over_the_document(v: &mut Viewer) -> Vec<(String, Vec<pathlamp_theme::Style>)> {
    let screen = v.screen();
    let top = screen
        .iter()
        .rposition(|row| row.contains("filler"))
        .map_or(0, |at| at + 1);
    (top..screen.len())
        .map(|y| {
            let y16 = u16::try_from(y).unwrap();
            let styles = (0..SIZE.width)
                .map(|x| v.view.front_end().style_at(x, y16).unwrap())
                .collect();
            (screen[y].clone(), styles)
        })
        .collect()
}

/// A viewer on [`filled`]; with `marked`, search matches, a selection and
/// the cursor line are where the finders' rows will be.
fn on_filled(s: &Scratch, colour: bool, marked: bool) -> Viewer {
    let mut v = if colour {
        s.viewer()
    } else {
        s.viewer_without_colour()
    };
    let text = filled();
    fs::write(s.path("doc.md"), &text).unwrap();
    v.ok("doc.reload", json!({"path": v.document.clone()}));
    if colour {
        v.until("the colours of the code", |v| {
            let screen = v.screen();
            let y = screen.iter().position(|row| row.contains("filler_1("));
            y.is_some_and(|y| {
                let y = u16::try_from(y).unwrap();
                (0..SIZE.width).any(|x| {
                    let style = v.view.front_end().style_at(x, y);
                    style.is_some_and(|style| style.fg.is_some())
                })
            })
        });
    }
    if marked {
        v.ok("search.start", json!({"pattern": "filler"}));
        v.ok("search.accept", json!({}));
        for _ in 0..27 {
            v.key("j");
        }
        v.select_range(0, text.len() - 5);
    } else {
        // A key takes the word of the reload off the message line.
        v.key("k");
        v.select_range(0, 5);
    }
    v
}

#[test]
fn what_is_under_the_finders_does_not_show_through() {
    isolated("what_is_under_the_finders_does_not_show_through", |s| {
        s.zellij(&agents());
        for colour in [true, false] {
            for (kind, listed) in [
                ("panes", "terminal_1"),
                ("files", "config.toml"),
                ("headings", "Two"),
                ("command", "view."),
            ] {
                let case = format!("{kind}, colour: {colour}");
                let [plain, marked] = [false, true].map(|marked| {
                    let mut v = on_filled(&s, colour, marked);
                    v.ok("prompt.open", json!({"kind": kind}));
                    if kind == "command" {
                        v.insert("view.");
                        v.ok("prompt.edit", json!({"action": "complete"}));
                    }
                    v.until("its rows", |v| {
                        let all = v.all();
                        all.contains(listed) && !all.contains("walking")
                    });
                    // The heading finder selects by the reading place.
                    if kind != "command" {
                        v.key("up");
                    }
                    over_the_document(&mut v)
                });
                assert!(plain.len() > 1, "{case}: {plain:?}");
                assert_eq!(marked.len(), plain.len(), "{case}");
                for (under, over) in marked.iter().zip(&plain) {
                    assert_eq!(under, over, "{case}: {:?}", under.0);
                }
                if kind != "command" {
                    // All but the prompt's own line. The candidates of a
                    // completion are reversed rows of their own.
                    let reversed = marked[..marked.len() - 1]
                        .iter()
                        .filter(|(_, styles)| styles[0].reverse)
                        .count();
                    assert_eq!(reversed, 1, "{case}");
                }
            }
        }
    });
}

// How wide the columns are.

impl Viewer {
    /// The command and the directory of the row of `id`, as they are
    /// shown: the row without its id and the `title`.
    #[track_caller]
    fn command_and_directory(&mut self, id: &str, title: &str) -> String {
        let row = words(&self.row(id));
        let shown = row
            .strip_prefix(id)
            .and_then(|rest| rest.strip_suffix(title));
        shown
            .unwrap_or_else(|| panic!("{id} … {title}: {row:?}"))
            .trim()
            .to_owned()
    }
}

#[test]
fn a_wide_screen_cuts_no_command_or_directory() {
    isolated("a_wide_screen_cuts_no_command_or_directory", |s| {
        let command = format!("claude --resume {}", "x".repeat(40));
        let directory = format!("/srv/{}/end", "d".repeat(50));
        s.zellij(&[pane(4, &command, &directory, "Review")]);
        let mut v = s.viewer();
        v.select();
        v.open_list();
        let row = v.row("terminal_4");
        assert!(row.contains(&command), "{row:?}");
        assert!(row.contains(&directory), "{row:?}");
        // Narrower, they are cut, and no further than the width asks.
        v.resize(100, 30);
        let row = v.row("terminal_4");
        assert!(row.contains('…') && row.ends_with("Review"), "{row:?}");
        assert!(cells(row.trim_end()) >= 90, "{row:?}");
    });
}

/// Panes that part in one place. Those that part in several, or by little
/// in a long text, can still look alike: their ids tell them apart.
#[test]
fn panes_that_part_in_one_place_are_not_shown_alike_on_a_narrow_screen() {
    isolated(
        "panes_that_part_in_one_place_are_not_shown_alike_on_a_narrow_screen",
        |s| {
            let tree = |name: &str| {
                format!(
                    "/srv/andreas/worktrees/shop-feature-{name}\
                     /services/payments-and-billing/src/main/java/com/example/shop/payments"
                )
            };
            let test = |name: &str| {
                format!(
                    "cargo test -p pathlamp-tui --features pictures --no-fail-fast \
                     --test pane_{name} -- --nocapture --test-threads=1"
                )
            };
            let cases = [
                // Two programs run by one interpreter.
                (
                    "node /usr/lib/node_modules/@openai/codex/bin/codex.js".to_owned(),
                    "/srv/a".to_owned(),
                    "node /usr/lib/node_modules/@anthropic-ai/claude-code/cli.js".to_owned(),
                    "/srv/a".to_owned(),
                    ["codex.js", "cli.js"],
                ),
                // Two worktrees with the same end.
                (
                    "claude".to_owned(),
                    tree("a"),
                    "claude".to_owned(),
                    tree("b"),
                    ["feature-a", "feature-b"],
                ),
                // Two commands that part far from where they begin.
                (
                    test("finder"),
                    "/srv/a".to_owned(),
                    test("filter"),
                    "/srv/a".to_owned(),
                    ["finder", "filter"],
                ),
            ];
            for (command, directory, other, elsewhere, tells) in cases {
                s.zellij(&[
                    pane(4, &command, &directory, "one"),
                    pane(5, &other, &elsewhere, "two"),
                ]);
                let mut v = s.viewer();
                v.resize(80, 24);
                v.select();
                v.open_list();
                let first = v.command_and_directory("terminal_4", "one");
                let second = v.command_and_directory("terminal_5", "two");
                assert_ne!(first, second);
                assert!(first.contains(tells[0]), "{first:?}");
                assert!(second.contains(tells[1]), "{second:?}");
            }
        },
    );
}

#[test]
fn a_directory_of_joined_emoji_widens_its_column_by_what_is_drawn() {
    isolated(
        "a_directory_of_joined_emoji_widens_its_column_by_what_is_drawn",
        |s| {
            // Each is two columns as a string and six drawn one character
            // after the other.
            let family = "👨\u{200d}👩\u{200d}👧".repeat(12);
            s.zellij(&[
                pane(4, "claude", &format!("/{family}/end"), "one"),
                pane(5, "claude", "/srv/a", "two"),
            ]);
            let mut v = s.viewer();
            v.resize(80, 24);
            v.select();
            v.open_list();
            let (_, heading) = v.heading().unwrap();
            assert!(heading.trim_end().ends_with("title"), "{heading:?}");
            assert!(v.row("terminal_5").contains("two"), "{}", v.all());
        },
    );
}

#[test]
fn a_long_row_leaves_the_titles_twelve_columns_on_80() {
    isolated("a_long_row_leaves_the_titles_twelve_columns_on_80", |s| {
        let command = format!("claude {}", "x".repeat(60));
        let directory = format!("/{}/end", "d".repeat(60));
        s.zellij(&[
            pane(2, &command, &directory, "abcdefghijklmnopqrstuvwxyz"),
            pane(4, "claude", "/srv/proj", "Review zebra"),
        ]);
        let mut v = s.viewer();
        v.resize(80, 24);
        v.select();
        for paired in ["terminal_4", "terminal_2"] {
            v.ok("user.send_pane", json!({"tool": "zellij", "pane": paired}));
            v.until("the pairing", |v| v.paired("zellij") == paired);
            v.open_list();
            let (_, heading) = v.heading().unwrap();
            assert!(column(&heading, "title") <= 67, "{heading:?}");
            let row = v.row("terminal_2");
            assert!(row.contains("abcdefghijk…"), "{row:?}");
            assert!(row.contains("/end"), "the directory's end: {row:?}");
            let row = v.row("terminal_4");
            assert!(row.trim_end().ends_with("Review zebra"), "{row:?}");
            v.ok("prompt.abort", json!({}));
        }
    });
}
