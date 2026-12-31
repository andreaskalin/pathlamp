//! The view's clients as front ends of the core's main loop
//! (`pathlamp_core::runtime`): the loop owns the session and applies
//! every event; the client is told sizes, catches up after each
//! dispatch, and presents the view.
//!
//! * A resize attaches the size the client has now (`told` is only
//!   what the event said, see [`Client::current_size`]); every resize
//!   takes this path, whatever the old size was.
//!   A help whose key sheet has another number of columns at the new
//!   width is opened again ([`crate::help`]), and the client catches
//!   up as after a dispatch.
//! * After a dispatch a help the client did not ask for, or one whose
//!   columns no longer fit the width, is opened again first.
//! * After a dispatch the view takes up the layout options the
//!   session's configuration holds (`view.join_lines`), laying out
//!   again when one changed; and it is given the keys pending in the
//!   keymap, for its status line; and if `view.redraw` ran, the client does
//!   what a resize does at the size it has now, and the next present is
//!   a full one.
//! * Keys that resolve to commands report how those ran: a failure
//!   sets the status line's message, a success clears it, except that
//!   `term.mouse` refused because the session has no mouse to toggle
//!   (`--mouse=never`, no terminal) is not reported at all, and that
//!   `config.toggle` names the option and its new value, `sel.yank`
//!   says how much it copied, and following an external URL leaves
//!   what the policy told ([`crate::external`]), as `view.send` does what
//!   it told ([`crate::send`]).
//! * A key held down after it sent or picked a pane is dropped where it
//!   would do something else ([`crate::repeats`]).
//! * A definition, references, callers or callees asked before the
//!   project was indexed are noted with the `sym.index` job they wait
//!   for, and asked again when that job is done
//!   ([`crate::indexing`]). A definition followed in a file is, unless
//!   the reader pressed a key or used the mouse meanwhile; this is the
//!   first thing a dispatch does, so that its frame shows the answer. A
//!   list is filled in, unless it was left, once the view has followed
//!   the session.
//! * A markdown document shown is asked for its implicit links once
//!   per revision, and laid out again, keeping the view, in the turn
//!   that collects the detection job ([`crate::implicit`]).
//! * The diagrams, formulas and images of the document shown are asked for,
//!   at a resize too, and it is laid out again when a drawing has come
//!   ([`crate::drawings`]). What the terminal has answered is taken before
//!   that, and before a present.
//! * What a finished user command or hook said is told in the status
//!   line ([`crate::user_output`]); a send of `view.send` whose pane was
//!   refused opens the list of panes ([`crate::send`]). Any other job that
//!   the reader started and that failed shows its message, as a command
//!   does that fails at once ([`crate::failed_jobs`]).
//! * A reload of the document shown is told in the status line
//!   ([`crate::reload`]), and so is how a project search goes
//!   ([`crate::results`]), and which settings files of the project were
//!   left out ([`crate::left_out`]).
//! * A mouse gesture is answered by [`crate::mouse`]: a click or a
//!   wheel tick dispatches the commands it stands for at its cells,
//!   and reports them as a key's.
//! * A focus report changes nothing that is shown: it is remembered for
//!   the next click ([`crate::mouse`]).
//! * A paste ends a half-typed key sequence, and goes into the open
//!   prompt as `prompt.edit action=insert`, made one safe line of at
//!   most 64 KiB ([`crate::prompt::paste`]); with no prompt open it
//!   changes nothing else. A paste the terminal's decoder cut goes in
//!   the same way, and the status line says it was cut.
//! * A present takes the pictures of the formulas and images on the screen
//!   ([`crate::formulas`]), renders the view once and hands it to the
//!   client, which writes only what changed, or everything after a resume or
//!   resize.
//! * Between two frames the client sends the pictures of the last one.
//!
//! [`EventLoop`] and [`Event`] are the core's loop and events with the
//! view's client and size.

use std::io;

use pathlamp_core::command::Error;
use pathlamp_core::command::parse_command_string;
use pathlamp_core::runtime::{self, Again, FrontEnd, Mouse, Runtime};
use pathlamp_core::{Ran, Session};
use pathlamp_keymap::Key;
use pathlamp_layout::Glyphs;
use pathlamp_term::pictures::Next;
use pathlamp_term::suspend;
use serde_json::{Value, json};

use crate::redraw::Requested;
use crate::view::{self, ViewState};
use crate::{Client, Size};

/// The main loop, showing the view on a [`Client`].
pub type EventLoop = Runtime<Client>;

/// Everything the loop reacts to, with the view's [`Size`].
pub type Event = runtime::Event<Size>;

impl FrontEnd for Client {
    type Size = Size;

    /// # Panics
    ///
    /// When `session` was built without [`crate::register`] among its
    /// extensions: there is no view to show.
    fn resize(&mut self, session: &mut Session, told: Size) {
        take_answers(self, session);
        let size = self.current_size(told);
        view_of(session).attach(size);
        view_of(session).set_mouse(self.mouse());
        if crate::help::fit(session) {
            self.dispatched(session);
        } else {
            crate::drawings::refresh(session);
            // The marks are those of the cells shown, which are others now,
            // and a link focused may be on the screen no more.
            crate::search_marks::refresh(session);
            if !crate::selection::is_applied(view_of(session)) {
                sync_contexts(session);
            }
        }
    }

    fn drops(&mut self, session: &mut Session, key: Key) -> bool {
        crate::repeats::pressed(session, key)
    }

    fn keys_elapsed(&mut self, session: &mut Session) {
        crate::repeats::elapsed(session);
    }

    /// A command a key ran that failed shows its message; the next
    /// one that succeeds clears it. Nothing ran, nothing changes; and
    /// the mouse toggle refused for want of a mouse is nothing. Go to
    /// definition says two things of its own: that no name was found
    /// because the cursor is a line, and that a definition was
    /// followed before the project was indexed.
    fn keys_ran(&mut self, session: &mut Session, ran: &[Ran]) {
        crate::repeats::ran(session);
        let ran: Vec<Ran> = ran.iter().filter(|r| !no_mouse(r)).cloned().collect();
        let ran = ran.as_slice();
        let document = view_of(session).active().id().map(str::to_owned);
        crate::indexing::keys_ran(session, ran, document);
        let failed = ran
            .iter()
            .rev()
            .find_map(|(_, result)| result.as_ref().err());
        // A command typed at the prompt leaves what its key leaves.
        let said = as_typed(session, ran);
        if let Some(error) = failed {
            let at_start = session.current_location().is_some_and(|at| at.pos.col == 1);
            let view = view_of(session);
            let by_line = at_start && !view.cursor_applied;
            let message = if error.kind() == "sym.no_identifier" && by_line {
                NO_NAME_AT_LINE_START
            } else {
                error.message()
            };
            view.set_message(Some(message.to_owned()));
        } else if let Some(told) = followed_unindexed(&said) {
            view_of(session).set_message(Some(told));
        } else if told_by_follow(&said) {
            // `view.follow` told what there is to tell (`crate::link`).
        } else if sends(&said) {
            // It cleared the message, or was dropped (`crate::send`).
        } else if let Some(told) = toggled(&said) {
            view_of(session).set_message(Some(told));
        } else if let Some(told) = yanked(&said) {
            view_of(session).set_message(Some(told));
        } else if !ran.is_empty() {
            view_of(session).set_message(None);
        }
        // Last: a job that has ended already says so now.
        crate::failed_jobs::keys_ran(session, ran);
    }

    fn gesture(&mut self, session: &mut Session, mouse: Mouse) -> Option<bool> {
        let handled = crate::mouse::handle(self, session, mouse);
        if handled.is_some() {
            view_of(session).indexing.acted();
        }
        handled
    }

    fn focus(&mut self, session: &mut Session) {
        crate::mouse::focus_told(self, session);
    }

    /// A paste ends a half-typed key sequence, and goes into the open
    /// prompt ([`crate::prompt::paste`]); with none open it is dropped,
    /// and only the status line's pending keys change.
    fn paste(&mut self, session: &mut Session, text: String) -> Option<bool> {
        pasted(self, session, &text, false)
    }

    /// As [`paste`](Self::paste), and the status line says the paste
    /// was cut.
    fn paste_cut(&mut self, session: &mut Session, text: String) -> Option<bool> {
        pasted(self, session, &text, true)
    }

    fn unasked(&mut self, session: &mut Session) {
        crate::reload::automatic(session);
    }

    fn dispatched(&mut self, session: &mut Session) -> bool {
        view_of(session).set_mouse(self.mouse());
        catch_up(session, Some(self.coloured()));
        let requested = session
            .state_mut::<Requested>()
            .is_some_and(Requested::take);
        let requested = view_of(session).take_resized() || requested;
        let owed = std::mem::take(&mut view_of(session).owes_full);
        let told = view_of(session).size().expect("attached in resize");
        // What a redraw between commands owes is a full present, and the
        // terminal's size when it has changed; the view has taken the
        // size it had already, between the commands.
        if requested || (owed && self.current_size(told) != told) {
            FrontEnd::resize(self, session, told);
        }
        requested || owed
    }

    /// The cursor's source line, and its character or its row in the line.
    fn cursor(&mut self, session: &mut Session) -> Option<(usize, usize)> {
        let position = view_of(session).active().position()?;
        let within = position.offset.or(position.rows.cursor_row);
        Some((position.line, within.unwrap_or(0)))
    }

    fn prompt(&mut self, session: &mut Session) -> Option<u64> {
        crate::prompt::number(session)
    }

    fn overtaken(&mut self, session: &mut Session) {
        crate::prompt::leave(session);
    }

    /// The view catches up when anything happened that it has not seen
    /// ([`is_caught_up`]), else only tells where it is now, if it moved;
    /// and it takes the size it has again when a
    /// redraw or a resize was asked for, as a loop turn would; the
    /// terminal is asked for its size, and the screen painted anew, at
    /// the end of the request (`owes_full`).
    fn between_commands(session: &mut Session) {
        // The commands of a request are as if sent alone.
        view_of(session).paced.start();
        if is_caught_up(session) {
            tell_place(session);
        } else {
            catch_up(session, None);
        }
        let requested = session
            .state_mut::<Requested>()
            .is_some_and(Requested::take);
        let view = view_of(session);
        let resized = view.take_resized() || requested;
        if let (true, Some(size)) = (resized, view.size()) {
            view.owes_full = true;
            view.attach(size);
            if crate::help::fit(session) {
                catch_up(session, None);
            }
        }
    }

    fn present(&mut self, session: &mut Session, full: bool) -> io::Result<()> {
        take_answers(self, session);
        crate::formulas::refresh(session);
        let mouse = self.mouse();
        let view = view_of(session);
        view.set_mouse(mouse);
        let size = view.size().expect("attached in resize");
        let screen = view::render_screen(view, size);
        if let Some(title) = window_title(session) {
            self.set_title(&title)?;
        }
        if view_of(session).paced.next() {
            session.turn_again();
        }
        Client::present(self, screen, full)?;
        crate::prompt::drawn(session, size.height, size.width);
        Ok(())
    }

    fn between_frames(&mut self) -> io::Result<Again> {
        Ok(match self.send()? {
            Next::Now => Again::Now,
            Next::At(at) => Again::At(at),
            Next::Idle => Again::Idle,
        })
    }
}

/// Has the view know what the terminal of `client` has answered: in the resize
/// that a turn with an answer asks for (`view.redraw`), before it asks for
/// drawings, so that the turn starts the pictures the answer makes possible;
/// and before a frame, which is drawn for what the terminal is then.
fn take_answers(client: &mut Client, session: &mut Session) {
    let background = client.background_change();
    let view = view_of(session);
    if let Some(background) = background {
        view.set_background(background);
    }
    view.set_terminal(client.picture_terminal());
}

/// The window title: `pathlamp: <session name>`, and ` · <file name>`
/// of the current document after it. `None` when the option
/// `view.title` is off.
fn window_title(session: &mut Session) -> Option<String> {
    let wanted = session
        .dispatch("config.get", json!({ "name": "view.title" }))
        .ok()
        .and_then(|value| value.as_bool())
        .unwrap_or(true);
    if !wanted {
        return None;
    }
    let info = session.dispatch("session.info", json!({})).ok()?;
    let mut title = format!("pathlamp: {}", info["name"].as_str()?);
    if let Some(path) = info["current"].as_str() {
        let name = std::path::Path::new(path)
            .file_name()
            .map_or(path, |name| name.to_str().unwrap_or(path));
        title.push_str(" · ");
        title.push_str(name);
    }
    Some(title)
}

/// A paste, `cut` by the terminal's decoder or not: it ends a
/// half-typed key sequence and goes into the open prompt
/// ([`crate::prompt::paste`]). Returns what [`FrontEnd::paste`] does.
fn pasted(client: &mut Client, session: &mut Session, text: &str, cut: bool) -> Option<bool> {
    let pending = !session.pending_keys().is_empty();
    session.reset_keys();
    if !crate::prompt::paste(session, text, cut) {
        return pending.then(|| client.dispatched(session));
    }
    view_of(session).indexing.acted();
    Some(client.dispatched(session))
}

/// What the view has caught up with of what it does not hold itself, to
/// tell whether it has to again.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Seen {
    /// The events published ([`pathlamp_core::command::Bus::published`]):
    /// a document closed or reloaded, a job done.
    events: u64,
    /// The options set (`Session::config_changes`).
    options: u64,
    /// The columns of the document, which the help is made for.
    width: u16,
}

impl Seen {
    fn now(session: &mut Session) -> Seen {
        Seen {
            events: session.registry().bus().published(),
            options: session.config_changes(),
            width: view_of(session).document_width(),
        }
    }
}

/// Whether [`catch_up`] would find nothing to do, but for [`tell_place`]
/// and the search marks, which only a frame shows
/// ([`crate::search_marks`]): no event, option or width it has not seen, the session's location followed, and the key
/// contexts, the pending keys and the follow state as they are. Asked
/// between the commands of one request, where most commands leave nothing
/// and a catch-up costs many times what they do. A part of [`catch_up`]
/// that begins to read something else has to be told of here.
fn is_caught_up(session: &mut Session) -> bool {
    let seen = Seen::now(session);
    let generation = session.generation();
    let following = session.follow_state();
    if !crate::prompt::is_applied(session) {
        return false;
    }
    let pending = session.pending_keys();
    let clears = session.search_trail().clears;
    let view = view_of(session);
    view.caught_up == Some(seen)
        && !view.area().opened.is_cleared(clears)
        && view.shown == Some(generation)
        && view.pending == pending
        && crate::following::is_known(view, following)
        && view.hints_applied == view.active().hints.is_some()
        && view.ask_applied == view.question.is_some()
        && crate::selection::is_applied(view)
        && !crate::record::leaves_changed(view)
}

/// Brings the view up to date with what the session just ran, and tells
/// the session where the view is: after a command, and between two
/// commands of one request or keys fed in one call, so that each is run
/// as if sent alone. `coloured` says whether token colours are wanted;
/// `None` leaves them to the next full catch-up.
///
/// A view that waits for the match being typed in a reloaded text
/// ([`crate::search_mode::waits`]) stays as it is, and catches up with all
/// of it later.
fn catch_up(session: &mut Session, coloured: Option<bool>) {
    let awaited = session.search_awaited();
    view_of(session).searching = awaited;
    if crate::search_mode::waits(session) {
        return;
    }
    // Before anything is taken: what comes meanwhile is seen next time.
    let seen = Seen::now(session);
    view_of(session).caught_up = Some(seen);
    crate::opened::clear(session);
    crate::closed::refresh(session);
    crate::indexing::reask(session);
    crate::help::fit(session);
    view::follow(session);
    crate::reading::refresh(session);
    crate::prompt::give_back(session);
    crate::indexing::fill(session);
    view::follow_config(session);
    crate::format::refresh(session);
    crate::implicit::refresh(session);
    crate::marks::refresh(session);
    crate::drawings::refresh(session);
    crate::reload::refresh(session);
    crate::reload::unwatched(session);
    crate::reload::parse_failed(session);
    crate::user_output::refresh(session);
    crate::failed_jobs::refresh(session);
    if let Some(coloured) = coloured {
        crate::tokens::refresh(session, coloured);
    }
    crate::toc::refresh(session);
    crate::indexing::refresh(session);
    crate::following::refresh(session);
    crate::search_marks::refresh(session);
    crate::results::refresh(session);
    crate::prompt::refresh(session);
    crate::send::refresh(session);
    // After whatever tells how far a walk is.
    crate::left_out::refresh(session);
    // Before the session is told: the end of the cursor mode with the place.
    crate::column::leave_unfocused(session);
    tell_place(session);
    crate::record::leave_changed(session);
    sync_contexts(session);
    let pending = session.pending_keys();
    view_of(session).set_pending(pending);
}

/// Makes the session's key contexts those of what the view shows.
fn sync_contexts(session: &mut Session) {
    // Hints sit on top of the pane layer's entry, which pops only its
    // own: lift them off while the panes sync, put them back after.
    crate::external::release(session);
    crate::prompt::release(session);
    crate::hints::release(session);
    crate::selection::release(session);
    let help = view_of(session).help_focused();
    let mut panes = std::mem::take(&mut view_of(session).panes);
    panes.sync_context(session, help);
    view_of(session).panes = panes;
    crate::selection::apply(session);
    crate::hints::apply(session);
    crate::prompt::apply(session);
    crate::external::apply(session);
}

/// What a view that moved, and nothing else, owes: the session is told
/// where it is, and the breadcrumbs and the current row of the history pane
/// are those of its line. Nothing when it stands where it was.
fn tell_place(session: &mut Session) {
    report_view(session);
    crate::history::refresh(session);
    crate::breadcrumbs::refresh(session);
}

/// Tells the session where the view is when it has moved since the
/// session was last told (`nav.update`: cursor line, rows and horizontal scroll), so
/// that a jump leaves a location that records the view and going back
/// restores it, whatever command or key made the jump. What the session
/// holds is left alone while the view stays where it is, so a client
/// that reports for itself is not overwritten.
pub(crate) fn report_view(session: &mut Session) {
    let view = view_of(session);
    let Some(position) = view.active().position() else {
        return;
    };
    let told = view.reported;
    if told == Some(position) {
        return;
    }
    let here = crate::away::location(session);
    let view = view_of(session);
    let same = told.is_some_and(|told| told.same_lines(position));
    if same && !view.is_told(position, &here) {
        view.reported = Some(position);
        view.screens.place_told();
        return;
    }
    let params = view.place_to_tell(position, &here);
    let _ = session.dispatch("nav.update", params);
    crate::away::agree(session);
}

/// `ran` with a last command that ran a line typed at the `:` prompt
/// replaced by that line and its answer: what stays on the message line is
/// decided by the command that was typed, as by the command of a key.
fn as_typed(session: &mut Session, ran: &[Ran]) -> Vec<Ran> {
    let mut said = ran.to_vec();
    if let Some(last) = said.last_mut()
        && last.1.is_ok()
        && last.0.split_whitespace().next() == Some("prompt.accept")
        && let Some((line, answer)) = crate::prompt::take_typed(session)
    {
        *last = (line, Ok(answer));
    }
    said
}

/// Whether a command is `term.mouse` refused because the session has no
/// mouse to toggle: `--mouse=never` (1004) or no terminal entered
/// (1006).
fn no_mouse((command, result): &Ran) -> bool {
    command.split_whitespace().next() == Some("term.mouse")
        && matches!(result, Err(error)
            if matches!(error.kind(), "term.mouse_never" | "term.no_terminal"))
}

/// What 1002 `sym.no_identifier` reads while the column cursor is off and
/// the session's cursor is the start of the line: the reader chose a line
/// and no character, which the command cannot know.
const NO_NAME_AT_LINE_START: &str = "no identifier at the line's start: use the cursor mode";

/// What is said of a definition followed on an answer that was not
/// complete.
const FOLLOWED_UNINDEXED: &str = "not indexed yet: there may be more definitions";

/// What is said when a key's last command was a `sym.definition` that
/// followed its one candidate on an answer that was not complete: the
/// reader is at a definition, and there may be others. The answer says
/// what it waits for: the index, or the providers still looking.
fn followed_unindexed(ran: &[Ran]) -> Option<String> {
    let (command, Ok(result)) = ran.last()? else {
        return None;
    };
    if command.split_whitespace().next() != Some("sym.definition")
        || result["followed"] != true
        || result["complete"] != false
    {
        return None;
    }
    let waiting: Vec<&str> = result["waiting_for"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if waiting.is_empty() || waiting.contains(&"index") {
        return Some(FOLLOWED_UNINDEXED.to_owned());
    }
    Some(format!(
        "{} still looking: there may be more definitions",
        waiting.join(" and ")
    ))
}

/// Whether a key's last command followed a link and told of it in the message
/// line, which then stays: any follow of an external URL, and a follow of an
/// image by the view (`view.follow`, or a hint typed), which `nav.follow`
/// alone says nothing of.
fn told_by_follow(ran: &[Ran]) -> bool {
    let Some((command, Ok(result))) = ran.last() else {
        return false;
    };
    let by_the_view = matches!(
        command.split_whitespace().next(),
        Some("view.follow" | "hints.type")
    );
    result["kind"] == "external" || (result["kind"] == "image" && by_the_view)
}

/// Whether a key's last command was `view.send`, which sees to the message
/// line itself.
fn sends(ran: &[Ran]) -> bool {
    matches!(ran.last(), Some((command, _))
        if command.split_whitespace().next() == Some("view.send"))
}

/// What a key's last command toggled, when it was `config.toggle`: the
/// option and its new value, as `view.line_numbers: on`.
fn toggled(ran: &[Ran]) -> Option<String> {
    let (command, Ok(value)) = ran.last()? else {
        return None;
    };
    let (method, params) = parse_command_string(command).ok()?;
    (method == "config.toggle").then_some(())?;
    let name = params["name"].as_str()?;
    let state = if value.as_bool()? { "on" } else { "off" };
    Some(format!("{name}: {state}"))
}

/// What a key's last command copied, when it was `sel.yank`: how much.
fn yanked(ran: &[Ran]) -> Option<String> {
    let (command, Ok(sent)) = ran.last()? else {
        return None;
    };
    (command.split_whitespace().next()? == "sel.yank").then_some(())?;
    crate::yank::message(sent)
}

fn view_of(session: &mut Session) -> &mut ViewState {
    session
        .state_mut::<ViewState>()
        .expect("the session has the view extension (pathlamp_tui::register)")
}

/// What a client of the view does with its loop before running it.
pub trait Viewing {
    /// Opens the file at `path` in the session (`doc.open`) and has the
    /// view, laid out with `glyphs`, follow it. The next frame shows it.
    fn open(&mut self, path: &str, glyphs: Glyphs) -> Result<(), Error>;

    /// The view the client shows.
    fn view_mut(&mut self) -> &mut ViewState;

    /// Makes every resume from a suspend a [`runtime::Event::Resize`]
    /// with the size read again, then a [`runtime::Event::Resumed`]: a
    /// full redraw at the current size. For the terminal client.
    fn redraw_on_resume(&self);
}

impl Viewing for EventLoop {
    fn open(&mut self, path: &str, glyphs: Glyphs) -> Result<(), Error> {
        let session = self.session_mut();
        // Before the first open, so what that file's `doc.opened` hook
        // comes to reaches the status line too.
        crate::user_output::subscribe(session);
        session.dispatch("doc.open", json!({ "path": path }))?;
        view_of(session).glyphs = glyphs;
        view::follow_config(session);
        view::follow(session);
        crate::reading::refresh(session);
        crate::breadcrumbs::refresh(session);
        crate::tokens::listen(self);
        crate::indexing::listen(self);
        crate::toc::subscribe(self.session_mut());
        crate::implicit::subscribe(self.session_mut());
        crate::reload::subscribe(self.session_mut());
        crate::closed::subscribe(self.session_mut());
        crate::reload::unwatched(self.session_mut());
        crate::reload::parse_failed(self.session_mut());
        crate::left_out::refresh(self.session_mut());
        crate::implicit::refresh(self.session_mut());
        crate::drawings::refresh(self.session_mut());
        let coloured = self.front_end().coloured();
        crate::tokens::refresh(self.session_mut(), coloured);
        crate::toc::refresh(self.session_mut());
        // The first key may be typed before anything else runs.
        sync_contexts(self.session_mut());
        Ok(())
    }

    fn view_mut(&mut self) -> &mut ViewState {
        view_of(self.session_mut())
    }

    fn redraw_on_resume(&self) {
        let sender = self.sender();
        suspend::set_redraw(Some(Box::new(move |size| {
            // The loop is gone when sending fails: nothing to redraw.
            let _ = sender.send(Event::Resize(Size {
                width: size.cols,
                height: size.rows,
            }));
            let _ = sender.send(Event::Resumed);
            Ok(())
        })));
    }
}
