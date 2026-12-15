//! The panes of the viewer's own multiplexer session, for a pick: the
//! zellij pane list (`zellij action list-panes --json --all`) read into
//! [`Pane`]s ([`parse_zellij`]), their order ([`order`]), the rows of
//! the `results` document ([`rows`]), and the check made before a
//! pairing and before each send ([`find`], [`check`]).
//!
//! Pure: the list's bytes come in, panes, rows and verdicts come out.
//! Running the list call belongs to `pathlamp-core`.
//!
//! STUB (send-panes-zellij, red): the signatures the tests are written
//! against; every function is still to be written.

use std::path::Path;

/// One pane of the list, every string made safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pane {
    /// `terminal_N`: the only field a pick binds to.
    pub id: String,
    /// The command the pane was started with, as zellij reports it.
    pub command: String,
    /// The pane's working directory.
    pub directory: String,
    /// The pane's title: a label any program in the pane can set.
    pub title: String,
    /// The name of the pane's tab.
    pub tab: String,
}

/// Why a pane list cannot be read: 1004 `send.panes_unreadable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// The output is over 1 MiB.
    TooLong,
    /// The output is not the JSON expected.
    NotExpected,
}

/// What the check before a send found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The pane is there, and its command is the one recorded.
    Ready,
    /// The pane is not a listed terminal pane: 1004 `send.pane_gone`.
    Gone,
    /// The pane runs another command than the one recorded when it was
    /// paired: 1004 `send.pane_changed`.
    Changed { recorded: String, now: String },
}

/// The terminal panes in zellij's `output` that have not exited, but
/// the viewer's own (`own`, the value of `ZELLIJ_PANE_ID`).
pub fn parse_zellij(_output: &[u8], _own: Option<&str>) -> Result<Vec<Pane>, Unreadable> {
    todo!("send-panes-zellij")
}

/// Orders `panes`: those whose command's program is a known agent
/// first, then those whose directory is under `root`, then by id.
pub fn order(_panes: &mut [Pane], _root: &Path) {
    todo!("send-panes-zellij")
}

/// The lines of the `results` document: a first line on how to pair,
/// then one line per pane, in the order given; `paired` is marked, and a
/// directory under `home` is shown relative to it.
pub fn rows(_panes: &[Pane], _paired: Option<&str>, _home: Option<&Path>) -> Vec<String> {
    todo!("send-panes-zellij")
}

/// The pane of `panes` that `pane` (`terminal_N` or `N`) names.
pub fn find<'a>(_panes: &'a [Pane], _pane: &str) -> Option<&'a Pane> {
    todo!("send-panes-zellij")
}

/// The check before a send to `pane`: it must be in `panes`, and, when
/// a command was `recorded` at pairing, run that command.
pub fn check(_panes: &[Pane], _pane: &str, _recorded: Option<&str>) -> Verdict {
    todo!("send-panes-zellij")
}
