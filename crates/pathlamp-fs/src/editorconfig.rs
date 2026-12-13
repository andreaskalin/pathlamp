//! What a file's `.editorconfig` files say about showing it.
//!
//! The files are found and matched by `ec4rs`: every `.editorconfig`
//! from the file's directory upwards, as far as one with `root = true`
//! or the top of the file system, the nearer file winning and, within a
//! file, the later section. Nothing is cached: a lookup opens one
//! candidate file per directory level.

use std::path::Path;

use ec4rs::property::{Charset, IndentSize, TabWidth};
use ec4rs::{ConfigFiles, Properties, PropertiesSource};

/// The EditorConfig properties codeless reads for one file.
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
    let mut properties = Properties::new();
    if let Ok(files) = ConfigFiles::open(path, None::<&Path>) {
        for mut file in files {
            let mut with_file = properties.clone();
            if file.apply_to(&mut with_file, path).is_ok() {
                properties = with_file;
            }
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

/// `width` as a tab width, when it is one.
fn in_range(width: usize) -> Option<u8> {
    u8::try_from(width).ok().filter(|w| (1..=16).contains(w))
}
