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
    /// The kind a file claims by its language (`json`, `xml`) or its
    /// extension, without its text: `None` for a file that claims
    /// neither, HTML included.
    pub fn claimed(path: &str, language: Option<&str>) -> Option<Kind> {
        let extension = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
        if matches!(extension.as_deref(), Some("jsonl" | "ndjson")) {
            return Some(Kind::JsonLines);
        }
        if let Some(language) = language {
            if language.eq_ignore_ascii_case("json") {
                return Some(Kind::Json);
            }
            if language.eq_ignore_ascii_case("xml") {
                return Some(Kind::Xml);
            }
        }
        match extension.as_deref() {
            Some("json") => Some(Kind::Json),
            Some(e) if XML_EXTENSIONS.contains(&e) => Some(Kind::Xml),
            _ => None,
        }
    }

    /// By the extension (`.jsonl`, `.ndjson`, `.json`, `.xml`, `.svg`,
    /// `.xsd`, `.xsl`, `.xslt`, `.plist`, `.rss`, `.atom`), by the
    /// detected language (`json`, `xml`), or, with neither, the first
    /// character of `text` (`{` or `[` for JSON, `<` for XML). A text
    /// that starts like JSON and has at least two lines that are not
    /// blank, each of them one JSON value, is JSON Lines (a log piped in
    /// on standard input); a file named `.json` or of the language
    /// `json` is JSON whatever its lines. HTML is never data.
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
            Some(if is_json_lines(text) {
                Kind::JsonLines
            } else {
                Kind::Json
            })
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

/// Whether `text` has two or more lines that are not blank and each is
/// one JSON value. Stops at the first line that is not.
fn is_json_lines(text: &str) -> bool {
    let mut values = 0;
    for range in crate::plan::line_ranges(text) {
        let line = &text[range.clone()];
        if line.bytes().all(crate::json::is_white_space) {
            continue;
        }
        if crate::json::validate(line, range.start == 0, None).is_err() {
            return false;
        }
        values += 1;
    }
    values >= 2
}
