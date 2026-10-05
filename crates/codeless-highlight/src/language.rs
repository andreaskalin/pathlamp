//! Language resolution: fence info string to language id.

/// A canonical language id such as `rust`. Two info strings that name the
/// same language resolve to equal ids.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct LanguageId(&'static str);

impl LanguageId {
    pub fn as_str(&self) -> &'static str {
        self.0
    }
}

/// Alias table: canonical id first, then the aliases.
const LANGUAGES: &[(&str, &[&str])] = &[
    ("rust", &["rs"]),
    ("javascript", &["js", "node", "mjs"]),
    ("typescript", &["ts"]),
    ("python", &["py", "python3"]),
    ("shell", &["sh", "bash", "zsh", "shell", "console"]),
    ("c", &["h"]),
    ("cpp", &["c++", "cc", "cxx", "hpp"]),
    ("go", &["golang"]),
    ("ruby", &["rb"]),
    ("java", &[]),
    ("json", &[]),
    ("toml", &[]),
    ("yaml", &["yml"]),
    ("markdown", &["md"]),
    ("html", &["htm"]),
    ("css", &[]),
    ("sql", &[]),
    ("diff", &["patch"]),
];

/// Resolves a fence info string to a language id. Only the first word is
/// used (`rust,ignore` and `rust title=x` name `rust`); case is ignored.
/// An unrecognised string resolves to `None`: plain text, not an error.
pub fn resolve_language(info: &str) -> Option<LanguageId> {
    let word = info
        .split(|c: char| c.is_whitespace() || c == ',' || c == '{')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if word.is_empty() {
        return None;
    }
    LANGUAGES
        .iter()
        .find(|(id, aliases)| *id == word || aliases.contains(&word.as_str()))
        .map(|(id, _)| LanguageId(id))
}
