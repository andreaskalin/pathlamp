//! What a file's `.editorconfig` files say about showing it.
//!
//! Every `.editorconfig` counts from the file's directory upwards, as far
//! as one with `root = true` or the top of the file system, the nearer
//! file winning and, within a file, the later section. Nothing is cached:
//! a lookup looks for one candidate file per directory level. One that is
//! not to be read is left out ([`crate::Untold`]).
//!
//! The files are a project's, so they may be made to cost much. What is
//! read has a limit ([`crate::left_out`]), reading a file goes over it
//! once, and matching costs in proportion to its size ([`pattern`]).

mod pattern;

use std::path::Path;

use pathlamp_platform::sight::Sight;

use crate::left_out::SettingsFiles;
use pattern::{Name, Pattern};

/// The longest name of a section, in characters, as the EditorConfig
/// specification has it. A longer one is for no file.
const LONGEST_SECTION: usize = 4096;

/// The longest path, in bytes, that has any properties: Linux opens none
/// that is longer. The cost of a pattern grows with it.
const LONGEST_PATH: usize = 4096;

/// The EditorConfig properties pathlamp reads for one file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EditorConfig {
    /// The columns between tab stops, 1 to 16: `tab_width`, else
    /// `indent_size` when that is a number. A value outside the range
    /// is no value.
    pub tab_width: Option<u8>,
    /// Whether the file is declared to be ISO 8859-1 (`charset = latin1`).
    pub latin1: bool,
}

/// The properties the `.editorconfig` files above `path` give it. A
/// relative `path` is taken from the working directory, and the file
/// itself need not exist. An `.editorconfig` that cannot be read or
/// parsed is as if it were absent, so there is no error. The first that
/// makes them too large together is left out, and no farther one is
/// looked at.
pub fn editorconfig(path: &Path) -> EditorConfig {
    editorconfig_in(&Sight::default(), path)
}

/// [`editorconfig`] in `sight`, which says whether an `.editorconfig` leads
/// away.
pub fn editorconfig_in(sight: &Sight, path: &Path) -> EditorConfig {
    let absolute = match std::env::current_dir() {
        Ok(dir) if path.is_relative() => dir.join(path),
        _ => path.to_path_buf(),
    };
    if absolute.as_os_str().len() > LONGEST_PATH {
        return EditorConfig::default();
    }
    let mut files = SettingsFiles::editorconfigs().in_sight(sight.clone());
    let mut said = Said::default();
    for dir in absolute.ancestors().skip(1) {
        if let Some(text) = files.read(dir, &dir.join(".editorconfig")) {
            let below = absolute.strip_prefix(dir).unwrap_or(&absolute);
            let file = said_by(&text, below);
            said = Said {
                root: file.root,
                tab_width: said.tab_width.or(file.tab_width),
                indent_size: said.indent_size.or(file.indent_size),
                latin1: said.latin1.or(file.latin1),
            };
        }
        if said.root || files.are_full() {
            break;
        }
    }
    let width = |said: Option<Option<u8>>| said.flatten();
    EditorConfig {
        tab_width: width(said.tab_width).or(width(said.indent_size)),
        latin1: said.latin1.unwrap_or(false),
    }
}

/// What a file says about another: for each property the last value, if
/// it has one. A value that means nothing here still hides what a file
/// farther up says.
#[derive(Debug, Clone, Copy, Default)]
struct Said {
    /// Whether no file farther up counts.
    root: bool,
    tab_width: Option<Option<u8>>,
    indent_size: Option<Option<u8>>,
    latin1: Option<bool>,
}

impl Said {
    fn set(&mut self, key: &str, value: &str) {
        // `unset` and `tab` are no numbers either.
        let width = || value.parse().ok().filter(|width| (1..=16).contains(width));
        if key.eq_ignore_ascii_case("tab_width") {
            self.tab_width = Some(width());
        } else if key.eq_ignore_ascii_case("indent_size") {
            self.indent_size = Some(width());
        } else if key.eq_ignore_ascii_case("charset") {
            self.latin1 = Some(value.eq_ignore_ascii_case("latin1"));
        }
    }
}

/// What the `.editorconfig` with the content `text` says about the file
/// at the path `below` its directory. When a line of it cannot be read it
/// says nothing, but that it is the root if that was before any section.
fn said_by(text: &[u8], below: &Path) -> Said {
    let text = text.strip_prefix("\u{feff}".as_bytes()).unwrap_or(text);
    let mut name = None;
    let mut said = Said::default();
    // The section that a line is in, and whether it is for the file, once
    // that has been asked.
    let mut section: Option<(&str, Option<bool>)> = None;
    for line in text.split(|byte| *byte == b'\n') {
        let line = std::str::from_utf8(line).ok().and_then(Line::read);
        match (line, &mut section) {
            (Some(Line::Nothing), _) => {}
            (Some(Line::Section(header)), _) => section = Some((header, None)),
            (Some(Line::Pair(key, value)), None) => {
                if key.eq_ignore_ascii_case("root") {
                    if value.eq_ignore_ascii_case("true") {
                        said.root = true;
                    } else if value.eq_ignore_ascii_case("false") {
                        said.root = false;
                    }
                }
            }
            (Some(Line::Pair(key, value)), Some((header, is_for))) => {
                let is_for = *is_for.get_or_insert_with(|| {
                    header.chars().nth(LONGEST_SECTION).is_none()
                        && Pattern::new(header).is_for(name.get_or_insert_with(|| Name::new(below)))
                });
                if is_for {
                    said.set(key, value);
                }
            }
            (None, section) => {
                return Said {
                    root: said.root && section.is_some(),
                    ..Said::default()
                };
            }
        }
    }
    said
}

/// A line of an `.editorconfig`.
enum Line<'a> {
    /// An empty line or a comment.
    Nothing,
    /// A header, without its brackets.
    Section(&'a str),
    /// A key and its value.
    Pair(&'a str, &'a str),
}

impl Line<'_> {
    /// Reads `line`; nothing when it is no line of such a file.
    fn read(line: &str) -> Option<Line<'_>> {
        const COMMENT: [char; 2] = ['#', ';'];
        let mut line = line.trim();
        if line.is_empty() || line.starts_with(COMMENT) {
            return Some(Line::Nothing);
        }
        // A comment may come after a header.
        if let (Some(bracket), Some(comment)) = (line.rfind(']'), line.rfind(COMMENT))
            && bracket < comment
        {
            line = line[..comment].trim_end();
        }
        let header = line.strip_prefix('[').and_then(|l| l.strip_suffix(']'));
        if let Some(header) = header {
            return (!header.is_empty()).then_some(Line::Section(header));
        }
        let (key, value) = line.split_once('=')?;
        let (key, value) = (key.trim_end(), value.trim_start());
        (!key.is_empty() && !value.is_empty()).then_some(Line::Pair(key, value))
    }
}
