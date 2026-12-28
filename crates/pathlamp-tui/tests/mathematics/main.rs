//! The formulas of a markdown document as pictures in the viewer (markdown 6,
//! mathematics): on a terminal that shows pictures each is where its source
//! was, in the ink and the cells there are now; on any other nothing changes.
//!
//! What is on the terminal's screen says the model of one that the tests of
//! `pathlamp-term` have too ([`terminal`]), and what belongs there the
//! library that draws a formula, asked once more ([`viewer::right`]).

#[path = "../pictures/common.rs"]
mod common;
#[path = "../no_watch/mod.rs"]
mod no_watch;
mod none;
#[path = "../../../../test-support/png_pixels.rs"]
mod png_pixels;
#[path = "../../../../test-support/picture_terminal/mod.rs"]
mod terminal;
mod viewer;

#[cfg(feature = "pictures")]
mod elsewhere;
#[cfg(feature = "pictures")]
mod in_line;
#[cfg(feature = "pictures")]
mod in_line_changes;
#[cfg(feature = "pictures")]
mod in_line_table;
#[cfg(feature = "pictures")]
mod ink;
#[cfg(feature = "pictures")]
mod many;
#[cfg(feature = "pictures")]
mod paragraph;
#[cfg(feature = "pictures")]
mod reload;
#[cfg(feature = "pictures")]
mod sending;
#[cfg(feature = "pictures")]
mod shown;
#[cfg(feature = "pictures")]
mod walk;
