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

use pathlamp_core::Session;
use pathlamp_core::runtime::{Mouse, MouseButton};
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

    /// The lines every stub starts with: the call is recorded.
    fn record(&self, name: &str) -> String {
        format!(
            "#!/bin/sh\n\
             PATH=/usr/bin:/bin\n\
             d='{calls}'\n\
             n=$(ls \"$d\" | wc -l); n=$((n))\n\
             while [ -e \"$d/$n\" ] || ! mkdir \"$d/$n.tmp\" 2>/dev/null; do n=$((n+1)); done\n\
             for a in {name} \"$@\"; do printf '%s\\0' \"$a\"; done > \"$d/$n.tmp/args\"\n\
             cat > \"$d/$n.tmp/input\"\n\
             mv \"$d/$n.tmp\" \"$d/$n\"\n",
            calls = self.path("calls").display()
        )
    }

    /// What a stub does with its list call before it answers: waits
    /// while the file `hold` is there (at most some 8 s), and fails when
    /// `fail_list` is.
    fn before_list(&self) -> String {
        format!(
            "i=0; while [ -e '{hold}' ] && [ $i -lt 400 ]; do sleep 0.02; i=$((i+1)); done\n\
             if [ -e '{fail}' ]; then echo 'no session' >&2; exit 1; fi\n",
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
        assert_eq!(session.config_issues(), []);
        no_watch::unwatched(&mut session);
        let caps: Caps = detect(
            &|_| None,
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
        self.screen()
            .into_iter()
            .filter(|row| id_in(row).is_some() && !is_message(row))
            .collect()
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

    /// Whether a prompt with a list is open.
    fn is_open(&mut self) -> bool {
        self.dispatch(
            "prompt.edit",
            json!({"action": "select", "direction": "prev"}),
        )
        .is_ok()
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
            assert_eq!(ids, ["terminal_2", "terminal_4"]);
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
