//! A markdown document as it is written (`view.format`): the file's text,
//! one line to a line, with the links the parse found.
//!
//! It is a document beside the session's, which stays the markdown one:
//! its id, path and revision are those of the session's, its kind is
//! `source` and its language `markdown`, by which nothing takes a text
//! that begins with `{` for JSON. A client lays it out in the place of the
//! rendered one, and asks the session everything else.
//!
//! A link keeps the id it has in the markdown document, which is what
//! `nav.follow` looks up. All of what is written of it is the link, its
//! brackets and its target too; of a link in another (an image) the inner
//! one has its text. One over several lines is a span on each.

use pathlamp_model::{Document, DocumentKind};

/// `document`, a markdown document, as it is written.
pub fn as_written(document: &Document) -> Document {
    let lines = Document::from_text(document.path.clone(), document.text.clone());
    Document {
        id: document.id.clone(),
        kind: DocumentKind::Source,
        revision: document.revision,
        language: Some("markdown".to_owned()),
        tab_width: document.tab_width,
        ..lines
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_model::{BlockKind, DocumentKind};
    use pathlamp_text::TextStore;

    use super::*;

    fn markdown(text: &str) -> Document {
        let store = TextStore::from_bytes(text.as_bytes());
        let mut document = pathlamp_markdown::parse("doc.md", store);
        document.id = "the-id".to_owned();
        document.revision = 7;
        document.tab_width = Some(3);
        document
    }

    #[test]
    fn it_is_the_same_document_with_a_line_block_to_each_line() {
        let text = "---\nt: 1\n---\n\n# T\r\n\na\nb";
        let rendered = markdown(text);
        let written = as_written(&rendered);
        assert_eq!(written.kind, DocumentKind::Source);
        assert_eq!(written.language.as_deref(), Some("markdown"));
        assert_eq!(
            (written.id.as_str(), written.path.as_str()),
            ("the-id", "doc.md")
        );
        assert_eq!((written.revision, written.tab_width), (7, Some(3)));
        assert!(written.text.is_same(&rendered.text), "the text is shared");
        let lines: Vec<&str> = written
            .blocks
            .iter()
            .map(|block| {
                assert_eq!(block.kind, BlockKind::Line);
                &text[block.source.start.offset..block.source.end.offset]
            })
            .collect();
        assert_eq!(lines, ["---", "t: 1", "---", "", "# T", "", "a", "b"]);
    }
}
