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
//!
//! `prompt.open kind=command` opens the `:` prompt, recording where the
//! view is; `prompt.accept` parses the line as a command string
//! (`method key=value ...`, as `pathlamp ctl` takes it) and runs it, a
//! failure staying on the status line with the prompt open and the line
//! as typed; `prompt.abort` closes the prompt and puts the view back,
//! unless the document it was opened in was closed meanwhile.
//! `prompt.open kind=search`, `lines`, `find`, `filter` and `project` open
//! the prompts of the [`search`] submodule, which hand the line to the
//! core's search session, to `search.filter_lines`, to the focused pane or
//! to a project search. The kinds with a list are in [`finder`] and
//! [`panes`].
//!
//! While a prompt is open the `prompt` key context is on top of the
//! stack ([`apply`], [`release`]) and the prompt is drawn on the last
//! row ([`draw`]), the candidates of the last `tab` and the message
//! above it. A terminal paste into an open prompt is an insert too
//! ([`paste`]).

use std::sync::Arc;

use pathlamp_core::command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
    parse_command_string,
};
use pathlamp_core::{PaneSend, Session, held_history_entry, is_put_back};
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tui_input::{Input, InputRequest};
use unicode_segmentation::UnicodeSegmentation;

use crate::failed_jobs::started;
use crate::indexing::{Noted, noted_answer};
use crate::status::{clean, ellipsis, text_width, truncate_left};
use crate::style::cell_style;
use crate::view::ViewState;

mod finder;
mod origin;
mod panes;
mod search;

use origin::Origin;
pub(crate) use origin::give_back;

/// Which prompt is open, and so which history ring it recalls from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptKind {
    /// The `:` command prompt.
    #[default]
    Command,
    /// The `/` and `?` search prompt.
    Search,
    /// The `&` prompt: shows the lines of the document that match.
    Lines,
    /// The `/` prompt of a pane: finds an entry of its list.
    Find,
    /// The `f` prompt of a pane: filters its list.
    Filter,
    /// The prompt that starts a project search (`search.tree`).
    Project,
    /// The file finder: a list of files narrowed as the line is typed.
    Files,
    /// The heading finder: the headings of the current document,
    /// narrowed as the line is typed.
    Headings,
    /// The finder of panes: the panes a send can go to, narrowed as the
    /// line is typed.
    Panes,
}

impl PromptKind {
    /// Whether the prompt has a list of candidates to select from.
    fn is_finder(self) -> bool {
        matches!(self, Self::Files | Self::Headings | Self::Panes)
    }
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
    /// Whether the prompt is open: `prompt.open` ran, and neither
    /// `prompt.accept` nor `prompt.abort` has closed it.
    open: bool,
    /// How many times a prompt was opened: tells the open one from others.
    number: u64,
    /// Where the view was when the prompt opened, while it is open.
    origin: Option<Origin>,
    /// The origin of a prompt given up, until the view gives it back.
    given_up: Option<Origin>,
    /// For a search prompt: whether it looks backward (`?`).
    backward: bool,
    /// What the open `search` or `filter` prompt last handed to
    /// `search.update` or `pane.filter`: the line, when it is in effect.
    applied_text: String,
    /// The pane the open `find` or `filter` prompt works on.
    pane: Option<String>,
    /// The history of the prompt for the lines that match.
    lines: Vec<String>,
    /// The filter prompt's history.
    filters: Vec<String>,
    /// The project prompt's history.
    projects: Vec<String>,
    /// The `search.tree` options the open project prompt was opened
    /// with; empty for any other prompt.
    preset: serde_json::Map<String, Value>,
    /// The file finder's history.
    finds: Vec<String>,
    /// The heading finder's history.
    headings: Vec<String>,
    /// The history of the finder of panes.
    picks: Vec<String>,
    /// The finder's list and selection, and what it waits for.
    finder: finder::Finder,
    /// The send whose paired pane was refused, for the finder of panes that
    /// opens next ([`pick_again`]).
    refused: Option<PaneSend>,
    /// What the last `tab` found, when it found more than one.
    candidates: Vec<String>,
    /// Whether the `prompt` context is on the session's key stack.
    applied: bool,
    /// Whether the `pick` context is on it, above `prompt`.
    applied_pick: bool,
    /// What the line last run asked, when its answer was not complete
    /// ([`crate::indexing`]).
    asked: Option<Noted>,
    /// The job that line has started, which the command does not answer
    /// ([`crate::failed_jobs`]).
    started: Option<String>,
    /// The line last run at the `:` prompt and what it answered, for the
    /// message line, which says of it what it says after a key.
    typed: Option<(String, Value)>,
}

/// The names of the `search.tree` options a project prompt has.
const PRESETS: [&str; 7] = ["path", "ignore", "scope", "types", "mode", "case", "word"];

/// The presets as the prompt line says them: the values, with `ignore
/// off` for `ignore=false`.
fn preset_words(preset: &serde_json::Map<String, Value>) -> String {
    PRESETS
        .iter()
        .filter_map(|name| {
            let value = preset.get(*name)?;
            Some(match (*name, value) {
                ("ignore", Value::Bool(on)) => format!("ignore {}", if *on { "on" } else { "off" }),
                ("word", Value::Bool(true)) => "word".to_owned(),
                ("word", _) => "no word".to_owned(),
                (_, Value::String(text)) => text.clone(),
                (_, Value::Array(items)) => items
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(","),
                (_, other) => other.to_string(),
            })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The open prompt as the view draws it.
pub(crate) struct PromptLine {
    lead: String,
    text: String,
    cursor: usize,
    candidates: Vec<String>,
    /// The finder's list, and the row selected in it, if one is.
    list: Vec<finder::Candidate>,
    selected: Option<usize>,
    /// What the list of panes is drawn from, in place of `list`, whose
    /// length it has.
    panes: Option<Arc<panes::Table>>,
    /// What is said in place of the list.
    note: Option<panes::Note>,
}

impl PromptState {
    /// Starts an empty line for a prompt of `kind`. The kill ring and
    /// the histories stay.
    pub fn open(&mut self, kind: PromptKind) {
        self.number += 1;
        self.kind = kind;
        self.set_line(String::new());
        self.recall = None;
        self.draft.clear();
        self.finder = finder::Finder::default();
    }

    /// Records `line` as the newest entry of the open prompt's history,
    /// unless it is empty or the same as the newest entry.
    pub fn accept(&mut self, line: &str) {
        self.remember(self.kind, line);
        self.recall = None;
    }

    /// Records `line` as [`accept`](PromptState::accept) does, in the
    /// history of the prompts of `kind`: the open one may be another by now,
    /// and stays as it is.
    fn remember(&mut self, kind: PromptKind, line: &str) {
        let ring = self.ring_of(kind);
        if !line.is_empty() && ring.last().map(String::as_str) != Some(line) {
            ring.push(line.to_owned());
        }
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

    fn line_view(&self) -> Option<PromptLine> {
        self.open.then(|| PromptLine {
            lead: match (self.kind, self.backward) {
                (PromptKind::Command, _) => ":".to_owned(),
                (PromptKind::Search, true) => "?".to_owned(),
                (PromptKind::Search | PromptKind::Find, _) => "/".to_owned(),
                (PromptKind::Lines | PromptKind::Filter, _) => "&".to_owned(),
                (PromptKind::Project, _) if self.preset.is_empty() => "*".to_owned(),
                (PromptKind::Project, _) => format!("project ({}): ", preset_words(&self.preset)),
                (PromptKind::Files, _) => ">".to_owned(),
                (PromptKind::Headings, _) => "#".to_owned(),
                (PromptKind::Panes, _) => "send to: ".to_owned(),
            },
            text: self.text().to_owned(),
            cursor: self.cursor(),
            candidates: self.candidates.clone(),
            list: self.finder.list.clone(),
            selected: self
                .finder
                .panes
                .as_ref()
                .is_none_or(panes::Picker::selects)
                .then_some(self.finder.selected),
            panes: self.finder.panes.as_ref().map(panes::Picker::table),
            note: self.finder.panes.as_ref().and_then(panes::Picker::note),
        })
    }

    /// The part of `prefix`, a completion, that the text before the
    /// cursor does not already hold: `prefix` begins with the word typed
    /// so far, which is the longest ending of that text it starts with.
    fn completion_rest<'a>(&self, prefix: &'a str) -> &'a str {
        let text = self.input.value();
        let byte = text
            .char_indices()
            .nth(self.input.cursor())
            .map_or(text.len(), |(byte, _)| byte);
        let before = &text[..byte];
        let typed = before
            .char_indices()
            .map(|(i, _)| i)
            .chain(std::iter::once(before.len()))
            .map(|i| &before[i..])
            .find(|tail| prefix.starts_with(tail))
            .unwrap_or("");
        &prefix[typed.len()..]
    }

    fn ring_mut(&mut self) -> &mut Vec<String> {
        self.ring_of(self.kind)
    }

    fn ring_of(&mut self, kind: PromptKind) -> &mut Vec<String> {
        match kind {
            PromptKind::Command => &mut self.commands,
            PromptKind::Search | PromptKind::Find => &mut self.searches,
            PromptKind::Lines => &mut self.lines,
            PromptKind::Filter => &mut self.filters,
            PromptKind::Project => &mut self.projects,
            PromptKind::Files => &mut self.finds,
            PromptKind::Headings => &mut self.headings,
            PromptKind::Panes => &mut self.picks,
        }
    }

    /// Replaces the line, the cursor going to its end.
    fn set_line(&mut self, line: String) {
        self.input = std::mem::take(&mut self.input).with_value(line);
    }

    fn handle(&mut self, request: InputRequest) {
        self.input.handle(request);
    }

    /// Inserts `text` at the cursor, without its control characters,
    /// the cursor going to the end of it. One pass over the line,
    /// however long `text` is: a paste is one insert.
    fn insert(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if text.is_empty() {
            return;
        }
        let at = self.input.cursor();
        let value = self.input.value();
        let byte = value
            .char_indices()
            .nth(at)
            .map_or(value.len(), |(byte, _)| byte);
        let mut line = String::with_capacity(value.len() + text.len());
        line.push_str(&value[..byte]);
        line.push_str(&text);
        line.push_str(&value[byte..]);
        let cursor = at + text.chars().count();
        self.input = std::mem::take(&mut self.input)
            .with_value(line)
            .with_cursor(cursor);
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
    Complete,
    Select,
}

// One variant per word, not aliases, which a schema made from the type
// leaves out: what is parsed and what is described are both these.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Direction {
    Forward,
    Next,
    Back,
    Backward,
    Prev,
}

impl Direction {
    fn is_forward(self) -> bool {
        match self {
            Self::Forward | Self::Next => true,
            Self::Back | Self::Backward | Self::Prev => false,
        }
    }
}

#[derive(Deserialize, JsonSchema)]
struct EditParams {
    /// What to do; see the command's description.
    action: Action,
    /// The text to insert, for `insert`.
    text: Option<String>,
    /// `forward` or `next`, or else `backward`, `back` or `prev`; the
    /// default depends on the action.
    direction: Option<Direction>,
}

#[derive(Serialize, JsonSchema)]
struct EditResult {
    /// The line now.
    text: String,
    /// The cursor, in graphemes from the start of the line.
    cursor: usize,
}

/// Registers `prompt.edit`, with the [`PromptState`] it works on, and
/// the commands that open, run and close the prompt.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(PromptState::default())?;
    finder::register(registry)?;
    panes::register(registry)?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.open",
            Layer::View,
            Stability::Unstable,
            "Opens the prompt `kind`, with an empty line. `command` is the \
             `:` prompt: it records the history entry and the view to put \
             back on `prompt.abort`. `search` is the `/` and `?` prompt \
             (`direction` `forward`, the default, or `next`; or `backward`, \
             `prev` or `back`): it \
             starts a search (`search.start`) at the place shown, ending \
             one left in progress, and moves nothing; each change of the \
             line searches again as `search.update` does (a viewer \
             does not wait for a match that takes long to find: it goes \
             there later), `prompt.accept` is `search.accept` \
             and `prompt.abort` is `search.abort`. The line is a regular \
             expression (`mode=regex`), and one of more than 1024 bytes, a \
             paste, is searched for as text; while it is no valid pattern \
             the search stays that of the last valid one. `lines` shows only \
             the lines of the document that match, on `prompt.accept`: \
             `search.filter_lines` with the line as its `pattern`, a \
             regular expression as in the `search` prompt, on the document \
             also when a pane has focus. It records where the view is as \
             `command` does, a refusal stays on the status line with the \
             prompt open. An empty line on a list that \
             `search.filter_lines` made goes to what was filtered, under \
             all the filters, at the line of the entry at the cursor \
             (`nav.follow`, or `nav.goto` where following it goes \
             nowhere), or to its start with no entry there or one whose \
             line is gone; a named pipe in the file's place is refused, \
             with the prompt open. On any other document it \
             changes nothing. `find` and `filter` \
             work on the focused pane (error 1002, pane.no_focus, when \
             none has focus): `filter` calls `pane.filter` as the line \
             changes, and `prompt.abort` clears the filter; `find` calls \
             `pane.find` on `prompt.accept`, and a find that matches \
             nothing returns its error and leaves the prompt open. \
             `project` starts a project search on `prompt.accept`: \
             `search.tree` with the line as its `pattern`, and the presets \
             `path`, `ignore`, `scope`, `types`, `mode`, `case` and `word` \
             given to `prompt.open` as its other options (the prompt line \
             then names them, as `project (untracked, ignore off): `; \
             error 1002, prompt.preset_kind, naming them with any other \
             `kind`), a refusal staying on the status line with the \
             prompt open. The \
             `prompt` key context is active while a prompt is open. \
             Opening a prompt that is open starts its line again and keeps \
             what was recorded. `files` is the file finder: it records \
             where the view is as `command` does, starts a fresh walk of \
             the project (`search.files refresh=true`) and lists the files \
             it finds beneath the prompt, a third of the screen's rows at \
             most 10, narrowed by `search.files` as the line changes and \
             growing while the walk runs; the first is selected, \
             `prompt.edit action=select` moves the selection, `prompt.accept` \
             goes to the selected file (`nav.goto`, a jump) and \
             `prompt.abort` puts the view back. The `pick` key context is \
             on top of `prompt` while it is open. `headings` is the \
             heading finder: it works as `files` does, over the headings \
             of the current document (`search.headings`, none for a \
             document without any), the heading the reading position is \
             under selected first, and `prompt.accept` goes to the \
             selected heading's line (`nav.goto`, a jump). `panes` is the \
             finder of the panes a send can go to: it fills the template \
             `user.send` would use, or `template`, with the selection, \
             keeps that text until the prompt closes, and lists the panes \
             of the multiplexer the viewer runs in as `user.send_panes` \
             does, in a job, without a document. What is typed is matched \
             against all that a row shows, its id, `(paired)`, command, \
             directory and title, each word within one of them; a row \
             comes after every row with fewer words that only its title \
             has, then the rows with a word in the command come first. \
             `prompt.accept` \
             pairs with the selected pane as `user.send_pane` does and \
             pastes the text there. Refused, with nothing opened: 1002 \
             `sel.none`, `sel.no_document` and `send.empty`; 1003 \
             `send.too_long`; 1001 `send.no_pane_list` and \
             `send.unknown_template`; 1004 `user.program_missing`. \
             `template` with any other `kind` is error 1002, \
             prompt.preset_kind. `direction` \
             is for `search` only (error -32602, invalid params, otherwise).",
        ),
        |ctx: &mut Context<'_, PromptState>, p: OpenParams| {
            let kind = match p.kind {
                Kind::Command => PromptKind::Command,
                Kind::Search => PromptKind::Search,
                Kind::Lines => PromptKind::Lines,
                Kind::Find => PromptKind::Find,
                Kind::Filter => PromptKind::Filter,
                Kind::Project => PromptKind::Project,
                Kind::Files => PromptKind::Files,
                Kind::Headings => PromptKind::Headings,
                Kind::Panes => PromptKind::Panes,
            };
            if p.direction.is_some() && kind != PromptKind::Search {
                return Err(Error::invalid_params(
                    "prompt.open_params",
                    "`direction` is for `kind=search`",
                ));
            }
            let presets = p.presets();
            if !presets.is_empty() && kind != PromptKind::Project {
                let names: Vec<String> = presets.keys().map(|k| format!("`{k}`")).collect();
                return Err(Error::nothing_to_do(
                    "prompt.preset_kind",
                    format!("{} is for `kind=project`", names.join(", ")),
                ));
            }
            if p.template.is_some() && kind != PromptKind::Panes {
                return Err(Error::nothing_to_do(
                    "prompt.preset_kind",
                    "`template` is for `kind=panes`",
                ));
            }
            check_choice(
                "scope",
                p.scope.as_deref(),
                &["subtree", "types", "text", "visited"],
            )?;
            check_choice("mode", p.mode.as_deref(), &["plain", "regex"])?;
            check_choice(
                "case",
                p.case.as_deref(),
                &["smart", "sensitive", "insensitive"],
            )?;
            if kind.is_finder() {
                open_over(ctx);
                let opened = if kind == PromptKind::Panes {
                    panes::open(ctx, p.template.as_deref())
                } else {
                    finder::open(ctx, kind)
                };
                if let Err(error) = opened {
                    let prompt = ctx.state_mut();
                    if !prompt.open {
                        prompt.origin = None;
                    }
                    return Err(error);
                }
                return Ok(Empty {});
            }
            if !keeps_origin(kind) {
                let backward = p.direction.is_some_and(|d| !d.is_forward());
                search::open(ctx, kind, backward, presets)?;
                return Ok(Empty {});
            }
            open_over(ctx);
            begin(ctx, kind);
            mirror(ctx);
            Ok::<_, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.accept",
            Layer::View,
            Stability::Unstable,
            "Closes the prompt and runs its line as a command string \
             (`method key=value ...`, the grammar of `pathlamp ctl`). An \
             empty line runs nothing. A line that does not parse (error \
             -32700) or a command that fails returns that error, shows its \
             message on the status line and leaves the prompt open with \
             the line as typed. The line joins the prompt's history when \
             the command ran. The other kinds do what `prompt.open` says \
             of them. An empty line of a `search` prompt repeats the last \
             accepted search of the document, with its options, from the \
             cursor in the direction of the prompt, which is then the \
             direction of `search.next`: a jump to the match, and the \
             matches are highlighted. With no search to repeat, or no \
             match, it returns the error `search.next` gives and closes \
             the prompt, as `prompt.abort` does. A `search` line that is no \
             valid pattern is refused with error -32602 \
             `search.invalid_pattern`, its message on the status line, and \
             the prompt stays open. A `project` prompt answers the handle of the \
             `search.tree` job it started as `{job}`, and a `panes` prompt \
             that of the send, which checks the pane, pairs with it and \
             pastes; the prompt closes when the job has ended. A pane that is \
             gone (`send.pane_gone`), or whose command is not the one its \
             row showed (`send.pane_changed`), is not paired and gets \
             nothing: that is told and the list is read again, the line and \
             the text as they were, and no row is selected until \
             `prompt.edit` moves (`action=select`: `next` the first, `prev` \
             the last) or changes the line (the first that matches). With no \
             row to take, the list still read or not drawn yet, none \
             selected or none matching, it is error 1002, prompt.no_match, \
             and the prompt stays open; a second one while the job runs \
             answers that job. Until the pane is checked \
             `prompt.abort` stops the send. The others answer \
             nothing. Error 1002 (prompt.not_open) when no prompt is open.",
        ),
        |ctx: &mut Context<'_, PromptState>, _: NoParams| {
            let line = ctx.state_mut().open_line()?;
            ctx.state_mut().asked = None;
            ctx.state_mut().started = None;
            ctx.state_mut().typed = None;
            if ctx.state_mut().kind == PromptKind::Panes {
                return panes::accept(ctx);
            }
            if ctx.state_mut().kind.is_finder() {
                finder::accept(ctx)?;
                return Ok(Accepted { job: None });
            }
            if ctx.state_mut().kind != PromptKind::Command {
                return search::accept(ctx, &line);
            }
            if line.trim().is_empty() {
                ctx.state_mut().origin = None;
                close(ctx);
                return Ok(Accepted { job: None });
            }
            let (method, params) = match parse_command_string(&line) {
                Ok(parsed) => parsed,
                Err(e) => return Err(refused(ctx, Error::parse_error(e.message()))),
            };
            let prompt = ctx.state_mut();
            let origin = prompt.origin.take();
            prompt.open = false;
            let ran = ctx.dispatch(&method, params.clone());
            let asked = noted_answer(&method, &params, &ran);
            match ran {
                Ok(answer) => {
                    let prompt = ctx.state_mut();
                    prompt.asked = asked;
                    prompt.started = started(&method, &answer);
                    prompt.typed = Some((line.clone(), answer));
                    // The command may have opened another prompt.
                    prompt.remember(PromptKind::Command, &line);
                    mirror(ctx);
                    Ok(Accepted { job: None })
                }
                Err(error) => {
                    let prompt = ctx.state_mut();
                    prompt.open = true;
                    prompt.origin = origin;
                    if is_put_back(&error) {
                        return Err(error);
                    }
                    Err(refused(ctx, error))
                }
            }
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.abort",
            Layer::View,
            Stability::Unstable,
            "Closes the prompt without running anything and puts back the \
             location and view recorded by `prompt.open`, as `nav.back` \
             does: the view as it was, even when the document was scrolled \
             while the prompt was open. When the document the prompt was \
             opened in is no longer open, the place shown stays as it is \
             and the history is not touched. Error 1002 (prompt.not_open) when \
             no prompt is open.",
        ),
        |ctx: &mut Context<'_, PromptState>, _: NoParams| {
            ctx.state_mut().open_line()?;
            if !keeps_origin(ctx.state_mut().kind) {
                search::abort(ctx);
                return Ok(Empty {});
            }
            let origin = ctx.state_mut().origin.take();
            close(ctx);
            let Some(mut origin) = origin else {
                return Ok(Empty {});
            };
            // A document closed meanwhile stays closed (P106).
            if !origin.is_open(&ctx.dispatch("doc.list", json!({}))?) {
                return Ok(Empty {});
            }
            let list = ctx.dispatch("nav.history", json!({}))?;
            let shown = ctx.dispatch("session.info", json!({}))?;
            let index = list["index"].as_u64().and_then(|i| usize::try_from(i).ok());
            let held = held_history_entry(ctx.registry_mut());
            if index != held || shown["location"]["path"] != origin.location["path"] {
                let Some(index) = held.and_then(|held| origin.entry(held, &list)) else {
                    return Ok(Empty {});
                };
                ctx.dispatch("nav.jump", json!({ "index": index }))?;
            } else {
                origin.leave_record();
            }
            ctx.state_mut().given_up = Some(origin);
            Ok(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.edit",
            Layer::View,
            Stability::Unstable,
            "Edits the prompt's line, one `action`: `insert` (`text`, \
             control characters left out), `delete_char` (`direction`, \
             default backward), `delete_word_back`, `move_char` and \
             `move_word` (`direction`, default forward), `move_line` \
             (`direction` backward to the start, forward to the end; default \
             forward), `kill_line` (`direction` forward to the end of the \
             line, the default, or backward to its start), `kill_to_start`, \
             `yank` (inserts the last killed text, which consecutive kills \
             extend), `transpose` (swaps the graphemes around the cursor), \
             `history` (`direction` backward to an older entry, the \
             default, or forward to a newer one; replaces the line) and \
             `complete` (`prompt.complete` on the line and the cursor: \
             inserts what the candidates share beyond the word typed, and \
             lists them below the prompt when there are several) and \
             `select` (`direction` `next`, the default, or `prev`: moves \
             the selection of a finder's list one row, staying at the \
             ends; error 1002, prompt.no_list, in a prompt with no list). \
             For every `direction`, `next` is another word for `forward`, \
             and `prev` and `back` are others for `backward`. \
             Movement and deletion are by grapheme and Unicode word. \
             Returns the `text` and the `cursor` in graphemes. Error -32602 \
             (invalid params) for an unknown action or direction, or an \
             `insert` without `text`.",
        ),
        edit,
    )
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Command,
    Search,
    Lines,
    Filter,
    Find,
    Files,
    Headings,
    Project,
    Panes,
}

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// Which prompt: `command` is the `:` prompt, `search` the `/` and `?`
    /// prompt, `lines` the one that shows only the lines of the document
    /// that match, `find` and `filter` those of a pane, `project` the one
    /// that starts a project search, `files` and `headings` the
    /// finders, and `panes` the finder that sends the selection to a pane.
    kind: Kind,
    /// For `search`: `forward` (the default) or `next`, or else
    /// `backward`, `prev` or `back`.
    direction: Option<Direction>,
    /// For `project`: the `search.tree` `path`.
    path: Option<String>,
    /// For `project`: the `search.tree` `ignore`.
    ignore: Option<bool>,
    /// For `project`: the `search.tree` `scope`.
    scope: Option<String>,
    /// For `project`: the `search.tree` `types`.
    types: Option<Vec<String>>,
    /// For `project`: the `search.tree` `mode`.
    mode: Option<String>,
    /// For `project`: the `search.tree` `case`.
    case: Option<String>,
    /// For `project`: the `search.tree` `word`.
    word: Option<bool>,
    /// For `panes`: the template of the send, as `user.send` takes it.
    template: Option<String>,
}

impl OpenParams {
    /// The presets given, as `search.tree` parameters.
    fn presets(&self) -> serde_json::Map<String, Value> {
        let mut map = serde_json::Map::new();
        let mut put = |name: &str, value: Option<Value>| {
            if let Some(value) = value {
                map.insert(name.to_owned(), value);
            }
        };
        put("path", self.path.as_ref().map(|v| json!(v)));
        put("ignore", self.ignore.map(|v| json!(v)));
        put("scope", self.scope.as_ref().map(|v| json!(v)));
        put("types", self.types.as_ref().map(|v| json!(v)));
        put("mode", self.mode.as_ref().map(|v| json!(v)));
        put("case", self.case.as_ref().map(|v| json!(v)));
        put("word", self.word.map(|v| json!(v)));
        map
    }
}

/// Whether `value` is one of `allowed`, for the preset `name`.
fn check_choice(name: &str, value: Option<&str>, allowed: &[&str]) -> Result<(), Error> {
    match value {
        Some(value) if !allowed.contains(&value) => Err(Error::invalid_params(
            "prompt.open_params",
            format!("`{name}` is one of {}, not `{value}`", allowed.join(", ")),
        )),
        _ => Ok(()),
    }
}

/// What `prompt.accept` answers.
#[derive(Serialize, JsonSchema)]
struct Accepted {
    /// For a `project` prompt: the handle of the `search.tree` job it
    /// started; for a `panes` prompt that of the send.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
}

impl PromptState {
    /// Whether the `prompt` and the `pick` context are wanted on the key
    /// stack ([`apply`]).
    fn contexts(&self) -> (bool, bool) {
        (self.open, self.open && self.kind.is_finder())
    }

    /// The line, when the prompt is open; error 1002 when it is not.
    fn open_line(&self) -> Result<String, Error> {
        if self.open {
            Ok(self.text().to_owned())
        } else {
            Err(Error::nothing_to_do(
                "prompt.not_open",
                "no prompt is open: start with `prompt.open`",
            ))
        }
    }
}

/// Whether a prompt of `kind` records where the view was and puts it
/// back on `prompt.abort`: the command prompt, the one for the lines that match
/// and the finders.
fn keeps_origin(kind: PromptKind) -> bool {
    matches!(kind, PromptKind::Command | PromptKind::Lines) || kind.is_finder()
}

/// Makes way for a prompt that keeps an origin, and records it: another one
/// that is open ends first.
fn open_over(ctx: &mut Context<'_, PromptState>) {
    let prompt = ctx.state_mut();
    let kind = Some(prompt.kind).filter(|&kind| prompt.open && !keeps_origin(kind));
    if kind.is_some() {
        search::abort(ctx);
    }
    origin::record(ctx, kind == Some(PromptKind::Search));
}

/// Puts a prompt of `kind` in place of the one that is open, if any. The
/// caller mirrors it.
fn begin<'a>(ctx: &'a mut Context<'_, PromptState>, kind: PromptKind) -> &'a mut PromptState {
    give_up_send(ctx);
    let prompt = ctx.state_mut();
    prompt.open(kind);
    prompt.candidates.clear();
    prompt.open = true;
    prompt
}

/// Drops the send that the finder of panes holds.
fn give_up_send(ctx: &mut Context<'_, PromptState>) {
    if let Some(job) = panes::give_up(ctx.state_mut()) {
        let _ = ctx.dispatch("job.cancel", json!({ "job": job }));
    }
}

/// Closes the prompt: nothing is drawn of it and its key context goes.
fn close(ctx: &mut Context<'_, PromptState>) {
    give_up_send(ctx);
    let prompt = ctx.state_mut();
    prompt.open = false;
    prompt.candidates.clear();
    prompt.finder = finder::Finder::default();
    mirror(ctx);
}

/// A refusal of the line: its message is on the status line, and the
/// error goes on to the caller.
fn refused(ctx: &mut Context<'_, PromptState>, error: Error) -> Error {
    if let Some(view) = ctx.other_state::<ViewState>() {
        view.set_message(Some(error.message().to_owned()));
    }
    mirror(ctx);
    error
}

/// Hands the view what it draws of the prompt; with none open, the
/// words of a finder's walk go.
fn mirror(ctx: &mut Context<'_, PromptState>) {
    let line = ctx.state_mut().line_view();
    if let Some(view) = ctx.other_state::<ViewState>() {
        if line.is_none() {
            finder::tell(view, None);
        }
        view.prompt = line;
    }
}

fn edit(ctx: &mut Context<'_, PromptState>, p: EditParams) -> Result<EditResult, Error> {
    let forward = |default: bool| match p.direction {
        Some(direction) => direction.is_forward(),
        None => default,
    };
    if matches!(p.action, Action::Select) {
        finder::select(ctx, p.direction)?;
    } else if matches!(p.action, Action::Complete) {
        complete(ctx)?;
    } else {
        let prompt = ctx.state_mut();
        prompt.candidates.clear();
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
            Action::Complete | Action::Select => unreachable!("handled above"),
        }
    }
    search::sync(ctx);
    let prompt = ctx.state_mut();
    let result = EditResult {
        text: prompt.text().to_owned(),
        cursor: prompt.cursor(),
    };
    mirror(ctx);
    Ok(result)
}

/// `tab`: completes the line with `prompt.complete`, the way a shell
/// does, and keeps the candidates for the view when there are several.
fn complete(ctx: &mut Context<'_, PromptState>) -> Result<(), Error> {
    let prompt = ctx.state_mut();
    let params = json!({ "line": prompt.text(), "cursor": prompt.cursor() });
    let found = ctx.dispatch("prompt.complete", params)?;
    let prefix = found["prefix"].as_str().unwrap_or_default();
    let candidates: Vec<String> = found["candidates"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| c.as_str().map(str::to_owned))
        .collect();
    let prompt = ctx.state_mut();
    let rest = prompt.completion_rest(prefix).to_owned();
    prompt.insert(&rest);
    prompt.candidates = if candidates.len() > 1 {
        candidates
    } else {
        Vec::new()
    };
    Ok(())
}

/// Takes the events of a finder's walk and asks again, so that its list
/// grows as the walk goes on, and what the jobs of the finder of panes
/// came to.
pub(crate) fn refresh(session: &mut Session) {
    finder::refresh(session);
    panes::refresh(session);
}

/// Opens the finder of panes for the text of `send`, whose paired pane was
/// refused: no row is selected until the reader moves or types.
pub(crate) fn pick_again(session: &mut Session, send: PaneSend) -> Result<(), Error> {
    if let Some(prompt) = session.state_mut::<PromptState>() {
        prompt.refused = Some(send);
    }
    let params = json!({ "kind": "panes" });
    session.dispatch("prompt.open", params).map(|_| ())
}

/// What the status line says of a paste longer than the limit:
/// `paste cut to 64 KiB`.
fn paste_cut() -> String {
    format!("paste cut to {} KiB", pathlamp_text::PASTE_LIMIT / 1024)
}

/// A terminal paste: with a prompt open it is typed into it, as
/// `prompt.edit action=insert`, made one line first
/// ([`pathlamp_text::paste_line`]: line breaks as spaces, control
/// characters removed, at most 64 KiB). The status line says when it
/// was cut, here or already by the terminal's decoder (`cut`), and
/// otherwise is cleared, as after a key. Returns whether it ran
/// anything: with no prompt open a paste has nowhere to go.
pub(crate) fn paste(session: &mut Session, paste: &str, cut: bool) -> bool {
    if !is_open(session) {
        return false;
    }
    let line = pathlamp_text::paste_line(paste);
    let inserted = session.dispatch(
        "prompt.edit",
        json!({"action": "insert", "text": line.text}),
    );
    let message = match inserted {
        Err(error) => Some(error.message().to_owned()),
        Ok(_) if cut || line.cut => Some(paste_cut()),
        Ok(_) => None,
    };
    if let Some(view) = session.state_mut::<ViewState>() {
        view.set_message(message);
    }
    true
}

/// Closes the open prompt and leaves the view where it is, another command
/// having moved it or the send of the prompt being over; a search being
/// typed ends.
pub(crate) fn leave(session: &mut Session) {
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    let searches = prompt.kind == PromptKind::Search;
    prompt.open = false;
    prompt.origin = None;
    prompt.candidates.clear();
    if let Some(job) = panes::give_up(prompt) {
        let _ = session.dispatch("job.cancel", json!({ "job": job }));
    }
    if searches {
        session.leave_search();
    }
    if let Some(view) = session.state_mut::<ViewState>() {
        finder::tell(view, None);
        view.prompt = None;
    }
}

/// The number of the open prompt, of all that were opened.
pub(crate) fn number(session: &mut Session) -> Option<u64> {
    let prompt = session.state_mut::<PromptState>()?;
    prompt.open.then_some(prompt.number)
}

/// Whether the search prompt is open.
pub(crate) fn is_searching(session: &mut Session) -> bool {
    session
        .state_mut::<PromptState>()
        .is_some_and(|prompt| prompt.open && prompt.kind == PromptKind::Search)
}

/// Whether a prompt is open.
pub(crate) fn is_open(session: &mut Session) -> bool {
    session
        .state_mut::<PromptState>()
        .is_some_and(|prompt| prompt.open)
}

/// What the line that `prompt.accept` last ran asked, when its answer was
/// not complete.
pub(crate) fn take_asked(session: &mut Session) -> Option<Noted> {
    session.state_mut::<PromptState>()?.asked.take()
}

/// The command line that `prompt.accept` last ran, and its answer.
pub(crate) fn take_typed(session: &mut Session) -> Option<(String, Value)> {
    session.state_mut::<PromptState>()?.typed.take()
}

/// The job that the line `prompt.accept` last ran has started.
pub(crate) fn take_started(session: &mut Session) -> Option<String> {
    session.state_mut::<PromptState>()?.started.take()
}

/// Puts the `prompt` context on top of the key stack while a prompt is
/// open, and takes it off when it is not: the last of the layers, so it
/// is above the panes' and the hints'. A prompt with a list of
/// candidates (the file finder) has the `pick` context above it.
pub(crate) fn apply(session: &mut Session) {
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    let (wanted, pick) = prompt.contexts();
    if (wanted, pick) == (prompt.applied, prompt.applied_pick) {
        return;
    }
    let (had, had_pick) = (prompt.applied, prompt.applied_pick);
    prompt.applied = wanted;
    prompt.applied_pick = pick;
    let contexts = session.key_contexts_mut();
    if had_pick {
        contexts.pop();
    }
    if had {
        contexts.pop();
    }
    if wanted {
        contexts.push("prompt".parse().expect("`prompt` is a key context"));
    }
    if pick {
        contexts.push("pick".parse().expect("`pick` is a key context"));
    }
}

/// Whether the key stack holds what [`apply`] would put there, and nothing
/// is left to be given back ([`give_back`]).
pub(crate) fn is_applied(session: &mut Session) -> bool {
    session.state_mut::<PromptState>().is_none_or(|prompt| {
        prompt.given_up.is_none() && prompt.contexts() == (prompt.applied, prompt.applied_pick)
    })
}

/// Takes the `prompt` context, and the `pick` above it, off the key
/// stack for a moment, so that the layers under them can sync;
/// [`apply`] puts them back.
pub(crate) fn release(session: &mut Session) {
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    let had = std::mem::take(&mut prompt.applied);
    let had_pick = std::mem::take(&mut prompt.applied_pick);
    if !had && !had_pick {
        return;
    }
    let contexts = session.key_contexts_mut();
    if had_pick {
        contexts.pop();
    }
    if had {
        contexts.pop();
    }
}

/// The style of the cell under the cursor: the row's own with the
/// reverse attribute toggled, so that the cursor is the one cell of a
/// reversed row that is not. A row that is not reversed gets the cursor
/// cell underlined.
fn cursor_style(row: ratatui::style::Style) -> ratatui::style::Style {
    use ratatui::style::Modifier;
    if row.add_modifier.contains(Modifier::REVERSED) {
        row.remove_modifier(Modifier::REVERSED)
    } else {
        row.add_modifier(Modifier::UNDERLINED)
    }
}

/// The most rows the candidates take above the prompt.
const CANDIDATE_ROWS: usize = 4;

/// Gives row `y` of `buffer` to the prompt: blank cells in `style`, with
/// nothing of what was drawn there, a selection's or a match's attributes
/// included, which setting a style would leave.
fn blank(buffer: &mut Buffer, y: u16, style: ratatui::style::Style) {
    for x in 0..buffer.area.width {
        if let Some(cell) = buffer.cell_mut((x, y)) {
            cell.reset();
            cell.set_style(style);
        }
    }
}

/// Draws the open prompt of `view` on row `y` of `buffer`: its kind's
/// character and the line on the row with the cursor cell set apart, the
/// message on the row above it and the candidates above that.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, y: u16) {
    let Some(prompt) = &view.prompt else { return };
    let width = usize::from(buffer.area.width);
    let style = |class: &str| cell_style(&view.theme.resolve(class));
    let base = style("status");
    blank(buffer, y, base);
    let lead = &prompt.lead;
    let graphemes: Vec<String> = clean(&prompt.text)
        .graphemes(true)
        .map(str::to_owned)
        .collect();
    let at = prompt.cursor.min(graphemes.len());
    let before = format!("{lead}{}", graphemes[..at].concat());
    let under = graphemes.get(at).cloned().unwrap_or_else(|| " ".to_owned());
    let after = graphemes.get(at + 1..).unwrap_or_default().concat();
    let before = truncate_left(&before, width.saturating_sub(3), ellipsis(view.glyphs));
    let cursor = cursor_style(base);
    let mut x = 1;
    for (text, reversed) in [(&before, false), (&under, true), (&after, false)] {
        let Ok(column) = u16::try_from(x) else { break };
        let cell_style = if reversed { cursor } else { base };
        buffer.set_stringn(column, y, text, width.saturating_sub(x + 1), cell_style);
        x += text_width(text);
    }
    let mut above = y;
    let mut over = |buffer: &mut Buffer, text: &str| {
        let Some(row) = above.checked_sub(1) else {
            return;
        };
        above = row;
        let style = style("status.message");
        blank(buffer, row, style);
        buffer.set_stringn(1, row, text, width.saturating_sub(2), style);
    };
    if let Some(message) = view.message_shown() {
        over(buffer, &message);
    }
    for row in candidate_rows(&prompt.candidates, width.saturating_sub(2)) {
        over(buffer, &row);
    }
    if let Some(note) = prompt.note {
        over(buffer, &note.text(view.glyphs));
    }
    draw_list(view, buffer, above);
}

/// The view was presented on a screen of `height` rows: the finder of
/// panes is told, when there was room for a row of its list above the
/// prompt, the message and the candidates.
pub(crate) fn drawn(session: &mut Session, height: u16, width: u16) {
    let view = crate::view::view_state(session);
    let Some(prompt) = &view.prompt else { return };
    let room = usize::from(width).saturating_sub(2);
    let below = candidate_rows(&prompt.candidates, room).len()
        + usize::from(view.message_shown().is_some());
    // The breadcrumbs bar and the prompt take a row each.
    if usize::from(height) > 2 + below
        && let Some(prompt) = session.state_mut::<PromptState>()
    {
        panes::drawn(prompt);
    }
}

/// Draws the finder's list in the rows above `below`, best first from
/// the top, as many as fit: the selected row in the status line's style,
/// the matched characters of each set apart by turning the reverse
/// attribute the other way round from the row's. A heading has a row of
/// its own above them, dim; a list too low for it and two rows goes
/// without.
fn draw_list(view: &ViewState, buffer: &mut Buffer, below: u16) {
    let Some(prompt) = &view.prompt else { return };
    // The screen's rows, as the question's `limit` counts them: the
    // buffer is one row shorter.
    let height = view.size().map_or(buffer.area.height, |size| size.height);
    let rows = finder::rows(height);
    let list = &prompt.list;
    let width = usize::from(buffer.area.width);
    // There is a heading only with rows to name.
    let heading = prompt
        .panes
        .as_ref()
        .filter(|_| !list.is_empty() && rows >= 2 && below >= 3)
        .map(|panes| panes.heading(width, view.glyphs));
    let shown = list
        .len()
        .min(rows)
        .min(usize::from(below) - usize::from(heading.is_some()));
    // A list longer than its rows is scrolled to keep the selected row
    // in the middle, as the contents pane is.
    let first = prompt
        .selected
        .unwrap_or(0)
        .saturating_sub(shown / 2)
        .min(list.len() - shown);
    let selected = cell_style(&view.theme.resolve("status"));
    let plain = ratatui::style::Style::default();
    let top = below.saturating_sub(u16::try_from(shown).unwrap_or(u16::MAX));
    if let (Some(heading), Some(above)) = (heading, top.checked_sub(1)) {
        let dim = cell_style(&view.theme.resolve("dir.hidden"));
        draw_row(view, buffer, above, &heading, &[], dim);
    }
    let listed = list.iter().enumerate().skip(first).take(shown);
    for (y, (n, candidate)) in (top..).zip(listed) {
        let row = if Some(n) == prompt.selected {
            selected
        } else {
            plain
        };
        let laid = prompt.panes.as_ref().map(|p| p.row(n, width, view.glyphs));
        let candidate = laid.as_ref().unwrap_or(candidate);
        draw_row(view, buffer, y, &candidate.text, &candidate.positions, row);
    }
}

/// Draws `text` on row `y` in the style `row`, the characters at
/// `positions` set apart; a text too wide for the row is cut at its end.
fn draw_row(
    view: &ViewState,
    buffer: &mut Buffer,
    y: u16,
    text: &str,
    positions: &[usize],
    row: ratatui::style::Style,
) {
    let width = usize::from(buffer.area.width);
    blank(buffer, y, row);
    let mark = if row
        .add_modifier
        .contains(ratatui::style::Modifier::REVERSED)
    {
        row.remove_modifier(ratatui::style::Modifier::REVERSED)
    } else {
        row.add_modifier(ratatui::style::Modifier::REVERSED)
    };
    let text = clean(text);
    let mut room = width.saturating_sub(2);
    // As wide as it is drawn, one character after the other.
    let cut = panes::cells(&text) > room;
    if cut {
        room = room.saturating_sub(text_width(ellipsis(view.glyphs)));
    }
    let mut x = 1;
    for (at, c) in text.chars().enumerate() {
        let w = text_width(&c.to_string());
        if x - 1 + w > room {
            break;
        }
        let style = if positions.contains(&at) { mark } else { row };
        if let Ok(column) = u16::try_from(x) {
            buffer.set_string(column, y, c.to_string(), style);
        }
        x += w;
    }
    if cut && let Ok(column) = u16::try_from(x) {
        buffer.set_string(column, y, ellipsis(view.glyphs), row);
    }
}

/// The candidates in columns of one width, in at most
/// [`CANDIDATE_ROWS`] rows, the last ending in `...` when some are left
/// out. The bottom row first, the order they are drawn upwards in.
fn candidate_rows(candidates: &[String], room: usize) -> Vec<String> {
    let cleaned: Vec<String> = candidates.iter().map(|c| clean(c)).collect();
    let widest = cleaned.iter().map(|c| text_width(c)).max().unwrap_or(0) + 2;
    let per_row = (room / widest.max(1)).max(1);
    let mut rows: Vec<String> = cleaned
        .chunks(per_row)
        .map(|row| {
            row.iter()
                .map(|c| format!("{c}{}", " ".repeat(widest - text_width(c))))
                .collect::<String>()
                .trim_end()
                .to_owned()
        })
        .collect();
    if rows.len() > CANDIDATE_ROWS {
        rows.truncate(CANDIDATE_ROWS);
        if let Some(last) = rows.last_mut() {
            last.push_str(" ...");
        }
    }
    rows.reverse();
    rows
}

#[cfg(test)]
mod tests {
    use pathlamp_core::Session;

    use super::{PromptKind, PromptState, candidate_rows, leave};
    use crate::view::ViewState;

    /// `:keys.feed` can open a prompt and recall a line in it before the
    /// line that ran it is recorded.
    #[test]
    fn a_line_of_another_prompt_leaves_the_open_one_as_it_is() {
        let mut prompt = PromptState::default();
        for line in ["one", "two"] {
            prompt.open(PromptKind::Search);
            prompt.accept(line);
        }
        prompt.open(PromptKind::Search);
        prompt.recall(true);
        prompt.remember(PromptKind::Command, "keys.feed");
        assert_eq!(prompt.text(), "two");
        prompt.recall(true);
        assert_eq!(prompt.text(), "one", "the recall goes on");
        assert_eq!(prompt.commands, ["keys.feed"]);
    }

    /// The client closes a prompt that a finder was opened under without
    /// `close`: see `leave`.
    #[test]
    fn leaving_a_prompt_takes_the_words_of_a_walk_back() {
        let mut session = Session::with_extensions(&[crate::register]);
        let view = session.state_mut::<ViewState>().unwrap();
        view.set_message(Some("walking: 3 files".to_owned()));
        leave(&mut session);
        let view = session.state_mut::<ViewState>().unwrap();
        assert_eq!(view.message, None);
    }

    fn names(count: usize) -> Vec<String> {
        (0..count)
            .map(|n| char::from(b'a' + n as u8).to_string())
            .collect()
    }

    #[test]
    fn candidates_share_the_columns_of_the_widest() {
        // Width 1 plus 2 spaces: two columns in 6.
        assert_eq!(candidate_rows(&names(4), 6), ["c  d", "a  b"]);
        assert_eq!(candidate_rows(&names(3), 9), ["a  b  c"]);
    }

    #[test]
    fn the_rows_end_at_the_room_given() {
        assert_eq!(candidate_rows(&names(2), 5), ["b", "a"]);
        assert_eq!(candidate_rows(&names(2), 6), ["a  b"]);
    }

    #[test]
    fn four_rows_are_whole_and_more_end_in_dots() {
        assert_eq!(
            candidate_rows(&names(8), 6),
            ["g  h", "e  f", "c  d", "a  b"]
        );
        assert_eq!(
            candidate_rows(&names(10), 6),
            ["g  h ...", "e  f", "c  d", "a  b"]
        );
    }

    #[test]
    fn one_candidate_has_no_dots() {
        assert_eq!(candidate_rows(&names(1), 6), ["a"]);
    }
}
