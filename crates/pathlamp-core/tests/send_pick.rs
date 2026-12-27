//! A send whose pane is picked from a list ([`PaneSend`]): one job that
//! checks the pane against its row, pairs with it and pastes, and can be
//! taken back until the check has passed.
//!
//! `zellij` is a stub. Each test runs again in a process of its own whose
//! environment is made from nothing, with the stub's directory as the
//! whole of `PATH`: no multiplexer of the machine can be reached.

#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_core::{PaneJob, PaneRow, PaneSend, SendEnv, Session, listed_panes};
use serde_json::{Value, json};

/// Set in the process of its own, to the scratch directory.
const SCRATCH: &str = "PATHLAMP_TEST_SEND_PICK";

const TIMEOUT: Duration = Duration::from_secs(20);

/// Runs `body`, the test `name`, in a process of its own with nothing
/// in its environment but what is set here.
fn isolated(name: &str, body: impl FnOnce(Scratch)) {
    if let Some(dir) = std::env::var_os(SCRATCH) {
        body(Scratch { dir: dir.into() });
        return;
    }
    let temp = tempfile::Builder::new()
        .prefix("pathlamp-send-pick-")
        .tempdir()
        .unwrap();
    let dir = fs::canonicalize(temp.path()).unwrap();
    fs::create_dir(dir.join("bin")).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--nocapture"])
        .env_clear()
        .env(SCRATCH, &dir)
        .env("HOME", &dir)
        .env("PATH", dir.join("bin"))
        .env("ZELLIJ", "0")
        .current_dir(&dir)
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success() && stdout.contains("1 passed"),
        "{name}, in its own process:\n{stdout}\n{stderr}"
    );
}

struct Scratch {
    dir: PathBuf,
}

impl Scratch {
    /// A stub `zellij` that lists `terminal_2` running `claude` and
    /// `terminal_4` running `codex`, `before` run before the list is
    /// given and `paste` for every other call, which leaves `pasted`.
    fn zellij(&self, before: &str, paste: &str) {
        let pane = |id: u64, command: &str, cwd: String| json!({"id": id, "title": "t", "pane_command": command, "pane_cwd": cwd});
        let panes = json!([
            pane(2, "claude", self.dir.join("work").display().to_string()),
            pane(4, "codex", "/srv".to_owned()),
        ]);
        fs::write(self.dir.join("panes.json"), panes.to_string()).unwrap();
        let path = self.dir.join("bin/zellij");
        let script = format!(
            "#!/bin/sh\ncd '{}'\nif [ \"$2\" = list-panes ]; then\n{before}\n\
             /bin/cat panes.json; exit 0; fi\n: > pasted\n{paste}\n",
            self.dir.display()
        );
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn has(&self, name: &str) -> bool {
        self.dir.join(name).exists()
    }

    fn until(&self, name: &str) {
        let give_up = Instant::now() + TIMEOUT;
        while !self.has(name) {
            assert!(Instant::now() < give_up, "no {name}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

const HELD: &str = "while [ -e hold ]; do /bin/sleep 0.02; done";

/// What the client keeps between the commands of a prompt.
#[derive(Default)]
struct Picker {
    send: Option<PaneSend>,
    job: Option<PaneJob>,
    row: Option<PaneRow>,
}

/// Stand-ins for the client: a selection, and a prompt's two steps.
fn client(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Picker::default())?;
    let spec = |name| CommandSpec::new(name, Layer::View, Stability::Unstable, "A stand-in.");
    registry.register(spec("sel.get"), |_: NoParams| {
        Ok::<_, Error>(json!({"range": {"start": {"line": 3}}, "text": "fn main() {}"}))
    })?;
    registry.register_with_context(
        spec("test.list"),
        |ctx: &mut Context<'_, Picker>, _: NoParams| {
            let send = PaneSend::prepare(ctx, None)?;
            let job = send.list(ctx.registry_mut())?;
            let picker = ctx.state_mut();
            picker.send = Some(send);
            picker.job = Some(job);
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        spec("test.pick"),
        |ctx: &mut Context<'_, Picker>, _: NoParams| {
            let picker = ctx.state_mut();
            let send = picker.send.take().expect("listed");
            let row = picker.row.take().expect("a row");
            let job = send.send_to(ctx.registry_mut(), &row)?;
            ctx.state_mut().job = Some(job);
            Ok::<_, Error>(Empty {})
        },
    )
}

fn job(session: &mut Session) -> PaneJob {
    session
        .state_mut::<Picker>()
        .and_then(|picker| picker.job.take())
        .expect("a job")
}

fn list(session: &mut Session) -> Vec<PaneRow> {
    session.dispatch("test.list", json!({})).unwrap();
    let job = job(session);
    let result = session.wait_job(job.id(), Some(TIMEOUT)).unwrap();
    listed_panes(&result).unwrap()
}

/// A session that reads the environment of this process.
fn session() -> Session {
    let mut session = Session::with_extensions(&[client]);
    session
        .state_mut::<SendEnv>()
        .unwrap()
        .install(Box::new(|name| std::env::var_os(name)));
    session
}

/// Lists the panes and starts the send to the first.
fn pick(session: &mut Session) -> PaneJob {
    let row = list(session).swap_remove(0);
    session.state_mut::<Picker>().unwrap().row = Some(row);
    session.dispatch("test.pick", json!({})).unwrap();
    job(session)
}

fn paired(session: &mut Session) -> Value {
    session
        .dispatch("user.send_pane", json!({"tool": "zellij"}))
        .unwrap()["pane"]
        .clone()
}

#[test]
fn the_list_gives_rows_with_the_directory_as_it_is_shown() {
    isolated(
        "the_list_gives_rows_with_the_directory_as_it_is_shown",
        |s| {
            s.zellij("", "");
            let mut session = session();
            let rows = list(&mut session);
            let row = |id: &str, command: &str, directory: &str| PaneRow {
                id: id.to_owned(),
                command: command.to_owned(),
                directory: directory.to_owned(),
                title: "t".to_owned(),
                paired: false,
            };
            assert_eq!(
                rows,
                [
                    row("terminal_2", "claude", "~/work"),
                    row("terminal_4", "codex", "/srv")
                ]
            );
            assert_eq!(listed_panes(&json!({"exit": 1})), None);
        },
    );
}

#[test]
fn a_pick_pairs_and_pastes_in_one_job() {
    isolated("a_pick_pairs_and_pastes_in_one_job", |s| {
        s.zellij("", "");
        let mut session = session();
        let job = pick(&mut session);
        let sent = session.wait_job(job.id(), Some(TIMEOUT)).unwrap();
        assert_eq!(sent["status"], "sent to terminal_2 (claude)", "{sent}");
        assert!(s.has("pasted"));
        assert_eq!(paired(&mut session), "terminal_2");
    });
}

#[test]
fn a_pick_taken_back_before_its_check_neither_pairs_nor_pastes() {
    isolated(
        "a_pick_taken_back_before_its_check_neither_pairs_nor_pastes",
        |s| {
            s.zellij(HELD, "");
            let mut session = session();
            let row = list(&mut session).swap_remove(0);
            session.state_mut::<Picker>().unwrap().row = Some(row);
            fs::write(s.dir.join("hold"), "").unwrap();
            session.dispatch("test.pick", json!({})).unwrap();
            let job = job(&mut session);
            assert!(job.withdraw(), "in time");
            fs::remove_file(s.dir.join("hold")).unwrap();
            let error = session.wait_job(job.id(), Some(TIMEOUT)).unwrap_err();
            assert_eq!(error.kind(), "job.cancelled", "{error:?}");
            assert!(!s.has("pasted"));
            assert_eq!(paired(&mut session), Value::Null);
        },
    );
}

#[test]
fn a_pick_whose_check_has_passed_cannot_be_taken_back() {
    isolated("a_pick_whose_check_has_passed_cannot_be_taken_back", |s| {
        s.zellij("", HELD);
        fs::write(s.dir.join("hold"), "").unwrap();
        let mut session = session();
        let job = pick(&mut session);
        s.until("pasted");
        assert!(!job.withdraw(), "too late");
        assert_eq!(paired(&mut session), "terminal_2", "paired by the check");
        fs::remove_file(s.dir.join("hold")).unwrap();
        let sent = session.wait_job(job.id(), Some(TIMEOUT)).unwrap();
        assert_eq!(sent["status"], "sent to terminal_2 (claude)", "{sent}");
    });
}

#[test]
fn a_paste_that_cannot_start_is_an_error_and_keeps_the_pairing() {
    isolated(
        "a_paste_that_cannot_start_is_an_error_and_keeps_the_pairing",
        |s| {
            s.zellij("[ -e listed ] && /bin/rm bin/zellij; : > listed", "");
            let mut session = session();
            let job = pick(&mut session);
            let error = session.wait_job(job.id(), Some(TIMEOUT)).unwrap_err();
            assert_eq!(error.kind(), "user.program_missing", "{error:?}");
            assert_eq!(paired(&mut session), "terminal_2");
        },
    );
}

#[test]
fn a_pairing_started_after_the_pick_is_the_one_that_stays() {
    isolated(
        "a_pairing_started_after_the_pick_is_the_one_that_stays",
        |s| {
            s.zellij("", HELD);
            let mut session = session();
            let job = pick(&mut session);
            let handle = session
                .dispatch("user.send_pane", json!({"tool": "zellij", "pane": "4"}))
                .unwrap();
            let pairing = handle["job"].as_str().unwrap();
            session.wait_job(pairing, Some(TIMEOUT)).unwrap();
            session.wait_job(job.id(), Some(TIMEOUT)).unwrap();
            assert_eq!(paired(&mut session), "terminal_4");
        },
    );
}
