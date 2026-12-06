//! Sending text to another terminal: the `[send.<tool>]` tables, the
//! body as it may leave codeless ([`Body`]), and the calls of each
//! tool's own remote-control program ([`calls`]).
//!
//! Pure: configuration text comes in, argument vectors and inputs come
//! out. Starting the programs belongs to `codeless-core`.
//!
//! Stub of the red step (ext 3, send-adapters): the shapes the tests
//! need, no behaviour.

use crate::Issue;

/// The most bytes a body may have.
pub const MAX_BYTES: usize = 65536;

/// The text of one send, made safe to paste into another program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body(String);

impl Body {
    /// The body of `text`.
    pub fn new(text: &str) -> Body {
        let _ = text;
        Body(String::new())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A tool a send goes through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tool {
    Zellij,
    Tmux,
}

/// A tool's configured target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// zellij's `pane_id`, tmux's `pane`.
    pub target: String,
    /// Whether an Enter follows the body.
    pub submit: bool,
}

/// The targets of the tools, from every layer's `[send.<tool>]`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Targets {
    by_tool: Vec<(Tool, Target)>,
}

impl Targets {
    /// Applies the `[send.<tool>]` tables in the TOML `file`, a later
    /// file's replacing an earlier's per tool; returns the problems
    /// found, with their lines.
    pub fn apply(&mut self, file: &str) -> Vec<Issue> {
        let _ = file;
        Vec::new()
    }

    /// The target of `tool`; none when its table is missing or has no
    /// usable target.
    pub fn get(&self, tool: Tool) -> Option<&Target> {
        self.by_tool
            .iter()
            .find(|(t, _)| *t == tool)
            .map(|(_, target)| target)
    }
}

/// What a call is given on its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Nothing,
    Body(Body),
    /// The submit's carriage return.
    Return,
}

/// One program to start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The program first.
    pub argv: Vec<String>,
    pub input: Input,
    /// Run even when an earlier call failed.
    pub cleanup: bool,
}

/// The calls of one send of `body` to `target` through `tool`, in
/// order. `buffer` names tmux's paste buffer for this send.
pub fn calls(tool: Tool, target: &Target, body: &Body, buffer: &str) -> Vec<Call> {
    let _ = (tool, target, body, buffer);
    Vec::new()
}
