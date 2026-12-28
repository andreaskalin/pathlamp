//! Pictures on the screen: what a frame that shows them writes, how they
//! are sent, and that none is left behind. The tests read the bytes
//! through a small model of a terminal ([`terminal`]), which refuses what
//! the rules for the protocol forbid.

mod bench;
#[path = "../../../../test-support/picture_terminal/mod.rs"]
mod terminal;
mod terminal_tests;
// A Windows console does not pass graphics on to the test.
#[cfg(unix)]
mod ends;
mod failures;
mod frames;
mod limits;
mod plain;
mod property;
mod restoring;
mod same_bytes;
mod sending;
#[cfg(unix)]
mod signals;

use terminal::png;
