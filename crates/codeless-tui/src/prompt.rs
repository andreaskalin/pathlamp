//! `prompt.edit`: emacs-style editing of the prompt's one line.
//!
//! The state is the client's own, a slot in the session's registry like
//! the view: the line with its cursor and kill ring, which `tui-input`
//! keeps, and one history ring per kind of prompt (the `:` command
//! prompt, and the `/` and `?` search prompt). Editing moves by
//! grapheme and by Unicode word, so a combining mark or a wide glyph is
//! never split. Everything arrives as the one command, so a profile
//! binds the same actions to whatever chords it likes, and a typed
//! character is `prompt.edit action=insert text=<char>` like any other
//! key.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tui_input::{Input, InputRequest};
use unicode_segmentation::UnicodeSegmentation;

/// Which prompt is open, and so which history ring it recalls from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptKind {
    /// The `:` command prompt.
    #[default]
    Command,
    /// The `/` and `?` search prompt.
    Search,
}

/// The prompt line, its kill ring and the history rings.
#[derive(Default)]
pub struct PromptState {
    input: Input,
    kind: PromptKind,
    commands: Vec<String>,
    searches: Vec<String>,
    /// The history entry shown, while one is; an index into the ring.
    recall: Option<usize>,
    /// The line as typed before the first recall, back again when
    /// recalling forward past the newest entry.
    draft: String,
}

impl PromptState {
    /// Starts an empty line for a prompt of `kind`. The kill ring and
    /// the histories stay.
    pub fn open(&mut self, kind: PromptKind) {
        self.kind = kind;
        self.set_line(String::new());
        self.recall = None;
        self.draft.clear();
    }

    /// Records `line` as the newest entry of the open prompt's history,
    /// unless it is empty or the same as the newest entry.
    pub fn accept(&mut self, line: &str) {
        let ring = self.ring_mut();
        if !line.is_empty() && ring.last().map(String::as_str) != Some(line) {
            ring.push(line.to_owned());
        }
        self.recall = None;
    }

    /// The line.
    pub fn text(&self) -> &str {
        self.input.value()
    }

    /// The cursor, in graphemes from the start of the line.
    pub fn cursor(&self) -> usize {
        let text = self.input.value();
        let byte = text
            .char_indices()
            .nth(self.input.cursor())
            .map_or(text.len(), |(byte, _)| byte);
        text[..byte].graphemes(true).count()
    }

    fn ring_mut(&mut self) -> &mut Vec<String> {
        match self.kind {
            PromptKind::Command => &mut self.commands,
            PromptKind::Search => &mut self.searches,
        }
    }

    /// Replaces the line, the cursor going to its end.
    fn set_line(&mut self, line: String) {
        self.input = std::mem::take(&mut self.input).with_value(line);
    }

    fn handle(&mut self, request: InputRequest) {
        self.input.handle(request);
    }

    fn insert(&mut self, text: &str) {
        for c in text.chars().filter(|c| !c.is_control()) {
            self.handle(InputRequest::InsertChar(c));
        }
    }

    /// Swaps the grapheme before the cursor with the one at it, or at
    /// the end of the line the last two. Nothing at the start of the
    /// line or with fewer than two graphemes.
    fn transpose(&mut self) {
        let mut parts: Vec<&str> = self.input.value().graphemes(true).collect();
        let at = self.cursor();
        let left = if at == parts.len() {
            at.saturating_sub(2)
        } else {
            at.saturating_sub(1)
        };
        if parts.len() < 2 || at == 0 {
            return;
        }
        parts.swap(left, left + 1);
        let after: usize = parts[..left + 2].iter().map(|g| g.chars().count()).sum();
        let line: String = parts.concat();
        self.input = std::mem::take(&mut self.input)
            .with_value(line)
            .with_cursor(after);
    }

    /// Recalls the next older (`back`) or newer entry, replacing the line.
    fn recall(&mut self, back: bool) {
        let len = self.ring_mut().len();
        let next = match (self.recall, back) {
            (None, true) if len > 0 => Some(len - 1),
            (Some(at), true) => Some(at.saturating_sub(1)),
            (Some(at), false) if at + 1 < len => Some(at + 1),
            (Some(_), false) => None,
            _ => return,
        };
        if self.recall.is_none() {
            self.draft = self.input.value().to_owned();
        }
        let line = match next {
            Some(at) => self.ring_mut()[at].clone(),
            None => std::mem::take(&mut self.draft),
        };
        self.recall = next;
        self.set_line(line);
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Action {
    Insert,
    DeleteChar,
    DeleteWordBack,
    MoveChar,
    MoveWord,
    MoveLine,
    KillLine,
    KillToStart,
    Yank,
    Transpose,
    History,
}

#[derive(Deserialize, JsonSchema)]
enum Direction {
    #[serde(rename = "forward")]
    Forward,
    #[serde(rename = "back", alias = "backward")]
    Back,
}

#[derive(Deserialize, JsonSchema)]
struct EditParams {
    /// What to do; see the command's description.
    action: Action,
    /// The text to insert, for `insert`.
    text: Option<String>,
    /// `forward` or `back`; the default depends on the action.
    direction: Option<Direction>,
}

#[derive(Serialize, JsonSchema)]
struct EditResult {
    /// The line now.
    text: String,
    /// The cursor, in graphemes from the start of the line.
    cursor: usize,
}

/// Registers `prompt.edit`, with the [`PromptState`] it works on.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(PromptState::default())?;
    registry.register_with_state(
        CommandSpec::new(
            "prompt.edit",
            Layer::View,
            Stability::Unstable,
            "Edits the prompt's line, one `action`: `insert` (`text`, \
             control characters left out), `delete_char` (`direction`, \
             default back), `delete_word_back`, `move_char` and \
             `move_word` (`direction`, default forward), `move_line` \
             (`direction` back to the start, forward to the end; default \
             forward), `kill_line` (`direction` forward to the end of the \
             line, the default, or back to its start), `kill_to_start`, \
             `yank` (inserts the last killed text, which consecutive kills \
             extend), `transpose` (swaps the graphemes around the cursor) \
             and `history` (`direction` back to an older entry, the \
             default, or forward to a newer one; replaces the line). \
             Movement and deletion are by grapheme and Unicode word. \
             Returns the `text` and the `cursor` in graphemes. Error 1005 \
             (invalid params) for an unknown action or direction, or an \
             `insert` without `text`.",
        ),
        |prompt: &mut PromptState, p: EditParams| {
            let forward = |default: bool| match p.direction {
                Some(Direction::Forward) => true,
                Some(Direction::Back) => false,
                None => default,
            };
            match p.action {
                Action::Insert => {
                    let text = p.text.as_deref().ok_or_else(|| {
                        Error::invalid_params("prompt.edit_params", "`insert` needs `text`")
                    })?;
                    prompt.insert(text);
                }
                Action::DeleteChar => prompt.handle(if forward(false) {
                    InputRequest::DeleteNextChar
                } else {
                    InputRequest::DeletePrevChar
                }),
                Action::DeleteWordBack => prompt.handle(InputRequest::DeletePrevWord),
                Action::MoveChar => prompt.handle(if forward(true) {
                    InputRequest::GoToNextChar
                } else {
                    InputRequest::GoToPrevChar
                }),
                Action::MoveWord => prompt.handle(if forward(true) {
                    InputRequest::GoToNextWord
                } else {
                    InputRequest::GoToPrevWord
                }),
                Action::MoveLine => prompt.handle(if forward(true) {
                    InputRequest::GoToEnd
                } else {
                    InputRequest::GoToStart
                }),
                Action::KillLine => prompt.handle(if forward(true) {
                    InputRequest::DeleteTillEnd
                } else {
                    InputRequest::DeleteFromStart
                }),
                Action::KillToStart => prompt.handle(InputRequest::DeleteFromStart),
                Action::Yank => prompt.handle(InputRequest::Yank),
                Action::Transpose => prompt.transpose(),
                Action::History => prompt.recall(!forward(false)),
            }
            Ok::<_, Error>(EditResult {
                text: prompt.text().to_owned(),
                cursor: prompt.cursor(),
            })
        },
    )
}
