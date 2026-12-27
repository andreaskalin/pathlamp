//! Parsing git's output into `blame` and `diff` documents, and the
//! argument list of each git call as data.
//!
//! Pure: this crate starts no program and does no I/O. `pathlamp-core`
//! runs git through `pathlamp-platform`'s spawn and hands the output
//! here.

pub mod blame;
pub mod call;
pub mod date;
pub mod diff;
pub mod marks;
pub mod settings;
pub mod show;
pub mod status;
