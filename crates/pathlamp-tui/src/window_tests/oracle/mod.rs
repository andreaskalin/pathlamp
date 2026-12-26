//! **The oracle of the window tests (markdown/m5, viewport-layout): a
//! frozen copy of this crate's source as of `main` at 9c7dfb0, before
//! the view laid out only a window of blocks.** Every `crate::` path is
//! rewritten to `crate::window_tests::oracle::`, and the in-source unit
//! tests are left out, and `cargo fmt` has reflowed the longer paths.
//! It lays out the whole document, and is what the windowed view must
//! answer like. Do not change it to make a test pass.
//!
//! It is the reference for windowing, not for what a command means, so
//! a change of meaning made in the view after the freeze is made here
//! too, and only those (each in its own commit): a line scroll walks
//! the cursor to the margin first (`view.rs`, release 2
//! scroll-skips-rows), a jump lands on the row that holds the place
//! (`show_place`, release 2 window-property-flaky), and a search begun by
//! command goes back to the screen it began on (`search_mode.rs`, release
//! 2 format-and-abort-place), and a place in the history is shown in the
//! rows it was left in, the cursor mode beginning again on the character
//! left (`DocView::show_rows`, release 2 back-keeps-cursor-entry), and a
//! copy that ends the cursor mode leaves it at the start of the selection
//! (`ViewState::go_to_selection_start`, release 2 panes-keep-match), and the
//! session's place in its line holds until the cursor leaves the line
//! (`Position::same_place`, release 2 resize-keeps-match, panes-keep-match),
//! and a prompt that opens leaves the cursor mode as it is
//! (`leave_unfocused`, release 5 prompt-keeps-the-selection), and only the
//! search prompt has a search being typed (`search_mode::classify`, the
//! same story).
//!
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
//! * `link`: link focus, `view.goto target=link` and `view.follow`.
//! * `hints`: link hints, `hints.show`, `hints.type` and `hints.cancel`.
//! * `external`: the external URL policy, what following a link to an
//!   external URL does (`nav.external_open`), and `view.answer`.
//! * `cursor`: `view.cursor`, the current line.
//! * `column`: the column cursor, `view.column`, and its highlight.
//! * `selection`: `sel.*`, selecting with the keyboard, and its highlight.
//! * [`mouse`]: what is at a cell of the screen, and the commands a
//!   click or a wheel tick there stands for.
//! * `breadcrumbs`: the breadcrumbs bar, the first row of the screen.
//! * `status`: the status line, the last row of the screen.
//! * [`pane`]: side panes, `pane.toggle` and the other `pane.*` commands.
//! * `pane_filter`: `pane.filter` and `pane.find` on a pane's own list.
//! * `toc`: the table of contents pane, `toc.collapse` and `toc.expand`.
//! * `tokens`: the colours of code, from the highlighting job's token spans.
//! * `dir_pane`: the directory pane, where the current directory is
//!   drawn while the pane has focus.
//! * `history`: the history pane, with a cursor of its own.
//! * [`prompt`]: the prompt's line, and `prompt.edit` that edits it.
//! * `redraw`: `view.redraw`, a full redraw on demand.
//! * `resize`: `view.resize`, the virtual client's size.
//! * [`screen`]: a rendered screen, the cells and the link of each.
//! * `style`: theme styles into ratatui cell styles and back.
//! * [`front_end`]: the clients plugged into the core's main loop
//!   (`pathlamp_core::runtime`), and [`EventLoop`], that loop with a
//!   client.
//!
//! ratatui is used for its buffer and its diffing only, never for a
//! backend: only `pathlamp-term` writes escape sequences.

mod breadcrumbs;
pub mod client;
mod column;
mod column_motion;
mod cursor;
mod dir_pane;
mod external;
pub mod front_end;
mod gutter;
mod help;
mod hints;
mod history;
mod hscroll;
mod implicit;
mod indexing;
pub mod input;
mod link;
mod motion;
pub mod mouse;
pub mod pane;
mod pane_filter;
pub mod prompt;
mod record;
mod redraw;
mod resize;
pub mod screen;
mod search_marks;
mod search_mode;
mod selection;
mod status;
mod style;
mod toc;
mod tokens;
pub mod view;
mod wrap;
mod yank;

pub use client::{Client, REDRAW_RECORD_BOUND, Redraw};
pub use front_end::{Event, EventLoop, Viewing};
pub use hints::DEFAULT_ALPHABET;
pub use pathlamp_core::runtime::Turn;
pub use prompt::{PromptKind, PromptState};
pub use screen::Screen;
pub use view::{Size, ViewState, register};
