//! What a file's `.editorconfig` files say about showing it.
//!
//! The files are matched by `ec4rs`: every `.editorconfig`
//! from the file's directory upwards, as far as one with `root = true`
//! or the top of the file system, the nearer file winning and, within a
//! file, the later section. Nothing is cached: a lookup looks for one
//! candidate file per directory level. The files are read here, and only
//! their text is given to `ec4rs`: one that is not to be read is left out
//! ([`crate::Untold`]).

#[cfg(test)]
mod pattern;

use std::io::Cursor;
use std::path::Path;

use ec4rs::property::{Charset, IndentSize, TabWidth};
use ec4rs::{ConfigParser, Properties, PropertiesSource};

use crate::left_out::settings;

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
/// parsed is as if it were absent, so there is no error.
pub fn editorconfig(path: &Path) -> EditorConfig {
    let absolute = match std::env::current_dir() {
        Ok(dir) if path.is_relative() => dir.join(path),
        _ => path.to_path_buf(),
    };
    let path = absolute.as_path();
    let mut properties = Properties::new();
    for (dir, mut file) in files_above(path).into_iter().rev() {
        let mut with_file = properties.clone();
        let below = path.strip_prefix(dir).unwrap_or(path);
        if file.apply_to(&mut with_file, below).is_ok() {
            properties = with_file;
        }
    }
    let tab_width = match properties.get::<TabWidth>() {
        Ok(TabWidth::Value(width)) => in_range(width),
        Err(_) => None,
    };
    let indent_size = || match properties.get::<IndentSize>() {
        Ok(IndentSize::Value(size)) => in_range(size),
        Ok(IndentSize::UseTabWidth) | Err(_) => None,
    };
    EditorConfig {
        tab_width: tab_width.or_else(indent_size),
        latin1: properties.get::<Charset>() == Ok(Charset::Latin1),
    }
}

/// The `.editorconfig` files that apply to the file at the absolute
/// `path`, each with its directory, the nearest first.
fn files_above(path: &Path) -> Vec<(&Path, ConfigParser<Cursor<Vec<u8>>>)> {
    let mut files = Vec::new();
    for dir in path.ancestors().skip(1) {
        let Some(text) = settings(&dir.join(".editorconfig")) else {
            continue;
        };
        if let Ok(file) = ConfigParser::new(Cursor::new(text)) {
            let is_root = file.is_root;
            files.push((dir, file));
            if is_root {
                break;
            }
        }
    }
    files
}

/// `width` as a tab width, when it is one.
fn in_range(width: usize) -> Option<u8> {
    u8::try_from(width).ok().filter(|w| (1..=16).contains(w))
}
