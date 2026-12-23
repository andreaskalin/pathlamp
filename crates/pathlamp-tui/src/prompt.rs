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
//! as typed; `prompt.abort` closes the prompt and puts the view back.
//! `prompt.open kind=search`, `find`, `filter` and `project` open the
//! prompts of the [`search`] submodule, which hand the line to the
//! core's search session, to the focused pane or to a project search.
//!
//! While a prompt is open the `prompt` key context is on top of the
//! stack ([`apply`], [`release`]) and the prompt is drawn on the last
//! row ([`draw`]), the candidates of the last `tab` and the message
//! above it. A terminal paste into an open prompt is an insert too
//! ([`paste`]).

use pathlamp_core::Session;
use pathlamp_core::command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
    parse_command_string,
};
use ratatui::buffer::Buffer;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tui_input::{Input, InputRequest};
use unicode_segmentation::UnicodeSegmentation;

use crate::status::{clean, ellipsis, text_width, truncate_left};
use crate::style::cell_style;
use crate::view::{Position, ViewState};

mod finder;
mod search;

/// Which prompt is open, and so which history ring it recalls from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PromptKind {
    /// The `:` command prompt.
    #[default]
    Command,
    /// The `/` and `?` search prompt.
    Search,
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
}

impl PromptKind {
    /// Whether the prompt has a list of candidates to select from.
    fn is_finder(self) -> bool {
        matches!(self, Self::Files | Self::Headings)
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
    /// Where the view was when the prompt opened, while it is open.
    origin: Option<Origin>,
    /// For a search prompt: whether it looks backward (`?`).
    backward: bool,
    /// What the open `search` or `filter` prompt last handed to
    /// `search.update` or `pane.filter`: the line, when it is in effect.
    applied_text: String,
    /// The pane the open `find` or `filter` prompt works on.
    pane: Option<String>,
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
    /// The file finder's list, selection and walk.
    finder: finder::Finder,
    /// What the last `tab` found, when it found more than one.
    candidates: Vec<String>,
    /// Whether the `prompt` context is on the session's key stack.
    applied: bool,
    /// Whether the `pick` context is on it, above `prompt`.
    applied_pick: bool,
    /// Whether a search was accepted and the view has not caught up
    /// with its jump yet ([`crate::search_mode`]).
    searched: bool,
}

/// What `prompt.abort` puts back: the session's location, the history
/// entry the session was at, and the view.
struct Origin {
    index: usize,
    /// The location of the entry at `index`, as `nav.history` gives it.
    recorded: Value,
    /// The session's location, as `session.info` gives it: after a
    /// `doc.close`, it can be in another file than the entry at `index`.
    location: Value,
    position: Option<Position>,
}

impl Origin {
    /// The entry of `list`, what `nav.history` returned, that has the
    /// location: the one the session was at, or, when that is of another
    /// file (after a `doc.close`), the one a jump since recorded it as,
    /// right after it. `None` when neither is in its file.
    fn entry(&self, list: &Value) -> Option<usize> {
        let path = self.location["path"].as_str()?;
        [self.index, self.index + 1]
            .into_iter()
            .find(|&index| entry(list, index)["path"].as_str() == Some(path))
    }

    /// Finds the entry the session was at again in `list` after
    /// entries were removed (P103): the last up to its number in the
    /// entry's own file, which after a `doc.close` is not the location's,
    /// that is as it was or has the location, which a jump since records
    /// there; else the last in that file. Unchanged when there is none:
    /// the document is gone, and so is the way back to it.
    fn renumber(&mut self, list: &Value) {
        let Some(path) = self.recorded["path"].as_str() else {
            return;
        };
        let last = |is: &dyn Fn(&Value) -> bool| {
            (0..=self.index).rev().find(|&index| {
                let location = entry(list, index);
                location["path"].as_str() == Some(path) && is(location)
            })
        };
        self.index = last(&|location| *location == self.recorded || *location == self.location)
            .or_else(|| last(&|_| true))
            .unwrap_or(self.index);
    }
}

/// The location of entry `index` of what `nav.history` returned; null
/// when there is none.
fn entry(list: &Value, index: usize) -> &Value {
    &list["entries"][index]["location"]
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
    /// The finder's list, and the row selected in it.
    list: Vec<finder::Candidate>,
    selected: usize,
}

impl PromptState {
    /// Starts an empty line for a prompt of `kind`. The kill ring and
    /// the histories stay.
    pub fn open(&mut self, kind: PromptKind) {
        self.kind = kind;
        self.set_line(String::new());
        self.recall = None;
        self.draft.clear();
        self.finder = finder::Finder::default();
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

    fn line_view(&self) -> Option<PromptLine> {
        self.open.then(|| PromptLine {
            lead: match (self.kind, self.backward) {
                (PromptKind::Command, _) => ":".to_owned(),
                (PromptKind::Search, true) => "?".to_owned(),
                (PromptKind::Search | PromptKind::Find, _) => "/".to_owned(),
                (PromptKind::Filter, _) => "&".to_owned(),
                (PromptKind::Project, _) if self.preset.is_empty() => "*".to_owned(),
                (PromptKind::Project, _) => format!("project ({}): ", preset_words(&self.preset)),
                (PromptKind::Files, _) => ">".to_owned(),
                (PromptKind::Headings, _) => "#".to_owned(),
            },
            text: self.text().to_owned(),
            cursor: self.cursor(),
            candidates: self.candidates.clone(),
            list: self.finder.list.clone(),
            selected: self.finder.selected,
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
        match self.kind {
            PromptKind::Command => &mut self.commands,
            PromptKind::Search | PromptKind::Find => &mut self.searches,
            PromptKind::Filter => &mut self.filters,
            PromptKind::Project => &mut self.projects,
            PromptKind::Files => &mut self.finds,
            PromptKind::Headings => &mut self.headings,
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

#[derive(Deserialize, JsonSchema)]
enum Direction {
    #[serde(rename = "forward", alias = "next")]
    Forward,
    #[serde(rename = "back", alias = "backward", alias = "prev")]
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

/// Registers `prompt.edit`, with the [`PromptState`] it works on, and
/// the commands that open, run and close the prompt.
pub(crate) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(PromptState::default())?;
    finder::register(registry)?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.open",
            Layer::View,
            Stability::Unstable,
            "Opens the prompt `kind`, with an empty line. `command` is the \
             `:` prompt: it records the history entry and the view to put \
             back on `prompt.abort`. `search` is the `/` and `?` prompt \
             (`direction` `forward`, the default, or `backward`): it \
             starts a search (`search.start`), each change of the line \
             calls `search.update`, `prompt.accept` is `search.accept` \
             and `prompt.abort` is `search.abort`. `find` and `filter` \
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
             selected heading's line (`nav.goto`, a jump). `direction` \
             is for `search` only (error -32602, invalid params, otherwise).",
        ),
        |ctx: &mut Context<'_, PromptState>, p: OpenParams| {
            let kind = match p.kind {
                Kind::Command => PromptKind::Command,
                Kind::Search => PromptKind::Search,
                Kind::Find => PromptKind::Find,
                Kind::Filter => PromptKind::Filter,
                Kind::Project => PromptKind::Project,
                Kind::Files => PromptKind::Files,
                Kind::Headings => PromptKind::Headings,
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
                let mut restored = None;
                if ctx.state_mut().open && !keeps_origin(ctx.state_mut().kind) {
                    restored = search::abort(ctx);
                }
                record_origin(ctx, restored.as_ref());
                if let Err(error) = finder::open(ctx, kind) {
                    let prompt = ctx.state_mut();
                    if !prompt.open {
                        prompt.origin = None;
                    }
                    return Err(error);
                }
                return Ok(Empty {});
            }
            if kind != PromptKind::Command {
                let backward = matches!(p.direction, Some(Direction::Back));
                search::open(ctx, kind, backward, presets)?;
                return Ok(Empty {});
            }
            let mut restored = None;
            if ctx.state_mut().open && !keeps_origin(ctx.state_mut().kind) {
                restored = search::abort(ctx);
            }
            record_origin(ctx, restored.as_ref());
            let prompt = ctx.state_mut();
            prompt.open(PromptKind::Command);
            prompt.candidates.clear();
            prompt.open = true;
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
             of them. A `project` prompt answers the handle of the \
             `search.tree` job it started as `{job}`; the others answer \
             nothing. Error 1002 (prompt.not_open) when no prompt is open.",
        ),
        |ctx: &mut Context<'_, PromptState>, _: NoParams| {
            let line = ctx.state_mut().open_line()?;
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
            match ctx.dispatch(&method, params) {
                Ok(_) => {
                    let prompt = ctx.state_mut();
                    prompt.accept(&line);
                    mirror(ctx);
                    Ok(Accepted { job: None })
                }
                Err(error) => {
                    let prompt = ctx.state_mut();
                    prompt.open = true;
                    prompt.origin = origin;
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
             while the prompt was open. Error 1002 (prompt.not_open) when \
             no prompt is open.",
        ),
        |ctx: &mut Context<'_, PromptState>, _: NoParams| {
            ctx.state_mut().open_line()?;
            if !keeps_origin(ctx.state_mut().kind) {
                let _ = search::abort(ctx);
                return Ok(Empty {});
            }
            let origin = ctx.state_mut().origin.take();
            close(ctx);
            let Some(origin) = origin else {
                return Ok(Empty {});
            };
            let list = ctx.dispatch("nav.history", json!({}))?;
            let shown = ctx.dispatch("session.info", json!({}))?;
            let index = list["index"].as_u64().and_then(|i| usize::try_from(i).ok());
            if index == Some(origin.index) && shown["location"]["path"] == origin.location["path"] {
                if let (Some(view), Some(position)) =
                    (ctx.other_state::<ViewState>(), origin.position)
                {
                    view.restore(position);
                }
            } else if let Some(index) = origin.entry(&list) {
                // The entry is where the view was; the session shows it
                // again with its view.
                ctx.dispatch("nav.jump", json!({ "index": index }))?;
            }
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
             default back), `delete_word_back`, `move_char` and \
             `move_word` (`direction`, default forward), `move_line` \
             (`direction` back to the start, forward to the end; default \
             forward), `kill_line` (`direction` forward to the end of the \
             line, the default, or back to its start), `kill_to_start`, \
             `yank` (inserts the last killed text, which consecutive kills \
             extend), `transpose` (swaps the graphemes around the cursor), \
             `history` (`direction` back to an older entry, the \
             default, or forward to a newer one; replaces the line) and \
             `complete` (`prompt.complete` on the line and the cursor: \
             inserts what the candidates share beyond the word typed, and \
             lists them below the prompt when there are several) and \
             `select` (`direction` `next`, the default, or `prev`: moves \
             the selection of a finder's list one row, staying at the \
             ends; error 1002, prompt.no_list, in a prompt with no list). \
             Movement and deletion are by grapheme and Unicode word. \
             Returns the `text` and the `cursor` in graphemes. Error 1005 \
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
    Filter,
    Find,
    Files,
    Headings,
    Project,
}

#[derive(Deserialize, JsonSchema)]
struct OpenParams {
    /// Which prompt: `command` is the `:` prompt, `search` the `/` and `?`
    /// prompt, `find` and `filter` those of a pane, `project` the one
    /// that starts a project search.
    kind: Kind,
    /// For `search`: `forward` or `backward`.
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
    /// started.
    #[serde(skip_serializing_if = "Option::is_none")]
    job: Option<String>,
}

impl PromptState {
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

/// The history entry the session is at, and its location.
fn current_entry(ctx: &mut Context<'_, PromptState>) -> (usize, Value) {
    let list = ctx.dispatch("nav.history", json!({})).unwrap_or_default();
    let index = list["index"].as_u64().unwrap_or(0);
    let index = usize::try_from(index).unwrap_or(0);
    (index, entry(&list, index).clone())
}

/// Whether a prompt of `kind` records where the view was and puts it
/// back on `prompt.abort`: the command prompt and the finders.
fn keeps_origin(kind: PromptKind) -> bool {
    kind == PromptKind::Command || kind.is_finder()
}

/// Records where the view is, for `prompt.abort`, unless a prompt that
/// keeps an origin is open already. `restored` is the location that the
/// abort of a search, made just before, put the session back at: the
/// view follows the session on its next turn only, so it still shows
/// the match, and the origin is the place the search began.
fn record_origin(ctx: &mut Context<'_, PromptState>, restored: Option<&Value>) {
    if !ctx.state_mut().open {
        let shown = ctx
            .other_state::<ViewState>()
            .and_then(|view| view.active().position());
        let location = ctx
            .dispatch("session.info", json!({}))
            .map(|info| info["location"].clone())
            .unwrap_or_default();
        let (index, recorded) = current_entry(ctx);
        let origin = Origin {
            index,
            recorded,
            location,
            position: restored
                .and_then(|location| began(location, shown))
                .or(shown),
        };
        ctx.state_mut().origin = Some(origin);
    }
}

/// The place of the location a search was aborted to: its line, top
/// line and horizontal scroll, and the cursor's offset while the column
/// cursor is on in `shown`.
fn began(location: &Value, shown: Option<Position>) -> Option<Position> {
    let line = usize::try_from(location["pos"]["line"].as_u64()?).ok()?;
    let top_line = usize::try_from(location["view"]["top_line"].as_u64()?).ok()?;
    let hscroll = usize::try_from(location["view"]["hscroll"].as_u64().unwrap_or(0)).ok()?;
    let offset = shown.and_then(|place| place.offset).and_then(|_| {
        location["pos"]["offset"]
            .as_u64()
            .and_then(|offset| usize::try_from(offset).ok())
    });
    Some(Position {
        line,
        offset,
        top_line,
        hscroll,
    })
}

/// Closes the prompt: nothing is drawn of it and its key context goes.
fn close(ctx: &mut Context<'_, PromptState>) {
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

/// Hands the view what it draws of the prompt.
fn mirror(ctx: &mut Context<'_, PromptState>) {
    let line = ctx.state_mut().line_view();
    if let Some(view) = ctx.other_state::<ViewState>() {
        view.prompt = line;
    }
}

fn edit(ctx: &mut Context<'_, PromptState>, p: EditParams) -> Result<EditResult, Error> {
    let forward = |default: bool| match p.direction {
        Some(Direction::Forward) => true,
        Some(Direction::Back) => false,
        None => default,
    };
    if matches!(p.action, Action::Select) {
        finder::select(ctx, p.direction.as_ref())?;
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
/// grows as the walk goes on.
pub(crate) fn refresh(session: &mut Session) {
    finder::refresh(session);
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

/// Whether a prompt is open.
pub(crate) fn is_open(session: &mut Session) -> bool {
    session
        .state_mut::<PromptState>()
        .is_some_and(|prompt| prompt.open)
}

/// Whether a prompt is open that takes the keys from the cursor mode:
/// any but the search prompt, which the mode searches with.
pub(crate) fn leaves_cursor_mode(session: &mut Session) -> bool {
    session
        .state_mut::<PromptState>()
        .is_some_and(|prompt| prompt.open && prompt.kind != PromptKind::Search)
}

/// A reload moved the place the view shows: the command prompt that is
/// open gives back, on `prompt.abort`, the place the view shows now
/// (the re-anchored one, since the prompt does not move the view), not
/// the position of the old revision. A search prompt records none: its
/// session holds the re-anchored start. The reader who scrolled while
/// the prompt was open is back at the re-anchored place too; the client
/// cannot re-anchor a position of its own.
pub(crate) fn reanchor_origin(session: &mut Session) {
    let position = session
        .state_mut::<ViewState>()
        .and_then(|view| view.active().position());
    if let Some(origin) = session
        .state_mut::<PromptState>()
        .filter(|prompt| prompt.open && keeps_origin(prompt.kind))
        .and_then(|prompt| prompt.origin.as_mut())
    {
        origin.position = position;
    }
}

/// `doc.close` took entries out of the history (P103): the command
/// prompt or finder that is open finds the entry it was opened at again
/// in `list`, what `nav.history` returns now ([`crate::closed`]).
pub(crate) fn renumber_origin(session: &mut Session, list: &Value) {
    if let Some(origin) = session
        .state_mut::<PromptState>()
        .filter(|prompt| prompt.open && keeps_origin(prompt.kind))
        .and_then(|prompt| prompt.origin.as_mut())
    {
        origin.renumber(list);
    }
}

/// Whether a search was accepted since this was last asked.
pub(crate) fn take_searched(session: &mut Session) -> bool {
    session
        .state_mut::<PromptState>()
        .is_some_and(|prompt| std::mem::take(&mut prompt.searched))
}

/// Puts the `prompt` context on top of the key stack while a prompt is
/// open, and takes it off when it is not: the last of the layers, so it
/// is above the panes' and the hints'. A prompt with a list of
/// candidates (the file finder) has the `pick` context above it.
pub(crate) fn apply(session: &mut Session) {
    let Some(prompt) = session.state_mut::<PromptState>() else {
        return;
    };
    let wanted = prompt.open;
    let pick = prompt.open && prompt.kind.is_finder();
    if wanted == prompt.applied && pick == prompt.applied_pick {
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

/// Draws the open prompt of `view` on row `y` of `buffer`: its kind's
/// character and the line on the row with the cursor cell set apart, the
/// message on the row above it and the candidates above that.
pub(crate) fn draw(view: &ViewState, buffer: &mut Buffer, y: u16) {
    let Some(prompt) = &view.prompt else { return };
    let width = usize::from(buffer.area.width);
    let style = |class: &str| cell_style(&view.theme.resolve(class));
    let base = style("status");
    buffer.set_string(0, y, " ".repeat(width), base);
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
        buffer.set_string(0, row, " ".repeat(width), style);
        buffer.set_stringn(1, row, text, width.saturating_sub(2), style);
    };
    if let Some(message) = view.message.as_deref() {
        over(buffer, &clean(message));
    }
    for row in candidate_rows(&prompt.candidates, width.saturating_sub(2)) {
        over(buffer, &row);
    }
    draw_list(view, buffer, above);
}

/// Draws the finder's list in the rows above `below`, best first from
/// the top, as many as fit: the selected row in the status line's style,
/// the matched characters of each set apart by turning the reverse
/// attribute the other way round from the row's.
fn draw_list(view: &ViewState, buffer: &mut Buffer, below: u16) {
    let Some(prompt) = &view.prompt else { return };
    let width = usize::from(buffer.area.width);
    // The screen's rows, as the question's `limit` counts them: the
    // buffer is one row shorter.
    let height = view.size().map_or(buffer.area.height, |size| size.height);
    let shown = prompt
        .list
        .len()
        .min(finder::rows(height))
        .min(usize::from(below));
    // A list longer than its rows is scrolled to keep the selected row
    // in the middle, as the contents pane is.
    let first = prompt
        .selected
        .saturating_sub(shown / 2)
        .min(prompt.list.len() - shown);
    let selected = cell_style(&view.theme.resolve("status"));
    let plain = ratatui::style::Style::default();
    for (n, candidate) in prompt.list.iter().skip(first).take(shown).enumerate() {
        let Some(y) = below.checked_sub(u16::try_from(shown - n).unwrap_or(u16::MAX)) else {
            continue;
        };
        let row = if first + n == prompt.selected {
            selected
        } else {
            plain
        };
        buffer.set_string(0, y, " ".repeat(width), row);
        let mark = if row
            .add_modifier
            .contains(ratatui::style::Modifier::REVERSED)
        {
            row.remove_modifier(ratatui::style::Modifier::REVERSED)
        } else {
            row.add_modifier(ratatui::style::Modifier::REVERSED)
        };
        let mut room = width.saturating_sub(2);
        let cut = text_width(&clean(&candidate.text)) > room;
        if cut {
            room = room.saturating_sub(text_width(ellipsis(view.glyphs)));
        }
        let mut x = 1;
        for (at, c) in clean(&candidate.text).chars().enumerate() {
            let w = text_width(&c.to_string());
            if x - 1 + w > room {
                break;
            }
            let style = if candidate.positions.contains(&at) {
                mark
            } else {
                row
            };
            if let Ok(column) = u16::try_from(x) {
                buffer.set_string(column, y, c.to_string(), style);
            }
            x += w;
        }
        if cut && let Ok(column) = u16::try_from(x) {
            buffer.set_string(column, y, ellipsis(view.glyphs), row);
        }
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
    use serde_json::{Value, json};

    use super::{Origin, candidate_rows};

    fn at(path: &str, line: u64) -> Value {
        json!({"path": path, "pos": {"line": line}})
    }

    fn list(entries: &[Value], index: usize) -> Value {
        let entries: Vec<Value> = entries.iter().map(|l| json!({"location": l})).collect();
        json!({"entries": entries, "index": index})
    }

    /// An origin at an entry that has its location.
    fn origin(index: usize, location: Value) -> Origin {
        origin_beside(index, location.clone(), location)
    }

    /// An origin at the entry `recorded`, with the session elsewhere.
    fn origin_beside(index: usize, recorded: Value, location: Value) -> Origin {
        Origin {
            index,
            recorded,
            location,
            position: None,
        }
    }

    #[test]
    fn the_entry_of_the_origin_is_the_one_it_was_at_or_the_one_a_jump_added_after_it() {
        let at_entry = origin(1, at("/b", 2));
        let entries = [at("/a", 1), at("/b", 2), at("/c", 1)];
        assert_eq!(at_entry.entry(&list(&entries, 2)), Some(1));
        let after_a_close = origin(1, at("/a", 5));
        assert_eq!(after_a_close.entry(&list(&entries, 2)), None);
        let entries = [at("/a", 1), at("/b", 2), at("/a", 5), at("/g", 3)];
        assert_eq!(after_a_close.entry(&list(&entries, 3)), Some(2));
    }

    #[test]
    fn renumbering_finds_the_origin_below_its_number_or_leaves_it() {
        let mut moved = origin(3, at("/b", 2));
        moved.renumber(&list(&[at("/b", 1), at("/b", 2)], 1));
        assert_eq!(moved.index, 1, "the same location");
        let mut reloaded = origin(3, at("/b", 2));
        reloaded.renumber(&list(&[at("/b", 1), at("/a", 7)], 1));
        assert_eq!(reloaded.index, 0, "the same file");
        let mut gone = origin(3, at("help:keys", 1));
        gone.renumber(&list(&[at("/b", 1), at("/a", 7)], 1));
        assert_eq!(gone.index, 3);
    }

    #[test]
    fn renumbering_finds_the_entry_by_its_own_path_when_another_file_was_shown() {
        let mut origin = origin_beside(3, at("/g", 5), at("/a", 1));
        origin.renumber(&list(&[at("/a", 30), at("/g", 5), at("/a", 70)], 1));
        assert_eq!(origin.index, 1);
        let mut reloaded = origin_beside(3, at("/g", 5), at("/a", 1));
        reloaded.renumber(&list(&[at("/a", 30), at("/g", 7), at("/a", 70)], 1));
        assert_eq!(reloaded.index, 1, "the entry has moved to another line");
    }

    #[test]
    fn renumbering_takes_the_entry_as_it_was_before_a_later_one_of_the_same_file() {
        // The reader moved to line 55 since; the entry says so only when
        // the session leaves it.
        let mut origin = origin_beside(2, at("/a", 50), at("/a", 55));
        origin.renumber(&list(&[at("/a", 30), at("/a", 50), at("/a", 70)], 1));
        assert_eq!(origin.index, 1);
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
