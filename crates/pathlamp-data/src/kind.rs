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

/// Extensions of XML files that no language names.
const XML_EXTENSIONS: &[&str] = &["xml", "svg", "xsd", "xsl", "xslt", "plist", "rss", "atom"];

impl Kind {
    /// By the extension (`.jsonl`, `.ndjson`, `.json`, `.xml`, `.svg`,
    /// `.xsd`, `.xsl`, `.xslt`, `.plist`, `.rss`, `.atom`), by the
    /// detected language (`json`, `xml`), or, with neither, the first
    /// character of `text` (`{` or `[` for JSON, `<` for XML). HTML is
    /// never data.
    pub fn of(path: &str, language: Option<&str>, text: &str) -> Option<Kind> {
        let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        let extension = extension.as_deref();
        if matches!(extension, Some("jsonl" | "ndjson")) {
            return Some(Kind::JsonLines);
        }
        if let Some(language) = language {
            return if language.eq_ignore_ascii_case("json") {
                Some(Kind::Json)
            } else if language.eq_ignore_ascii_case("xml") {
                Some(Kind::Xml)
            } else {
                None
            };
        }
        match extension {
            Some("json") => return Some(Kind::Json),
            Some(e) if XML_EXTENSIONS.contains(&e) => return Some(Kind::Xml),
            Some("html" | "htm" | "xhtml") => return None,
            _ => {}
        }
        let first = text.trim_start_matches(|c: char| c == '\u{feff}' || is_white_space(c));
        if first.starts_with(['{', '[']) {
            Some(Kind::Json)
        } else if first.starts_with('<') {
            Some(Kind::Xml)
        } else {
            None
        }
    }
}

fn is_white_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}
