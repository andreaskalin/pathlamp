//! The viewer: `pathlamp FILE` on a terminal.
//!
//! 1. The capabilities come from the overrides and the environment;
//!    the glyph set is theirs (`caps.glyphs`). They become the
//!    process's (`term.caps`), and unless `--no-query` was given, or
//!    `TERM` names a terminal not worth asking (`query::asks_on`), the
//!    query batch is armed: it goes out before the first frame, and the
//!    replies upgrade them (`pathlamp_term::query`). The built-in theme
//!    for the background (`caps.background`: `--background`, else the
//!    OSC 11 reply, else dark) is the view's; a reply that comes after
//!    the first frame changes it from the next frame on.
//! 2. The session has core's, the terminal's and the view's commands.
//!    Unless `--no-socket` was given, the control socket is bound
//!    (`serve --headless` builds the same server) before the first file
//!    is opened, so that the hooks of its `doc.opened` get
//!    `PATHLAMP_SOCKET` and `PATHLAMP_SESSION`; requests from it wait
//!    for the loop and run there beside the keys. A socket that cannot
//!    be bound leaves the viewer running with a message in the status
//!    line; a session name already in use, or not a plain file name, is
//!    a refusal to start, reported before a file that cannot be opened.
//!    Without `--session` the name is made from the project folder of
//!    the first file, `NAME-2` when it is taken ([`serve::bind`]).
//!    Every exit before the terminal is entered removes the socket file,
//!    under the name `session.rename` last gave it.
//!    The document is opened into the view before the terminal is
//!    touched, so a file that cannot be read is reported on a terminal
//!    left as it was, like `pathlamp render` reports it. A place given
//!    on the command line (`+N`, `+/PATTERN`, `FILE:LINE`) is then
//!    applied with the commands `view.goto` (a line, `+G`) and
//!    `search.start` with `search.accept` (a pattern), and a
//!    pattern that does not compile is a usage error, also before the
//!    terminal is touched.
//!    With `-F` on standard input or a pipe the decision is taken here too,
//!    before the terminal is entered ([`print_pipe_if_it_fits`]).
//! 3. The terminal is entered, with mouse reporting on unless the
//!    capabilities have no mouse or the option `term.mouse` (`--mouse`)
//!    is `never`, and on the alternate screen unless the capabilities
//!    have none or the option `term.alternate_screen` (`-X`) is false,
//!    in which case pathlamp draws in place and leaves its last frame
//!    on the main screen, and with bracketed paste only when the
//!    capabilities have it (`pathlamp_term::lifecycle::configure`); the
//!    input thread started (a resize
//!    since the size was read is then caught up with), every
//!    resume from a suspend made a full redraw, and a `foreground` user
//!    command given the terminal through a handover
//!    ([`pathlamp_core::Handoff`]) that leaves and enters it the same
//!    way, with the input thread paused meanwhile; then the event loop
//!    runs until the session is closed (`q`, or `session.close`).
//! 4. A batch still out is waited for (until its deadline at most),
//!    then, still in raw mode, a moment of quiet from the terminal
//!    (`pathlamp_term::input::quiesce`, half a second at most); the
//!    terminal is left, input nobody read is discarded, and the
//!    socket removed: no reply or key typed ahead reaches the shell.
//!    A panic, `SIGTERM` or `SIGHUP` restores the terminal through the
//!    same routine (`pathlamp_term::lifecycle`).

use std::io;
use std::thread::ThreadId;
use std::time::Duration;

use pathlamp_command::{Bus, Error};
use pathlamp_core::wire::encode;
use pathlamp_core::{Handoff, Handover, Session};
use pathlamp_platform::spawn::end_listed;
use pathlamp_platform::tty::{self, Size as TtySize};
use pathlamp_rpc::{Error as SocketError, Handle, Server};
use pathlamp_term::ColorMode;
use pathlamp_term::query::{self, Query};
use pathlamp_term::{lifecycle, mouse, suspend, title};
use pathlamp_tui::{Client, Event, EventLoop, Size, Viewing, input};
use serde_json::{Value, json};

use crate::opening::Target;
use crate::render;
use crate::serve::{self, LoopSink};
use crate::term_commands;

/// The document of the files named on the command line.
const LIST_ID: &str = "results:args";

/// Whether the viewer listens on a control socket, and as which session.
pub enum Socket {
    Off,
    /// Named, else by the project folder ([`serve::bind`]).
    On(Option<String>),
}

impl Socket {
    pub fn new(no_socket: bool, session: Option<String>) -> Socket {
        if no_socket {
            Socket::Off
        } else {
            Socket::On(session)
        }
    }
}

/// The bound socket, and the handle that removes its file, under the
/// name it has then, on the way out.
struct Bound {
    server: Server,
    handle: Handle,
}

/// What the socket came to: bound, left out with a message for the
/// status line, or a name taken.
enum Binding {
    Bound(Bound),
    Off,
    Failed(String),
}

/// Views the file at `path`; returns the exit status: 0 when the viewer
/// was quit, 1 when the file could not be opened (the error object goes
/// to stderr as JSON). `query` is the deadline for the terminal's
/// replies, or `None` to ask nothing (`--no-query`). With a `target` the
/// view opens at that place; a pattern that is not a regular expression
/// is a usage error, status 2. A `list` of `(text, target)` entries, the
/// files named on the command line when there are several, is the
/// `results:args` document behind `path`, which is its first.
pub fn run(
    path: &str,
    target: Option<Target>,
    list: &[(String, String)],
    socket: Socket,
    query: Option<Duration>,
    color: ColorMode,
) -> io::Result<i32> {
    let report = term_commands::detected();
    let caps = report.caps.clone();
    let term = std::env::var("TERM").ok();
    let term = term.as_deref().filter(|term| !term.is_empty());
    match query.filter(|_| query::asks_on(term, tty::vt_console())) {
        Some(timeout) => query::arm(report, Query::standard(), timeout),
        None => query::skip(report),
    }
    let glyphs = render::layout_glyphs(caps.glyphs);
    let background = caps.background;
    let size = tty::size()?;
    let mut session = term_commands::loop_session();
    mouse::allow(caps.mouse && uses_mouse(&mut session));
    title::allow(caps.title && writes_title(&mut session));
    lifecycle::configure(
        caps.alternate_screen && uses_alternate_screen(&mut session),
        caps.bracketed_paste,
    );
    // With a socket, what [`guard_removal`] registers takes its place.
    lifecycle::on_signal_exit(end_listed);
    let bus = session.registry().bus().clone();
    let mut event_loop = EventLoop::new(
        session,
        Client::terminal(caps),
        Size {
            width: size.cols,
            height: size.rows,
        },
    );
    event_loop.view_mut().set_background(background);
    // Bound before the first file is opened, so that the hooks of its
    // `doc.opened` have the socket, as every later run does.
    let bound = match bind(&socket, path, &mut event_loop, bus) {
        Err(error)
            if matches!(
                error,
                SocketError::AlreadyRunning { .. } | SocketError::InvalidName { .. }
            ) =>
        {
            crate::say("pathlamp", &error);
            return Ok(1);
        }
        Err(error) => Binding::Failed(format!("no control socket: {error}")),
        Ok(None) => Binding::Off,
        Ok(Some(bound)) => Binding::Bound(bound),
    };
    let (mut bound, message) = match bound {
        Binding::Bound(bound) => {
            guard_removal(&bound.handle);
            (Some(bound), None)
        }
        Binding::Off => (None, None),
        Binding::Failed(message) => (None, Some(message)),
    };
    if let Some(status) = open(
        &mut event_loop,
        path,
        target,
        list,
        glyphs,
        size.rows,
        color,
    ) {
        // The loop first, which lets go of a request that came in
        // meanwhile, then the server, which removes the socket file.
        drop(event_loop);
        drop(bound);
        return status;
    }
    if let Some(message) = message {
        event_loop.view_mut().set_message(Some(message));
    }
    #[cfg(debug_assertions)]
    debug_picture(&mut event_loop);
    #[cfg(debug_assertions)]
    debug_failing_enter();
    if let Err(error) = lifecycle::enter() {
        // What was taken before it failed. The loop first, as above.
        let _ = lifecycle::leave();
        drop(event_loop);
        drop(bound);
        return Err(error);
    }
    let shown = show(event_loop, size);
    suspend::set_redraw(None);
    query::settle();
    pathlamp_term::input::quiesce();
    let left = lifecycle::leave();
    let discarded = pathlamp_term::input::discard();
    if let Some(bound) = bound.as_mut()
        && !bound.server.shutdown()
    {
        crate::say(
            "pathlamp",
            &format!(
                "the socket at {} did not stop accepting; leaving it behind",
                bound.server.path().display()
            ),
        );
    }
    shown.and(left).and(discarded).map(|()| 0)
}

/// Test builds: with `PATHLAMP_DEBUG_FAIL_ENTER` set, entering the terminal
/// fails once it has raw mode and has written what it writes.
#[cfg(debug_assertions)]
fn debug_failing_enter() {
    if std::env::var_os("PATHLAMP_DEBUG_FAIL_ENTER").is_some() {
        lifecycle::fail_once(lifecycle::Fails::TakeOver);
    }
}

/// Test builds: puts the picture that `PATHLAMP_DEBUG_PICTURE` names in the
/// document, `COLSxROWS+X+Y:WIDTHxHEIGHT:PATH`, its size in cells, its place
/// in the document area, its size in pixels and a PNG.
#[cfg(debug_assertions)]
fn debug_picture(event_loop: &mut EventLoop) {
    let Ok(told) = std::env::var("PATHLAMP_DEBUG_PICTURE") else {
        return;
    };
    let read = || {
        let (room, rest) = told.split_once(':')?;
        let (pixels, path) = rest.split_once(':')?;
        let room: Vec<u16> = numbers(room)?;
        let pixels: Vec<u32> = numbers(pixels)?;
        let ([cols, rows, x, y], [width, height]) = (&room[..], &pixels[..]) else {
            return None;
        };
        let png = std::fs::read(path).ok()?;
        Some(pathlamp_tui::Room {
            picture: pathlamp_term::pictures::Picture::new(png, *width, *height),
            x: i32::from(*x),
            y: i32::from(*y),
            cols: *cols,
            rows: *rows,
        })
    };
    let room = read().expect("PATHLAMP_DEBUG_PICTURE is COLSxROWS+X+Y:WIDTHxHEIGHT:PATH");
    event_loop.view_mut().set_rooms(vec![room]);
}

#[cfg(debug_assertions)]
fn numbers<T: std::str::FromStr>(text: &str) -> Option<Vec<T>> {
    text.split(['x', '+']).map(|n| n.parse().ok()).collect()
}

/// Opens `path` (behind the `results:args` document of `list` when
/// there are several files) and puts the view at `target`, then, on
/// standard input or one pipe, takes the `-F` decision. `None` when the viewer is
/// to run; else the exit status: 1 for a file that cannot be opened,
/// its error on stderr, 2 for a pattern that does not compile, and that
/// of printing a pipe that fits.
fn open(
    event_loop: &mut EventLoop,
    path: &str,
    target: Option<Target>,
    list: &[(String, String)],
    glyphs: pathlamp_layout::Glyphs,
    rows: u16,
    color: ColorMode,
) -> Option<io::Result<i32>> {
    let opened = if list.is_empty() {
        Ok(())
    } else {
        open_first_of(event_loop.session_mut(), list)
    };
    if let Err(error) = opened.and_then(|()| event_loop.open(path, glyphs)) {
        return Some(crate::write_text(&mut io::stderr(), &(encode(&error) + "\n")).map(|()| 1));
    }
    if let Some(target) = target
        && let Err(message) = place(event_loop, &target)
    {
        return Some(crate::usage_error(&message));
    }
    if list.is_empty() {
        return print_pipe_if_it_fits(event_loop, rows, color);
    }
    None
}

/// How often a stream held up by `-F` is read again.
const PIPE_POLL: Duration = Duration::from_millis(100);

/// `-F` on the current document when that is standard input or a pipe
/// (`term.quit_if_one_screen`): waits, with no
/// bound as `less` does, until the stream has ended or its rendering
/// is a screen (`rows` lines) or more, reading what has arrived with
/// `doc.reload` every `PIPE_POLL`. A stream that ended with at
/// most `rows - 1` lines is printed as `pathlamp render` prints a file,
/// from the document the session holds (the stream is not read
/// again) and the exit status is 0; `None` when the option is off, the
/// document is no stream, or
/// the rendering is a screen or more, or cannot be made: the viewer
/// then runs on what the session holds, and the terminal was not
/// touched.
fn print_pipe_if_it_fits(
    event_loop: &mut EventLoop,
    rows: u16,
    color: ColorMode,
) -> Option<io::Result<i32>> {
    let session = event_loop.session_mut();
    let wanted = session
        .dispatch("config.get", json!({ "name": "term.quit_if_one_screen" }))
        .ok()?;
    if wanted != json!(true) {
        return None;
    }
    let path = session.dispatch("doc.info", Value::Null).ok()?["path"].clone();
    let path = path.as_str()?;
    let width = usize::from(tty::size().ok()?.cols);
    let mut caps = term_commands::detected().caps;
    let glyphs = render::layout_glyphs(caps.glyphs);
    loop {
        // Asked before the reload, so that what ended it is in it.
        let complete =
            session.dispatch("doc.info", json!({ "path": path })).ok()?["complete"].as_bool()?;
        session
            .dispatch("doc.reload", json!({ "path": path }))
            .ok()?;
        let rendered = render::render_current(session, width, glyphs).ok()?;
        if rendered.lines.len() >= usize::from(rows) {
            return None;
        }
        if complete {
            break;
        }
        std::thread::sleep(PIPE_POLL);
    }
    let (depth, _sequences) = render::output_depth(color, caps.color);
    let rendered = match depth {
        None => render::render_current(session, width, glyphs),
        Some(depth) => {
            caps.color = depth;
            render::render_file_styled(session, path, width, glyphs, &caps)
        }
    };
    Some(match rendered {
        Ok(rendered) => crate::print_lines(path, &rendered).map(|()| 0),
        Err(error) => crate::write_text(&mut io::stderr(), &(encode(&error) + "\n")).map(|()| 1),
    })
}

/// Makes the `results:args` document of `list` current and follows its
/// first entry, so the history is the list, then the first file.
fn open_first_of(session: &mut Session, list: &[(String, String)]) -> Result<(), Error> {
    session.open_list(LIST_ID, list);
    let links = session.dispatch("doc.links", json!({}))?;
    let first = links["links"][0]["id"].clone();
    session.dispatch("nav.follow", json!({ "link": first }))?;
    Ok(())
}

/// Puts the view of the open document at `target`: the cursor on the
/// line, as `view.goto target=line` does, or on the last line (`+G`).
/// A pattern becomes the current search, as `search.start` and
/// `search.accept` make it, so `n` and `N` continue it; with no match
/// the view stays at the top and the status line says so. A directory has
/// no place to open at. The error is the message of a pattern that does
/// not compile.
fn place(event_loop: &mut EventLoop, target: &Target) -> Result<(), String> {
    let session = event_loop.session_mut();
    let info = session.dispatch("doc.info", Value::Null).ok();
    if info.is_none_or(|info| info["kind"] == "directory") {
        return Ok(());
    }
    match target {
        Target::End => {
            let _ = session.dispatch("view.goto", json!({ "target": "line" }));
        }
        Target::Line { line, .. } => {
            let _ = session.dispatch("view.goto", json!({ "target": "line", "value": line }));
        }
        Target::Pattern(pattern) => {
            let found = session
                .dispatch(
                    "search.start",
                    json!({ "pattern": pattern, "mode": "regex", "direction": "forward" }),
                )
                .map_err(|error| format!("+/{pattern}: {}", error.message()))?;
            if found["match"].is_null() {
                let _ = session.dispatch("search.abort", Value::Null);
                event_loop
                    .view_mut()
                    .set_message(Some(format!("pattern not found: {pattern}")));
            } else {
                let _ = session.dispatch("search.accept", Value::Null);
                pathlamp_tui::view::follow(session);
            }
        }
    }
    Ok(())
}

/// Whether the option `term.mouse` lets the viewer use the mouse: not
/// `never`.
fn uses_mouse(session: &mut Session) -> bool {
    session
        .dispatch("config.get", json!({ "name": "term.mouse" }))
        .is_ok_and(|value| value != "never")
}

/// Whether the option `term.alternate_screen` (`-X`) lets the viewer use
/// the alternate screen; read once, when the viewer starts.
fn uses_alternate_screen(session: &mut Session) -> bool {
    session
        .dispatch("config.get", json!({ "name": "term.alternate_screen" }))
        .is_ok_and(|value| value != false)
}

/// Whether the option `view.title` lets the viewer write the window
/// title; read once, when the viewer starts.
fn writes_title(session: &mut Session) -> bool {
    session
        .dispatch("config.get", json!({ "name": "view.title" }))
        .is_ok_and(|value| value != false)
}

/// Binds the socket of the session `socket` names, else the default
/// name made from the project folder of `file` (standard input: of the
/// working directory), handing its lines to `event_loop`; `None` when
/// there is to be no socket.
fn bind(
    socket: &Socket,
    file: &str,
    event_loop: &mut EventLoop,
    bus: Bus,
) -> Result<Option<Bound>, SocketError> {
    let Socket::On(name) = socket else {
        return Ok(None);
    };
    let file = (file != crate::opening::STDIN).then_some(file);
    let sink = LoopSink(event_loop.sender());
    let server = serve::bind(name.as_deref(), file, sink, bus, event_loop.session_mut())?;
    let handle = server.handle();
    Ok(Some(Bound { server, handle }))
}

/// Removes the socket file, under the name it has then, on the exits
/// that do not return here: a panic of the calling (main) thread, and
/// `SIGTERM`, `SIGHUP`, `SIGINT` or `SIGQUIT`, which
/// `pathlamp_term::lifecycle` answers by restoring the terminal,
/// running this cleanup, which also ends the gits that still run, and
/// ending the process. A file that is no longer this
/// session's is left alone. The panic cleanup goes through
/// `lifecycle::on_panic`, not a hook of its own: chaining to the hook
/// before would end at the default hook, which writes the panic's
/// message to the terminal raw; lifecycle's hook writes it sanitised.
fn guard_removal(handle: &Handle) {
    let socket = handle.clone();
    lifecycle::on_signal_exit(move || {
        end_listed();
        socket.remove();
    });
    let socket = handle.clone();
    let main = std::thread::current().id();
    lifecycle::on_panic(move || remove_on_panic(&socket, main));
}

/// Removes the socket file of `socket` when the panicking thread, the
/// caller, is `main`: a panic there unwinds out of the viewer. A panic
/// in any other thread (a job, whose panic is caught and reported, or a
/// watcher, which just ends) leaves the viewer running, and so its
/// socket file in place for `pathlamp ctl`. A panic that aborts the
/// process instead leaves the file stale, and the next viewer to bind
/// the name replaces it.
fn remove_on_panic(socket: &Handle, main: ThreadId) {
    if std::thread::current().id() == main {
        socket.remove();
    }
}

/// Runs `event_loop`, laid out for the terminal size `read` at start,
/// on the entered terminal until the session closes. A resize before
/// the input thread listened is caught by reading the size again once
/// it does.
fn show(mut event_loop: EventLoop, read: TtySize) -> io::Result<()> {
    input::spawn(event_loop.sender())?;
    let now = tty::size()?;
    if now != read {
        let _ = event_loop.sender().send(Event::Resize(Size {
            width: now.cols,
            height: now.rows,
        }));
    }
    event_loop.redraw_on_resume();
    install_handover(&mut event_loop);
    event_loop.run().map(drop)
}

/// Lets a `foreground` user command have the terminal: the answer to a
/// question that is still open is waited for, until its timeout at most
/// (`pathlamp_term::query::settle`), the replies on their way are read and
/// dropped (`pathlamp_term::input::quiesce`),
/// the input thread stops reading so that every key reaches the
/// program, and the terminal is given back through the one restore
/// routine; after the program it is taken over again, the input thread
/// reads on, and the loop redraws in full at the size read again, as
/// after a resume. A failure to give the terminal back runs nothing.
fn install_handover(event_loop: &mut EventLoop) {
    let sender = event_loop.sender();
    let handover: Handover = Box::new(move |program| {
        query::settle();
        pathlamp_term::input::quiesce();
        pathlamp_term::input::pause();
        let left = lifecycle::leave();
        if left.is_ok() {
            program();
        }
        let entered = lifecycle::enter();
        pathlamp_term::input::resume();
        let size = tty::size()?;
        // The loop is gone when sending fails: nothing to redraw.
        let _ = sender.send(Event::Resize(Size {
            width: size.cols,
            height: size.rows,
        }));
        let _ = sender.send(Event::Resumed);
        left.and(entered)
    });
    if let Some(slot) = event_loop.session_mut().state_mut::<Handoff>() {
        slot.install(Some(handover));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc::Sender;
    use std::thread;

    use pathlamp_rpc::client::Client;
    use serde_json::json;
    use tempfile::TempDir;

    use super::*;

    /// A server in `dir` that answers every request with `"alive"`.
    fn server(dir: &TempDir) -> Server {
        let path = dir.path().join("panic.sock");
        let sink = |line: String, reply: Sender<String>| {
            let request: Value = serde_json::from_str(&line).unwrap_or_default();
            let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": "alive"});
            let _ = reply.send(response.to_string());
            true
        };
        Server::bind(&path, sink).expect("bind")
    }

    // Each test registers the real cleanup, which stays for the rest of
    // the run: it removes its socket file only on a panic of the test's
    // own thread, and every registered cleanup runs on every panic.

    #[test]
    fn a_panic_in_another_thread_leaves_the_socket_file() {
        let dir = TempDir::new().unwrap();
        let mut server = server(&dir);
        let handle = server.handle();
        guard_removal(&handle);
        let worker = thread::spawn(|| panic!("a worker panics"));
        assert!(worker.join().is_err(), "the worker did not panic");
        assert!(handle.path().exists(), "the socket file was removed");
        let mut client = Client::connect(&handle.path()).expect("connect");
        let answer = client.call("session.info", json!({})).expect("call");
        assert_eq!(answer, Ok(json!("alive")));
        server.shutdown();
    }

    #[test]
    fn a_panic_on_the_main_thread_removes_the_socket_file() {
        let dir = TempDir::new().unwrap();
        let mut server = server(&dir);
        let handle = server.handle();
        guard_removal(&handle);
        let panicked = std::panic::catch_unwind(|| panic!("the viewer panics"));
        assert!(panicked.is_err(), "the main thread did not panic");
        assert!(!handle.path().exists(), "the socket file is still there");
        server.shutdown();
    }
}
