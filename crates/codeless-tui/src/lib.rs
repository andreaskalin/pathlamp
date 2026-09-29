//! The terminal front-end: the event loop that owns the session, the
//! view commands, and the clients that show the view.
//!
//! * [`view`]: the view state, a slot in the session's registry that
//!   the `view.*` commands work on, registered with [`register`] through
//!   `Session::with_extensions`; and the one function that renders it
//!   into a ratatui buffer.
//! * [`client`]: where frames go. The terminal client draws through
//!   `codeless_term::frame`; the virtual client draws the same bytes into
//!   memory and records every redraw, for tests and headless mode.
//! * `motion`: the `view.scroll` and `view.goto` commands.
//! * `cursor`: `view.cursor`, the current line.
//! * `status`: the status line, the last row of the screen.
//! * `redraw`: `view.redraw`, a full redraw on demand.
//! * `style`: theme styles into ratatui cell styles and back.
//! * [`event_loop`]: one channel of [`Event`]s, applied in arrival
//!   order, with one redraw per batch.
//!
//! ratatui is used for its buffer and its diffing only, never for a
//! backend: only `codeless-term` writes escape sequences.

pub mod client;
mod cursor;
pub mod event_loop;
pub mod input;
mod motion;
mod redraw;
mod status;
mod style;
pub mod view;

pub use client::{Client, Redraw};
pub use event_loop::{Event, EventLoop, Turn};
pub use view::{Size, ViewState, register};
