//! The terminal front-end: the view commands, and the clients that show
//! the view as front ends of the core's main loop.
//!
//! * [`view`]: the view state, a slot in the session's registry that
//!   the `view.*` commands work on, registered with [`register`] through
//!   `Session::with_extensions`; and the one function that renders it
//!   into a ratatui buffer.
//! * [`client`]: where frames go. The terminal client draws through
//!   `pathlamp_term::frame`; the virtual client draws the same bytes into
//!   memory and records every redraw, for tests and headless mode.
//! * `motion`: the `view.scroll` and `view.goto` commands.
//! * `hscroll`: the `view.hscroll` command.
//! * `record`: the `view.record` command, the record view of a table row.
//! * `wrap`: the `view.wrap` command, wrap or scroll for one table or code block.
//! * `implicit`: asks for the implicit links of a markdown document and
//!   lays it out again when they are found.
//! * `send`: the `view.send` command, the selection to the paired pane or
//!   the list of panes.
//! * `repeats`: what a key held down is not to do around a send.
//! * `reload`: tells in the status line that a document was reloaded, and
//!   how the place was found.
//! * `user_output`: tells in the status line what a finished user command
//!   or hook said.
//! * `failed_jobs`: tells in the status line why a job that the reader
//!   started has failed.
//! * `marks`: the change marks in the gutter of a file's view, from the
//!   core's `git.marks` jobs.
//! * `link`: link focus, `view.goto target=link` and `view.follow`.
//! * `hints`: link hints, `hints.show`, `hints.type` and `hints.cancel`.
//! * `external`: the external URL policy, what following a link to an
//!   external URL does (`nav.external_open`), and `view.answer`.
//! * `far_hit`: scrolls sideways to a hit that is off the screen.
//! * `cursor`: `view.cursor`, the current line.
//! * `column`: the column cursor, `view.column`, and its highlight.
//! * `selection`: `sel.*`, selecting with the keyboard, and its highlight.
//! * `opened`: the drawn blocks shown as their source for a search.
//! * [`mouse`]: what is at a cell of the screen, and the commands a
//!   click or a wheel tick there stands for.
//! * `breadcrumbs`: the breadcrumbs bar, the first row of the screen.
//! * `status`: the status line, the last row of the screen.
//! * [`pane`]: side panes, `pane.toggle` and the other `pane.*` commands.
//! * `pane_filter`: `pane.filter` and `pane.find` on a pane's own list.
//! * `pane_rows`: how the toc and the history pane draw their rows.
//! * `toc`: the table of contents pane, `toc.collapse` and `toc.expand`.
//! * `tokens`: the colours of code, from the highlighting job's token spans.
//! * `dir_pane`: the directory pane, where the current directory is
//!   drawn while the pane has focus.
//! * `ends`: what ends a selection and what leaves it, the rules.
//! * `entries`: stepping a list (results, a directory) by entry.
//! * `history`: the history pane, with a cursor of its own.
//! * `place`: the place of a history entry, told to the session and shown
//!   again.
//! * `remembered`: the place that the wheel took the screen from, while
//!   something is selected.
//! * [`prompt`]: the prompt's line, and `prompt.edit` that edits it.
//! * `redraw`: `view.redraw`, a full redraw on demand.
//! * `resize`: `view.resize`, the virtual client's size.
//! * `results`: the results of a project search: the status line while
//!   it runs.
//! * `formulas`: the pictures of formulas and images: what they are made for, and
//!   those kept for the screen and near it.
//! * `rooms`: the rooms of a document's pictures, and what is cut out of
//!   them.
//! * [`screen`]: a rendered screen, the cells, the link of each and the
//!   pictures.
//! * `style`: theme styles into ratatui cell styles and back.
//! * [`front_end`]: the clients plugged into the core's main loop
//!   (`pathlamp_core::runtime`), and [`EventLoop`], that loop with a
//!   client.
//!
//! ratatui is used for its buffer and its diffing only, never for a
//! backend: only `pathlamp-term` writes escape sequences.

mod away;
mod breadcrumbs;
pub mod client;
mod closed;
mod column;
mod column_motion;
mod cursor;
mod dir_pane;
mod drawings;
mod ends;
mod entries;
mod external;
mod failed_jobs;
mod far_hit;
mod following;
mod format;
mod formulas;
pub mod front_end;
mod gutter;
mod held;
mod help;
mod hints;
mod history;
mod hscroll;
mod implicit;
mod indexing;
mod inline_pictures;
pub mod input;
mod left_out;
mod line_source;
mod link;
mod marks;
mod motion;
pub mod mouse;
mod opened;
pub mod pane;
mod pane_filter;
mod pane_rows;
mod place;
pub mod prompt;
mod reading;
mod record;
mod redraw;
mod reload;
mod remembered;
mod repeats;
mod resize;
mod results;
mod rooms;
pub mod screen;
mod search_marks;
mod search_mode;
mod selection;
mod send;
mod status;
mod style;
mod toc;
mod tokens;
mod user_output;
pub mod view;
mod waiting;
mod window;
mod wrap;
mod written;
mod yank;

#[cfg(test)]
mod window_tests;

pub use client::{Client, REDRAW_RECORD_BOUND, Redraw, VirtualClock};
#[doc(hidden)]
pub use formulas::refresh as refresh_formulas;
pub use front_end::{Event, EventLoop, Viewing};
pub use hints::DEFAULT_ALPHABET;
#[doc(hidden)]
pub use indexing::before_job_lookup;
pub use pathlamp_core::runtime::Turn;
pub use prompt::{PromptKind, PromptState};
pub use reload::PARSE_FAILED;
pub use screen::Screen;
pub use style::with_span_style;
pub use view::{Room, Size, ViewState, register};
