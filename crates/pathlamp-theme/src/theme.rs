use std::collections::BTreeMap;
use std::fmt;

use serde::Deserialize;

use crate::{BackgroundMode, Style, Underline};

const DARK: &str = include_str!("../themes/dark.toml");
const LIGHT: &str = include_str!("../themes/light.toml");

/// Names accepted by [`Theme::builtin`].
pub const BUILTIN_THEMES: &[&str] = &["dark", "light"];

/// A theme file could not be read; the message names the offending key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThemeError(String);

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ThemeError {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: Option<String>,
    base: Option<String>,
    #[serde(default)]
    classes: BTreeMap<String, toml::Table>,
}

/// A mapping from class names to styles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    name: String,
    mode: BackgroundMode,
    classes: BTreeMap<String, Style>,
}

impl Theme {
    /// A built-in theme: `"dark"` or `"light"`.
    #[must_use]
    pub fn builtin(name: &str) -> Option<Theme> {
        let (src, mode) = match name {
            "dark" => (DARK, BackgroundMode::Dark),
            "light" => (LIGHT, BackgroundMode::Light),
            _ => return None,
        };
        let empty = Theme {
            name: name.to_owned(),
            mode,
            classes: BTreeMap::new(),
        };
        Some(
            empty
                .layered(src)
                .expect("built-in theme files are valid (tested)"),
        )
    }

    /// Reads a user theme file, layered over a built-in: `base = "dark"`
    /// (the default) or `"light"`. Only the classes the file names change,
    /// and a named class is replaced whole, not merged field by field.
    ///
    /// # Errors
    /// Malformed TOML, an unknown key (including any background key), a
    /// bad colour or underline value, or an unknown `base`. The message
    /// names the offending key.
    pub fn from_toml(src: &str) -> Result<Theme, ThemeError> {
        let file: File = toml::from_str(src).map_err(|e| ThemeError(e.to_string()))?;
        let base_name = file.base.as_deref().unwrap_or("dark");
        let base = Theme::builtin(base_name).ok_or_else(|| {
            ThemeError(format!(
                "`base`: unknown built-in theme `{base_name}` (expected one of: {})",
                BUILTIN_THEMES.join(", ")
            ))
        })?;
        let mut theme = base;
        if let Some(name) = file.name {
            theme.name = name;
        }
        theme.apply(file.classes)?;
        Ok(theme)
    }

    fn layered(mut self, src: &str) -> Result<Theme, ThemeError> {
        let file: File = toml::from_str(src).map_err(|e| ThemeError(e.to_string()))?;
        self.apply(file.classes)?;
        Ok(self)
    }

    fn apply(&mut self, classes: BTreeMap<String, toml::Table>) -> Result<(), ThemeError> {
        for (class, table) in classes {
            let style = table
                .try_into::<Style>()
                .map_err(|e| ThemeError(format!("classes.\"{class}\": {e}")))?;
            self.classes.insert(class, style);
        }
        Ok(())
    }

    /// The theme's name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the theme is meant for a dark or a light background.
    #[must_use]
    pub fn background_mode(&self) -> BackgroundMode {
        self.mode
    }

    /// The style of `class`: an exact match, else the class with its last
    /// `.segment` dropped, repeatedly, else `text`, else the default.
    #[must_use]
    pub fn resolve(&self, class: &str) -> Style {
        let mut probe = class;
        loop {
            if let Some(style) = self.classes.get(probe) {
                return *style;
            }
            match probe.rfind('.') {
                Some(dot) => probe = &probe[..dot],
                None => break,
            }
        }
        self.classes.get("text").copied().unwrap_or_default()
    }

    /// The style of a run of `class`, `linked` when it belongs to a link:
    /// the style of `class`, and for a linked run the `link` class's
    /// underline over it, and its colour unless `class` has a colour of
    /// its own (`code.inline` keeps its colour and is underlined).
    /// Bold, italic and strikethrough are the class's. A run of a `dir`
    /// class (a directory entry's name) or of `results.link` (a results
    /// list's line) takes the class's style only: no link colour, no
    /// underline.
    #[must_use]
    pub fn resolve_run(&self, class: &str, linked: bool) -> Style {
        let style = self.resolve(class);
        if !linked || class == "dir" || class.starts_with("dir.") || class == "results.link" {
            return style;
        }
        let link = self.resolve("link");
        Style {
            fg: style.fg.or(link.fg),
            underline: if link.underline == Underline::None {
                style.underline
            } else {
                link.underline
            },
            ..style
        }
    }
}
