//! Where what a project keeps between runs is written.

use std::path::PathBuf;

/// The state directory of the session: the user's, which its owner
/// sets ([`Session::set_state_dir`](crate::Session::set_state_dir)),
/// or none, which a new session has and for which nothing is written.
#[derive(Default)]
pub(crate) struct StateDir(pub(crate) Option<PathBuf>);
