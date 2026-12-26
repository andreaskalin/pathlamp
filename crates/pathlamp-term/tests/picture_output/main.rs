//! Pictures on the screen: what a frame that shows them writes, how they
//! are sent, and that none is left behind. The tests read the bytes
//! through a small model of a terminal ([`terminal`]), which refuses what
//! the rules for the protocol forbid.

mod bench;
mod png;
mod terminal;
mod terminal_tests;
// A Windows console does not pass graphics on to the test.
#[cfg(unix)]
mod ends;
mod failures;
mod frames;
mod limits;
mod property;
mod restoring;
mod sending;
