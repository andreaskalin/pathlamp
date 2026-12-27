//! Pictures in the viewer: where the rooms of a rendered screen are seen,
//! what the client writes for them, in its frames and between them, and that
//! a terminal without pictures is sent what it was sent before. What would
//! be on a terminal's screen says the model of one that `pathlamp-term`'s
//! tests have too ([`terminal`]).

mod client;
mod common;
mod formulas;
mod looping;
#[path = "../no_watch/mod.rs"]
mod no_watch;
mod plain;
mod property;
mod rooms;
#[path = "../../../../test-support/picture_terminal/mod.rs"]
mod terminal;
mod viewer;
