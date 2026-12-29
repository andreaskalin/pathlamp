//! The options registry: every configuration option typed, defaulted and
//! described. It is the built-in-defaults layer and the in-memory
//! get/set/toggle mechanism; reading files and layering come later.
//!
//! Like the command registry, an option's type carries its JSON Schema
//! (via `schemars`) and is also what validates a value: a value is
//! accepted exactly when it deserialises as that type. Pure: no I/O.

use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::path::PathBuf;

use pathlamp_command::{Error, did_you_mean};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub mod clipboard;
mod env;
mod file;

pub use env::flag;
pub use file::{Issue, System, config_file};

/// The default of `source.long_line_threshold`, in bytes.
pub const DEFAULT_LONG_LINE_THRESHOLD: u64 = 20_000;

/// The kind of configuration file a value was read from, lowest layer
/// first: base, then named profiles, then the user file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileLayer {
    Base,
    Profile,
    User,
}

/// Where an option's effective value came from. The layers, later
/// winning: built-in defaults, base, profile, user file, environment
/// (`PATHLAMP`), command line, runtime (`config.set`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    BuiltIn,
    File {
        layer: FileLayer,
        path: PathBuf,
        /// The 1-based line of the value.
        line: usize,
    },
    Environment,
    CommandLine,
    Runtime,
}

impl Source {
    /// The layer's name: `built-in`, `base`, `profile`, `user`,
    /// `command-line` or `runtime`.
    pub fn layer_name(&self) -> &'static str {
        match self {
            Source::BuiltIn => "built-in",
            Source::File { layer, .. } => match layer {
                FileLayer::Base => "base",
                FileLayer::Profile => "profile",
                FileLayer::User => "user",
            },
            Source::Environment => "environment",
            Source::CommandLine => "command-line",
            Source::Runtime => "runtime",
        }
    }
}

/// The value of the `profile` option: one profile name, or several.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
enum ProfileNames {
    One(String),
    Many(Vec<String>),
}

/// The value of `search.case`: how letter case counts in a search.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum CaseMode {
    Sensitive,
    Insensitive,
    Smart,
}

/// The value of `nav.external_open`: what following an external link
/// does with its URL.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum ExternalOpen {
    Copy,
    Command,
    Ask,
}

/// The value of `term.mouse`: whether the viewer uses the mouse.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum MouseMode {
    Auto,
    Never,
}

/// The value of `keys.profile`: the shipped key profile. The names are
/// those of `pathlamp_keymap::PROFILE_NAMES`, which this crate cannot
/// depend on; a test in `pathlamp-core` holds them equal.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum KeyProfile {
    Vi,
    Emacs,
    Less,
}

/// The value of `format.auto`: when a data document opens formatted.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FormatAuto {
    Minified,
    Always,
    Never,
}

/// The value of `format.copy`: what a selection of a formatted view copies.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FormatCopy {
    Source,
    Shown,
}

/// The value of `format.outline_depth`: how deep the outline of a data
/// document goes.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
struct OutlineDepth(#[schemars(range(min = 1, max = 16))] u8);

impl<'de> Deserialize<'de> for OutlineDepth {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let depth = u8::deserialize(deserializer)?;
        if (1..=16).contains(&depth) {
            Ok(OutlineDepth(depth))
        } else {
            Err(serde::de::Error::custom("an outline depth is from 1 to 16"))
        }
    }
}

/// The value of `tabs.width`: the columns between tab stops.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
struct TabWidth(#[schemars(range(min = 1, max = 16))] u8);

impl<'de> Deserialize<'de> for TabWidth {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let width = u8::deserialize(deserializer)?;
        if (1..=16).contains(&width) {
            Ok(TabWidth(width))
        } else {
            Err(serde::de::Error::custom("a tab width is from 1 to 16"))
        }
    }
}

/// The value of `search.history_size`: how many searches a project's
/// history keeps, at least 1.
#[derive(Serialize, JsonSchema)]
#[serde(transparent)]
struct HistorySize(#[schemars(range(min = 1))] u32);

impl<'de> Deserialize<'de> for HistorySize {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let size = u32::deserialize(deserializer)?;
        if size >= 1 {
            Ok(HistorySize(size))
        } else {
            Err(serde::de::Error::custom(
                "a history keeps at least one search",
            ))
        }
    }
}

/// The default of `dir.preview_delay`, in milliseconds: the reload
/// debounce's.
pub const DEFAULT_PREVIEW_DELAY: u64 = 100;

/// The default of `dir.preview_blocks`.
pub const DEFAULT_PREVIEW_BLOCKS: u64 = 64;

/// The default of `search.history_size`.
pub const DEFAULT_HISTORY_SIZE: u32 = 200;

/// The default of `search.max_file_size`, in bytes: 8 MiB.
pub const DEFAULT_MAX_FILE_SIZE: u64 = 8 * 1024 * 1024;

/// The default of `search.result_cap`.
pub const DEFAULT_RESULT_CAP: u64 = 5_000;

/// The default of `changes.limit`.
pub const DEFAULT_CHANGES_LIMIT: u64 = 200;

/// The default of `hooks.rate_limit`: runs of one hook a second.
pub const DEFAULT_HOOK_RATE_LIMIT: u64 = 20;

/// One option as `config.list` reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct OptionInfo {
    pub name: String,
    pub description: String,
    pub default: Value,
    pub value: Value,
    /// The option's JSON Schema.
    pub schema: Value,
}

struct Entry {
    description: String,
    default: Value,
    value: Value,
    source: Source,
    schema: Value,
    accepts: fn(&Value) -> bool,
}

/// The registered options with their current values.
pub struct Options {
    entries: BTreeMap<String, Entry>,
    /// See [`changes`](Options::changes).
    changes: u64,
}

fn accepts<T: DeserializeOwned>(value: &Value) -> bool {
    serde_json::from_value::<T>(value.clone()).is_ok()
}

impl Options {
    /// The options of this build, every one at its default.
    pub fn builtin() -> Self {
        let mut options = Options {
            entries: BTreeMap::new(),
            changes: 0,
        };
        options.register(
            "profile",
            ProfileNames::Many(Vec::new()),
            "The named profiles to layer, a name or a list of names, later \
             winning. Read from the base or the user file; `--profile` \
             replaces it. A profile is `profiles/NAME.toml` in the \
             configuration directory.",
        );
        options.register(
            "tui.breadcrumbs",
            true,
            "Show the breadcrumbs bar at the top of the terminal UI. Not yet \
             in effect.",
        );
        options.register(
            "tui.copy_on_select",
            false,
            "Copy the selection to the clipboard when the mouse button is \
             released after a drag. False leaves the clipboard alone: the \
             selection stands, and `y` copies it. Either way the selection \
             stays after the release.",
        );
        options.register(
            "view.wrap",
            true,
            "Wrap the long lines of a source or text document to the width \
             of the view, a line numbered on its first row only; false \
             chops them, and `view.hscroll` scrolls them sideways (`-S`). \
             Scrolling sideways in a wrapping document chops, as in less, \
             and back at offset 0 the lines wrap again. `view.wrap` outside \
             a table or code block flips it for the document shown. \
             Markdown paragraphs always wrap; its tables and code blocks \
             keep their own choice.",
        );
        options.register(
            "view.join_lines",
            true,
            "Join the lines of a paragraph, list item, quote or footnote \
             and rewrap them to the width: a plain line ending (a soft \
             break) is a space. False keeps the source line endings, for \
             poems and logs pasted without a fence. A hard break (two \
             trailing spaces or a backslash) always ends the line.",
        );
        options.register(
            "view.line_numbers",
            false,
            "Show line numbers in the view (`-N`): a numbered gutter for a source or text file; a markdown file has none. Flip it with `- N` (less) or `#` (vi, emacs), or `config.toggle`.",
        );
        options.register(
            "git.marks",
            true,
            "Mark the changed lines of a file against `HEAD` in a column \
             before the line numbers: `+` added, `~` changed, `-` lines \
             removed before this one. Only in a work tree where a git \
             command (`git.status`, `git.diff`, `git.blame`, `git.show`) \
             has succeeded in this session: opening a file runs no git. \
             false starts no marks job and draws no column.",
        );
        options.register(
            "view.title",
            true,
            "Show the viewer's name and document in the terminal's window \
             title (`pathlamp: <session name> · <file name>`), and give the \
             reader's own title back on exit. false writes no title and \
             touches no title stack, for a reader whose multiplexer or \
             window manager uses the title for something else. Read when \
             pathlamp starts; a terminal that cannot show a title gets none \
             either way.",
        );
        options.register(
            "view.code_line_numbers",
            false,
            "Number the lines of a fenced or indented code block in a \
             markdown file: a gutter inside its frame, counted from 1, \
             that stays put while the block scrolls sideways. Flip it with \
             `config.toggle`.",
        );
        options.register(
            "view.draw",
            true,
            "Draw the diagrams of a markdown file as text, and its formulas as \
             pictures where the terminal can show them. The source is shown \
             until a drawing is ready, and for what cannot be drawn. false \
             always shows the source and starts no drawing.",
        );
        options.register(
            "view.images",
            true,
            "Show the image files of a markdown document, those of its own \
             project, as pictures where the terminal can show them. false \
             shows their text, and no image file is looked at, not even \
             whether it is there. So it is with `view.draw` false, which \
             turns off the diagrams and formulas too.",
        );
        options.register(
            "view.raw_control",
            false,
            "Accepted for `less` compatibility (`-R`): coloured input, a \
             file or pipe holding SGR colour sequences, is shown in colour \
             whatever this is; every other escape sequence is skipped. It \
             never bypasses sanitising: a viewed file cannot emit an \
             escape sequence whatever this is.",
        );
        options.register(
            "format.auto",
            FormatAuto::Minified,
            "Whether a JSON, JSON Lines or XML document is shown formatted \
             when it opens: `minified` when one of its lines is longer than \
             `format.auto_min_line` and would be split into rows; `always`; \
             `never`. `view.format` flips it for the document shown, and the \
             reader's choice then holds. A change applies to a document \
             the reader has not flipped.",
        );
        options.register(
            "format.auto_min_line",
            NonZeroU64::new(200).expect("the default is not zero"),
            "The length in bytes above which a line of a data document \
             counts as minified, for `format.auto`. At least 1. The default \
             is about two rows of a 100-column terminal: an indented \
             lock file's longest line is under 120 bytes, a compact API \
             answer's one line is far over 200.",
        );
        options.register(
            "format.copy",
            FormatCopy::Source,
            "What a selection in a formatted view copies: `source`, the \
             file's text of the range, or `shown`, the rows as shown, \
             indent included.",
        );
        options.register(
            "format.max_line",
            NonZeroU64::new(65_536).expect("the default is not zero"),
            "The length in bytes of the longest line that is formatted; a \
             longer line is shown as written. At least 1.",
        );
        options.register(
            "format.outline_depth",
            OutlineDepth(3),
            "How deep the outline of a JSON or XML document goes, from 1 to \
             16.",
        );
        options.register(
            "search.case",
            CaseMode::Smart,
            "How letter case counts in a search: `sensitive`, \
             `insensitive`, or `smart` (ignore case unless the pattern has \
             an upper-case letter). Not yet in effect.",
        );
        options.register(
            "source.long_line_threshold",
            NonZeroU64::new(DEFAULT_LONG_LINE_THRESHOLD).expect("the default is not zero"),
            "The length in bytes, without the line terminator, above which a \
             line of a source file, or of a markdown code block, is too long \
             to highlight: it is shown as plain text, so a minified bundle \
             or a one-line data file opens without stalling. At least 1. A \
             change applies to documents opened afterwards.",
        );
        options.register(
            "search.history_size",
            HistorySize(DEFAULT_HISTORY_SIZE),
            "How many project searches (`search.tree`) the history of a \
             project keeps, at least 1; the oldest is dropped first. \
             `search.history` lists them, `search.recall` repeats one.",
        );
        options.register(
            "search.result_cap",
            NonZeroU64::new(DEFAULT_RESULT_CAP).expect("the default is not zero"),
            "How many matching lines a project search (`search.tree`) \
             finds, at least 1: it stops at the first one beyond, its \
             result says `capped`, and its results document ends with a \
             line that says so. Read when a search starts.",
        );
        options.register(
            "changes.limit",
            NonZeroU64::new(DEFAULT_CHANGES_LIMIT).expect("the default is not zero"),
            "How many changes the change feed (`user.changes`) keeps, at \
             least 1: the oldest drop off first, so a long agent run does \
             not grow the list without bound. Read when a change is \
             recorded.",
        );
        options.register(
            "search.max_file_size",
            DEFAULT_MAX_FILE_SIZE,
            "The largest file, in bytes, that a project search \
             (`search.tree`) reads; `0` for no limit. A larger file is not \
             searched: the result counts it as `skipped_large` and the \
             results document says how many. The limit keeps a search \
             quick; a file is matched line by line whatever its size. Read \
             when a search starts.",
        );
        options.register(
            "hooks.rate_limit",
            NonZeroU64::new(DEFAULT_HOOK_RATE_LIMIT).expect("the default is not zero"),
            "How many times a second each hook (`[hooks.\"<event>\"]`) may \
             run, at least 1. Events beyond it in the same second are \
             dropped for that hook, never queued. Read each time an event \
             is handled, so a change applies at once.",
        );
        options.register(
            "tabs.width",
            TabWidth(4),
            "The columns between tab stops, from 1 to 16, in every document: \
             source and text files, and the code blocks of markdown. A file \
             whose `.editorconfig` gives it a `tab_width`, or a numeric \
             `indent_size`, is shown with that instead.",
        );
        options.register(
            "term.quit_if_one_screen",
            false,
            "Print the file and quit at once when it fits one screen \
             (`-F`), instead of entering the full-screen view. Applies to \
             a file, not to a directory or standard input.",
        );
        options.register(
            "term.mouse",
            MouseMode::Auto,
            "Mouse reporting in the viewer: `auto` turns it on when the \
             terminal supports it (clicks, drags and the wheel; never \
             reports of every movement), `never` leaves the mouse to the \
             terminal or multiplexer for the whole session. `--mouse` \
             sets it for one run. Read when the viewer starts.",
        );
        options.register(
            "keys.profile",
            KeyProfile::Vi,
            "The key profile: `vi`, `emacs` or `less`. It is the layer of \
             key bindings between the base and the `[keys.<context>]` \
             tables of the user file, and is in effect from the start of \
             the session. `--keys` sets it for one run; `keys.profile` \
             changes it in a running session. Not the configuration \
             profile of `--profile` and `profile`.",
        );
        options.register(
            "clipboard",
            clipboard::Policy::Auto,
            "Which mechanism `clip.copy` uses: `auto` picks `osc52` in a remote \
             session (ssh, or no graphical display on a Unix) and `native` \
             otherwise, and inside a multiplexer (`ZELLIJ`, `TMUX`, `STY`), \
             where the environment is not the reader's, `osc52+native`; \
             `osc52` writes an OSC 52 sequence to the terminal; `native` runs \
             the desktop's clipboard program; `osc52+native` does both with \
             the one text; `command:<cmd>` runs `<cmd>` (split on whitespace, \
             no shell) with the text on its standard input; `off` refuses \
             every copy. `clip.policy` reports and changes it in a running \
             session. Read when the session starts.",
        );
        options.register(
            "nav.external_open",
            ExternalOpen::Copy,
            "What following an external link (`http`, `https`, `mailto`, \
             `ftp`) does with its URL: `copy` copies it (`clip.copy`); \
             `command` starts the program of `nav.external_command` with \
             it; `ask` asks first, and `y` copies it. pathlamp never opens \
             a browser by itself. A URL holding a control character is \
             refused, whatever the value.",
        );
        options.register(
            "nav.external_command",
            String::new(),
            "The program `nav.external_open = command` starts for an \
             `http`, `https` or `mailto` URL: split on whitespace into the \
             program and fixed arguments, with the URL as the last \
             argument. No shell reads it, and it is started, not waited \
             for. Empty: nothing is configured.",
        );
        options.register(
            "editor.command",
            String::new(),
            "The editor `user.open_editor` runs when neither `VISUAL` nor \
             `EDITOR` is set: the program and fixed arguments, split on \
             whitespace, no shell; the file and the position are added in \
             the editor's form. Empty: nothing is configured.",
        );
        options.register(
            "nav.implicit_links",
            true,
            "Make a file name written in a markdown document's prose or \
             inline code (`docs/architecture.md`, `README.md`) a link when \
             it names a file that exists. false lists and follows none and \
             starts no detection job; what was found stays for when it is \
             true again. Read when asked, so a change applies at once.",
        );
        options.register(
            "dir.preview_delay",
            DEFAULT_PREVIEW_DELAY,
            "How long, in milliseconds, `dir.preview` waits before it \
             reads the entry under the cursor. A new `dir.preview` of the \
             same directory in that time cancels the one waiting, so \
             only the entry the cursor rests on is read. Read when \
             `dir.preview` is called.",
        );
        options.register(
            "dir.preview_blocks",
            NonZeroU64::new(DEFAULT_PREVIEW_BLOCKS).expect("the default is not zero"),
            "How many blocks of a file, or entries of a directory, \
             `dir.preview` keeps, at least 1; the preview says \
             `truncated` when there were more. Read when `dir.preview` \
             is called.",
        );
        options.register(
            "term.alternate_screen",
            true,
            "Draw on the terminal's alternate screen, leaving the \
             scrollback as it was; false draws in place and leaves the \
             last screen on the terminal when pathlamp quits (`-X`). A \
             terminal without an alternate screen always draws in \
             place. Read when the viewer starts.",
        );
        options
    }

    fn register<T>(&mut self, name: &str, default: T, description: &str)
    where
        T: Serialize + DeserializeOwned + JsonSchema,
    {
        let default = serde_json::to_value(default).expect("an option default serialises");
        let schema =
            serde_json::to_value(schemars::schema_for!(T)).expect("an option schema serialises");
        let previous = self.entries.insert(
            name.to_owned(),
            Entry {
                description: description.to_owned(),
                value: default.clone(),
                source: Source::BuiltIn,
                default,
                schema,
                accepts: accepts::<T>,
            },
        );
        assert!(previous.is_none(), "option `{name}` registered twice");
    }

    fn entry(&self, name: &str) -> Result<&Entry, Error> {
        self.entries
            .get(name)
            .ok_or_else(|| self.unknown_option(name))
    }

    /// The 1001 error of `name`, which is no option: it carries the
    /// closest option as `data.did_you_mean` when one is close. Only
    /// the registered names are looked at.
    fn unknown_option(&self, name: &str) -> Error {
        match did_you_mean(name, self.entries.keys().map(String::as_str)) {
            Some(meant) => Error::not_found(
                "config.unknown_option",
                format!("no option `{name}`; did you mean `{meant}`?"),
            )
            .with_data("did_you_mean", Value::String(meant.to_owned())),
            None => Error::not_found("config.unknown_option", format!("no option `{name}`")),
        }
    }

    /// The effective value of `name`; 1001 when there is no such option.
    pub fn get(&self, name: &str) -> Result<&Value, Error> {
        self.entry(name).map(|e| &e.value)
    }

    /// Where the effective value of `name` came from; 1001 when there is
    /// no such option.
    pub fn source(&self, name: &str) -> Result<&Source, Error> {
        self.entry(name).map(|e| &e.source)
    }

    /// The profile names the `profile` option selects, in order.
    pub fn profiles(&self) -> Vec<String> {
        match serde_json::from_value(self.entries["profile"].value.clone()) {
            Ok(ProfileNames::One(name)) => vec![name],
            Ok(ProfileNames::Many(names)) => names,
            Err(_) => Vec::new(),
        }
    }

    /// Sets `name` for the running session, as the topmost (`runtime`)
    /// layer. A value that does not fit the option's type is `-32602`
    /// and changes nothing; an unknown name is 1001.
    pub fn set(&mut self, name: &str, value: Value) -> Result<(), Error> {
        self.set_from(name, value, Source::Runtime)
    }

    /// Sets `name` as read from `source`, with the same checks as
    /// [`set`](Options::set).
    pub fn set_from(&mut self, name: &str, value: Value, source: Source) -> Result<(), Error> {
        let entry = self.entry(name)?;
        if !(entry.accepts)(&value) {
            return Err(Error::invalid_params(
                "config.invalid_value",
                format!("`{value}` is not a valid value for `{name}`"),
            ));
        }
        let entry = self
            .entries
            .get_mut(name)
            .expect("the entry was found above");
        entry.value = value;
        entry.source = source;
        self.changes += 1;
        Ok(())
    }

    /// Re-applies the runtime values of `earlier` on top of these
    /// options, so a reload keeps what `config.set` changed.
    /// [`changes`](Options::changes) goes on from those of `earlier`.
    pub fn keep_runtime_of(&mut self, earlier: &Options) {
        self.changes += earlier.changes + 1;
        for (name, entry) in &earlier.entries {
            if entry.source == Source::Runtime {
                let _ = self.set(name, entry.value.clone());
            }
        }
    }

    /// Raised each time an option is set: while it is the same, so is
    /// every value.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    /// Flips a boolean option and returns the new value. An option
    /// that is not boolean is `-32602`; an unknown name is 1001.
    pub fn toggle(&mut self, name: &str) -> Result<bool, Error> {
        let entry = self.entry(name)?;
        let Value::Bool(current) = entry.value else {
            return Err(Error::invalid_params(
                "config.not_boolean",
                format!("`{name}` is not a boolean option"),
            ));
        };
        let new = !current;
        self.set(name, Value::Bool(new))?;
        Ok(new)
    }

    /// Every option, sorted by name.
    pub fn list(&self) -> Vec<OptionInfo> {
        self.entries
            .iter()
            .map(|(name, e)| OptionInfo {
                name: name.clone(),
                description: e.description.clone(),
                default: e.default.clone(),
                value: e.value.clone(),
                schema: e.schema.clone(),
            })
            .collect()
    }
}
