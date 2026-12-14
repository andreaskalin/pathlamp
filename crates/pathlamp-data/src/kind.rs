/// What kind of data a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// One JSON value.
    Json,
    /// One JSON value per line.
    JsonLines,
}

impl Kind {
    /// By the extension (`.jsonl`, `.ndjson`, `.json`), by the detected
    /// language (`json`), or, with neither, the first character of `text`.
    pub fn of(path: &str, language: Option<&str>, text: &str) -> Option<Kind> {
        let _ = (path, language, text);
        todo!()
    }
}
