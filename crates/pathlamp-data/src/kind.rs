/// What kind of data a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One JSON value.
    Json,
    /// One JSON value per line.
    JsonLines,
    /// One XML document.
    Xml,
}

impl Kind {
    /// By the extension (`.jsonl`, `.ndjson`, `.json`), by the detected
    /// language (`json`), or, with neither, the first character of `text`.
    pub fn of(path: &str, language: Option<&str>, text: &str) -> Option<Kind> {
        let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        if matches!(extension.as_deref(), Some("jsonl" | "ndjson")) {
            return Some(Kind::JsonLines);
        }
        if let Some(language) = language {
            return language.eq_ignore_ascii_case("json").then_some(Kind::Json);
        }
        if extension.as_deref() == Some("json") {
            return Some(Kind::Json);
        }
        let first = text.trim_start_matches(|c: char| c == '\u{feff}' || is_white_space(c));
        first.starts_with(['{', '[']).then_some(Kind::Json)
    }
}

fn is_white_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}
