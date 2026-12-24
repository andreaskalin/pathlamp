//! The client catches up between the commands of one request
//! (`Session::set_between_commands`): before each request of a batch but
//! the first, and not for a request alone, which the client's loop
//! catches up with. What a client's view makes of it is tested in
//! `pathlamp-tui`.

use std::cell::Cell;
#[cfg(unix)]
use std::cell::RefCell;

use pathlamp_core::Session;
#[cfg(unix)]
use pathlamp_core::config_files::{ConfigSpec, load};
#[cfg(unix)]
use pathlamp_core::jobs::State;
use pathlamp_core::wire::handle_line;
use serde_json::json;

thread_local! {
    /// How often the client caught up on this test's thread.
    static CALLS: Cell<usize> = const { Cell::new(0) };
}

fn calls(line: &str) -> usize {
    let mut session = Session::new();
    session.set_between_commands(|_| CALLS.with(|calls| calls.set(calls.get() + 1)));
    CALLS.with(|calls| calls.set(0));
    handle_line(&mut session, line);
    CALLS.with(Cell::get)
}

#[test]
fn a_client_catches_up_between_the_requests_of_a_batch() {
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.ping"});
    assert_eq!(calls(&json!([ping, ping, ping]).to_string()), 2);
}

#[test]
fn a_request_alone_leaves_the_catching_up_to_the_loop() {
    let ping = json!({"jsonrpc": "2.0", "id": 1, "method": "rpc.ping"});
    assert_eq!(calls(&ping.to_string()), 0);
    assert_eq!(calls(&json!([ping]).to_string()), 0);
}

#[cfg(unix)]
thread_local! {
    /// How deep [`wait_for_the_next`] is in itself now, and was at most.
    static DEPTH: Cell<(usize, usize)> = const { Cell::new((0, 0)) };
    /// The jobs waited for: those whose lines may be running now.
    static WAITED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The job started last that runs and was not waited for; it now is.
#[cfg(unix)]
fn next_running(session: &Session) -> Option<String> {
    let waited = |job: &String| WAITED.with_borrow(|waited| waited.contains(job));
    let (job, ..) = session
        .jobs_as_known()
        .into_iter()
        .rfind(|(job, _, state)| *state == State::Running && !waited(job))?;
    WAITED.with_borrow_mut(|waited| waited.push(job.clone()));
    Some(job)
}

/// A client between whose commands the program started last ends.
#[cfg(unix)]
fn wait_for_the_next(session: &mut Session) {
    let Some(job) = next_running(session) else {
        return;
    };
    let (depth, most) = DEPTH.get();
    DEPTH.set((depth + 1, most.max(depth + 1)));
    let _ = session.wait_job(&job, Some(std::time::Duration::from_secs(20)));
    DEPTH.set((depth, DEPTH.get().1));
}

/// A user command that prints itself: each run ends between the lines of
/// the one before it, whose follow-up is not done. The nesting stops, and
/// the runs go on from the loop's turns.
#[cfg(unix)]
#[test]
fn a_command_that_runs_itself_between_its_lines_does_not_nest_without_end() {
    use std::os::unix::fs::PermissionsExt;

    const RUNS: usize = 30;
    let tmp = tempfile::Builder::new()
        .prefix("pathlamp-between-commands-")
        .tempdir()
        .unwrap();
    let count = tmp.path().join("count");
    let program = tmp.path().join("r");
    let script = format!(
        "#!/bin/sh\necho x >> '{0}'\n[ $(wc -l < '{0}') -ge {RUNS} ] || echo user.r\necho rpc.ping\n",
        count.display()
    );
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let config = tmp.path().join("config.toml");
    let declared = format!(
        "[commands.r]\nrun = \"{}\"\nstdout = \"commands\"\n",
        program.display()
    );
    std::fs::write(&config, declared).unwrap();
    let spec = ConfigSpec {
        file: Some(config),
        ..ConfigSpec::default()
    };
    let mut session = Session::with_config(&[], load(spec));
    session.set_between_commands(wait_for_the_next);

    session.dispatch("user.r", json!({})).unwrap();
    while let Some(job) = next_running(&session) {
        session.wait_job(&job, None).unwrap();
    }
    let runs = std::fs::read_to_string(&count).unwrap().lines().count();
    assert_eq!(runs, RUNS);
    let (_, most) = DEPTH.get();
    assert!((1..=8).contains(&most), "{most} deep");
}
