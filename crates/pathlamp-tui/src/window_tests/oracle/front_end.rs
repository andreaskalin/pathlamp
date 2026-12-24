//! The view's clients as front ends of the core's main loop
//! (`pathlamp_core::runtime`): the loop owns the session and applies
//! every event; the client is told sizes, catches up after each
//! dispatch, and presents the view.
//!
//! * A resize attaches the size the client has now (`told` is only
//!   what the event said, see [`Client::current_size`]); every resize
//!   takes this path, whatever the old size was.
//!   A help whose key sheet has another number of columns at the new
//!   width is opened again ([`crate::window_tests::oracle::help`]), and the client catches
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
//!   what the policy told ([`crate::window_tests::oracle::external`]).
//! * A definition or references asked before the project was indexed
//!   is noted with the `sym.index` job it waits for, and asked again
//!   when that job is done, unless the reader pressed a key or used the
//!   mouse meanwhile ([`crate::window_tests::oracle::indexing`]); this is the first thing a
//!   dispatch does, so that its frame shows the answer.
//! * A markdown document shown is asked for its implicit links once
//!   per revision, and laid out again, keeping the view, in the turn
//!   that collects the detection job ([`crate::window_tests::oracle::implicit`]).
//! * A mouse gesture is answered by [`crate::window_tests::oracle::mouse`]: a click or a
//!   wheel tick dispatches the commands it stands for at its cells,
//!   and reports them as a key's.
//! * A present renders the view once and hands it to the client, which
//!   writes only what changed, or everything after a resume or resize.
//!
//! [`EventLoop`] and [`Event`] are the core's loop and events with the
//! view's client and size.

use std::io;

use pathlamp_core::command::Error;
use pathlamp_core::runtime::{self, FrontEnd, Mouse, Runtime};
use pathlamp_core::{Ran, Session};
use pathlamp_layout::Glyphs;
use pathlamp_term::suspend;
use serde_json::{Value, json};

use crate::window_tests::oracle::redraw::Requested;
use crate::window_tests::oracle::view::{self, ViewState};
use crate::window_tests::oracle::{Client, Size};

/// The main loop, showing the view on a [`Client`].
pub type EventLoop = Runtime<Client>;

/// Everything the loop reacts to, with the view's [`Size`].
pub type Event = runtime::Event<Size>;

impl FrontEnd for Client {
    type Size = Size;

    /// # Panics
    ///
    /// When `session` was built without [`crate::window_tests::oracle::register`] among its
    /// extensions: there is no view to show.
    fn resize(&mut self, session: &mut Session, told: Size) {
        let size = self.current_size(told);
        view_of(session).attach(size);
        view_of(session).set_mouse(self.mouse());
        if crate::window_tests::oracle::help::fit(session) {
            self.dispatched(session);
        }
    }

    /// A command a key ran that failed shows its message; the next
    /// one that succeeds clears it. Nothing ran, nothing changes; and
    /// the mouse toggle refused for want of a mouse is nothing. Go to
    /// definition says two things of its own: that no name was found
    /// because the cursor is a line, and that a definition was
    /// followed before the project was indexed.
    fn keys_ran(&mut self, session: &mut Session, ran: &[Ran]) {
        let ran: Vec<Ran> = ran.iter().filter(|r| !no_mouse(r)).cloned().collect();
        let ran = ran.as_slice();
        let document = view_of(session).active().id().map(str::to_owned);
        crate::window_tests::oracle::indexing::keys_ran(session, ran, document);
        let failed = ran
            .iter()
            .rev()
            .find_map(|(_, result)| result.as_ref().err());
        if let Some(error) = failed {
            let view = view_of(session);
            let message = if error.kind() == "sym.no_identifier" && !view.cursor_applied {
                NO_NAME_AT_LINE_START
            } else {
                error.message()
            };
            view.set_message(Some(message.to_owned()));
        } else if let Some(told) = followed_unindexed(ran) {
            view_of(session).set_message(Some(told));
        } else if external(ran) {
            // The external URL policy told what it did (`crate::window_tests::oracle::external`).
        } else if let Some(told) = toggled(ran) {
            view_of(session).set_message(Some(told));
        } else if let Some(told) = yanked(ran) {
            view_of(session).set_message(Some(told));
        } else if !ran.is_empty() {
            view_of(session).set_message(None);
        }
    }

    fn gesture(&mut self, session: &mut Session, mouse: Mouse) -> Option<bool> {
        let handled = crate::window_tests::oracle::mouse::handle(self, session, mouse);
        if handled.is_some() {
            view_of(session).indexing.forget();
        }
        handled
    }

    fn dispatched(&mut self, session: &mut Session) -> bool {
        view_of(session).set_mouse(self.mouse());
        crate::window_tests::oracle::indexing::reask(session);
        crate::window_tests::oracle::help::fit(session);
        view::follow(session);
        view::follow_config(session);
        crate::window_tests::oracle::implicit::refresh(session);
        crate::window_tests::oracle::tokens::refresh(session, self.coloured());
        crate::window_tests::oracle::toc::refresh(session);
        crate::window_tests::oracle::indexing::refresh(session);
        crate::window_tests::oracle::search_marks::refresh(session);
        report_view(session);
        crate::window_tests::oracle::breadcrumbs::refresh(session);
        crate::window_tests::oracle::column::leave_unfocused(session);
        // Hints sit on top of the pane layer's entry, which pops only its
        // own: lift them off while the panes sync, put them back after.
        crate::window_tests::oracle::external::release(session);
        crate::window_tests::oracle::prompt::release(session);
        crate::window_tests::oracle::hints::release(session);
        crate::window_tests::oracle::selection::release(session);
        let help = view_of(session).help_focused();
        let mut panes = std::mem::take(&mut view_of(session).panes);
        panes.sync_context(session, help);
        view_of(session).panes = panes;
        crate::window_tests::oracle::selection::apply(session);
        crate::window_tests::oracle::hints::apply(session);
        crate::window_tests::oracle::prompt::apply(session);
        crate::window_tests::oracle::external::apply(session);
        let pending = session.pending_keys();
        view_of(session).set_pending(pending);
        let requested = session
            .state_mut::<Requested>()
            .is_some_and(Requested::take);
        let requested = view_of(session).take_resized() || requested;
        if requested {
            let told = view_of(session).size().expect("attached in resize");
            FrontEnd::resize(self, session, told);
        }
        requested
    }

    fn present(&mut self, session: &mut Session, full: bool) -> io::Result<()> {
        let mouse = self.mouse();
        let view = view_of(session);
        view.set_mouse(mouse);
        if let Some(background) = self.background_change() {
            view.set_background(background);
        }
        let size = view.size().expect("attached in resize");
        let screen = view::render_screen(view, size);
        Client::present(self, screen, full)
    }
}

/// Tells the session where the view is when it has moved since the
/// session was last told (`nav.update`: cursor line, top line and horizontal scroll), so
/// that a jump leaves a location that records the view and going back
/// restores it, whatever command or key made the jump. What the session
/// holds is left alone while the view stays where it is, so a client
/// that reports for itself is not overwritten.
fn report_view(session: &mut Session) {
    let view = view_of(session);
    let Some(position) = view.active().position() else {
        return;
    };
    if view.reported == Some(position) {
        return;
    }
    view.active_mut().left = None;
    let told = view.reported.replace(position);
    let params = match told.filter(|told| told.same_place(position)) {
        Some(_) => position.view_params(),
        None => position.params(),
    };
    let _ = session.dispatch("nav.update", params);
}

/// Whether a command is `term.mouse` refused because the session has no
/// mouse to toggle: `--mouse=never` (1004) or no terminal entered
/// (1006).
fn no_mouse((command, result): &Ran) -> bool {
    command.split_whitespace().next() == Some("term.mouse")
        && matches!(result, Err(error)
            if matches!(error.kind(), "term.mouse_never" | "term.no_terminal"))
}

/// What 1002 `sym.no_identifier` reads while the column cursor is off:
/// the session's cursor is then the start of the line, which the
/// command cannot know.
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

/// Whether a key's last command followed a link to an external URL:
/// the policy has set the message line then, and it stays.
fn external(ran: &[Ran]) -> bool {
    matches!(ran.last(), Some((_, Ok(result))) if result["kind"] == "external")
}

/// What a key's last command toggled, when it was `config.toggle`: the
/// option and its new value, as `view.line_numbers: on`.
fn toggled(ran: &[Ran]) -> Option<String> {
    let (command, Ok(value)) = ran.last()? else {
        return None;
    };
    let mut words = command.split_whitespace();
    (words.next()? == "config.toggle").then_some(())?;
    let name = words.find_map(|word| word.strip_prefix("name="))?;
    let state = if value.as_bool()? { "on" } else { "off" };
    Some(format!("{name}: {state}"))
}

/// What a key's last command copied, when it was `sel.yank`: how much.
fn yanked(ran: &[Ran]) -> Option<String> {
    let (command, Ok(sent)) = ran.last()? else {
        return None;
    };
    (command.split_whitespace().next()? == "sel.yank").then_some(())?;
    crate::window_tests::oracle::yank::message(sent)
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
        session.dispatch("doc.open", json!({ "path": path }))?;
        view_of(session).glyphs = glyphs;
        view::follow_config(session);
        view::follow(session);
        crate::window_tests::oracle::breadcrumbs::refresh(session);
        crate::window_tests::oracle::tokens::listen(self);
        crate::window_tests::oracle::indexing::listen(self);
        crate::window_tests::oracle::toc::subscribe(self.session_mut());
        crate::window_tests::oracle::implicit::subscribe(self.session_mut());
        crate::window_tests::oracle::implicit::refresh(self.session_mut());
        let coloured = self.front_end().coloured();
        crate::window_tests::oracle::tokens::refresh(self.session_mut(), coloured);
        crate::window_tests::oracle::toc::refresh(self.session_mut());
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
