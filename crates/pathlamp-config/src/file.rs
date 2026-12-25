//! Configuration files: applying TOML text to the options, and finding
//! the file. Pure: text and an environment lookup in, results out; the
//! reading belongs to the caller.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use crate::{FileLayer, Options, Source};

/// One problem found in a configuration file. It never stops the rest
/// of the file from applying.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The 1-based line the problem is on.
    pub line: usize,
    pub message: String,
}

/// The 1-based line of byte offset `at` in `text`.
fn line_of(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

/// The top-level table that holds key bindings (`[keys.<context>]`),
/// which the keymap reads from the same file. Under it a sub-table is a
/// context and is skipped here; a plain value is an option
/// (`keys.profile`).
const KEYS_TABLE: &str = "keys";

/// The top-level table that holds user commands
/// (`[commands.<name>]`), which `pathlamp-ext` reads from the same file
/// and reports on itself. Nothing under it is an option.
const COMMANDS_TABLE: &str = "commands";

/// The top-level table that holds hooks (`[hooks."<event>"]`), which
/// `pathlamp-ext` reads from the same file and reports on itself. As
/// under `keys`, a sub-table is skipped here and a plain value is an
/// option (`hooks.rate_limit`).
const HOOKS_TABLE: &str = "hooks";

/// The top-level table that holds open-with rules
/// (`[open_with.<ext>]`), which `pathlamp-ext` reads from the same file
/// and reports on itself. Nothing under it is an option.
const OPEN_WITH_TABLE: &str = "open_with";

/// The top-level table that holds the terminals to send text to
/// (`[send.<tool>]`) and the instruction templates
/// (`[send.templates.<name>]`), which `pathlamp-ext` reads from the same
/// file and reports on itself. Nothing under it is an option.
const SEND_TABLE: &str = "send";

/// The file a table is applied from.
struct Origin<'a> {
    layer: FileLayer,
    path: &'a Path,
}

impl Options {
    /// Applies the TOML `text` to the options. A table is a dotted
    /// prefix: `[tui]` with `breadcrumbs = false` sets `tui.breadcrumbs`.
    /// Text that is not TOML changes nothing; otherwise a value that
    /// does not fit its option, and a key that is no option, are
    /// reported and skipped while every other value applies. The
    /// `[keys.<context>]` tables are not options and are skipped silently;
    /// a plain value under `keys` is an option. Nothing under `commands`
    /// is an option either, nor is anything under `open_with` or `send`; under
    /// `hooks`, as under `keys`, a sub-table is a hook and is skipped.
    ///
    /// The values are recorded as read from the file at `path`, as its
    /// `layer`. A profile file cannot select profiles: `profile` there is
    /// reported and skipped.
    pub fn apply_toml(&mut self, text: &str, layer: FileLayer, path: &Path) -> Vec<Issue> {
        let table = match DeTable::parse(text) {
            Ok(table) => table,
            Err(error) => {
                let at = error.span().map_or(0, |span| span.start);
                return vec![Issue {
                    line: line_of(text, at),
                    message: error.message().to_owned(),
                }];
            }
        };
        let mut issues = Vec::new();
        let origin = Origin { layer, path };
        self.apply_table(text, &origin, "", table.get_ref(), &mut issues);
        // The table's order is not the file's order unless a dependency
        // turns on `toml`'s order-preserving feature, so sort here.
        issues.sort_by_key(|issue| issue.line);
        issues
    }

    fn apply_table(
        &mut self,
        text: &str,
        origin: &Origin<'_>,
        prefix: &str,
        table: &DeTable<'_>,
        out: &mut Vec<Issue>,
    ) {
        for (key, value) in table {
            if (prefix == KEYS_TABLE || prefix == HOOKS_TABLE)
                && matches!(value.get_ref(), DeValue::Table(_))
            {
                continue;
            }
            if prefix.is_empty()
                && (key.get_ref() == COMMANDS_TABLE
                    || key.get_ref() == OPEN_WITH_TABLE
                    || key.get_ref() == SEND_TABLE)
            {
                continue;
            }
            let name = if prefix.is_empty() {
                key.get_ref().to_string()
            } else {
                format!("{prefix}.{}", key.get_ref())
            };
            self.apply_entry(text, origin, &name, value, out);
        }
    }

    fn apply_entry(
        &mut self,
        text: &str,
        origin: &Origin<'_>,
        name: &str,
        value: &Spanned<DeValue<'_>>,
        out: &mut Vec<Issue>,
    ) {
        let line = line_of(text, value.span().start);
        if let Err(unknown) = self.get(name) {
            match value.get_ref() {
                DeValue::Table(table) => self.apply_table(text, origin, name, table, out),
                _ => out.push(Issue {
                    line,
                    message: unknown.message().to_owned(),
                }),
            }
            return;
        }
        if name == "profile" && origin.layer == FileLayer::Profile {
            out.push(Issue {
                line,
                message: "a profile cannot select profiles".to_owned(),
            });
            return;
        }
        let parsed = ValueDeserializer::parse(&text[value.span()])
            .map_err(|e| e.to_string())
            .and_then(|d| Value::deserialize(d).map_err(|e| e.to_string()));
        let source = Source::File {
            layer: origin.layer,
            path: origin.path.to_path_buf(),
            line,
        };
        let result = parsed.and_then(|v| {
            self.set_from(name, v, source)
                .map_err(|e| e.message().to_owned())
        });
        if let Err(message) = result {
            out.push(Issue {
                line,
                message: format!("option `{name}`: {message}"),
            });
        }
    }
}

/// The family of systems whose places for a reader's configuration
/// [`config_file`] knows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum System {
    /// Linux, macOS and the other Unixes.
    Unix,
    Windows,
}

impl System {
    /// Whether `path` names the same place whatever the current drive
    /// and directory are. Decided from the text: [`Path::is_absolute`]
    /// answers for the system this was built for.
    fn is_absolute(self, path: &Path) -> bool {
        let text = path.as_os_str().as_encoded_bytes();
        match self {
            System::Unix => text.starts_with(b"/"),
            System::Windows => {
                let separator = |byte: &u8| matches!(byte, b'/' | b'\\');
                match text {
                    [drive, b':', root, ..] => drive.is_ascii_alphabetic() && separator(root),
                    // A share: `\\server\name`.
                    [first, second, share @ ..] if separator(first) && separator(second) => {
                        let mut parts = share.split(separator);
                        parts.by_ref().take(2).filter(|p| !p.is_empty()).count() == 2
                    }
                    _ => false,
                }
            }
        }
    }
}

/// The configuration file to read: `flag` (`--config`), else
/// `$PATHLAMP_CONFIG`, else `pathlamp/config.toml` under
/// `$XDG_CONFIG_HOME` (an absolute one only), else under the reader's
/// own configuration directory: `~/.config` on [`System::Unix`],
/// `%APPDATA%` (an absolute one only) on [`System::Windows`], where
/// `HOME` is not asked, so that every shell finds the same file. `env`
/// looks a variable up; empty values count as unset. `None` when there
/// is nowhere to look.
pub fn config_file(
    system: System,
    flag: Option<&Path>,
    env: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let var = |name: &str| env(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let absolute = |name: &str| var(name).filter(|path| system.is_absolute(path));
    if let Some(flag) = flag {
        return Some(flag.to_path_buf());
    }
    if let Some(path) = var("PATHLAMP_CONFIG") {
        return Some(path);
    }
    let base = match absolute("XDG_CONFIG_HOME") {
        Some(xdg) => xdg,
        None => match system {
            System::Unix => var("HOME")?.join(".config"),
            System::Windows => absolute("APPDATA")?,
        },
    };
    Some(base.join("pathlamp").join("config.toml"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file chosen on Windows when only `APPDATA` is set.
    fn under_appdata(appdata: &str) -> Option<PathBuf> {
        config_file(System::Windows, None, |name| {
            (name == "APPDATA").then(|| OsString::from(appdata))
        })
    }

    #[test]
    fn a_share_takes_a_server_and_a_name_with_either_separator() {
        for share in ["//server/share", r"\\server/share", r"\\?\C:\dir"] {
            assert!(under_appdata(share).is_some(), "{share}");
        }
        for not_one in [r"\\", r"\\server", r"\\server\", r"\\\share"] {
            assert_eq!(under_appdata(not_one), None, "{not_one}");
        }
    }
}
