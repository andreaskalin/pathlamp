//! The session's navigation state: the open documents, which one is
//! current, and the current location with its generation. Pure; the
//! commands that read files and report it are in `doc` and `session`.

use codeless_model::{Document, Location};
use codeless_text::Pos;

/// The open documents, keyed by resolved absolute path (`docs/decisions.md`,
/// P4: there are no ids), the current one, and the current location.
#[derive(Default)]
pub(crate) struct Open {
    /// In the order of last opening, so the last is the most recent.
    documents: Vec<Document>,
    current: Option<String>,
    location: Option<Location>,
    generation: u64,
}

impl Open {
    /// Adds `document` unless its path is open already, makes it current
    /// and sets the location to its start, raising the generation.
    /// Opening an open path keeps the document it has, and counts as
    /// the most recent opening.
    pub(crate) fn open(&mut self, document: Document) -> &Document {
        let path = document.path.clone();
        match self.documents.iter().position(|d| d.path == path) {
            Some(index) => {
                let existing = self.documents.remove(index);
                self.documents.push(existing);
            }
            None => self.documents.push(document),
        }
        self.make_current(Some(path));
        self.documents.last().expect("a document was just pushed")
    }

    /// Closes the document at `path`; false when it is not open. If it
    /// was current, the most recently opened remaining document, or
    /// none, becomes current, and the location follows it.
    pub(crate) fn close(&mut self, path: &str) -> bool {
        let Some(index) = self.documents.iter().position(|d| d.path == path) else {
            return false;
        };
        self.documents.remove(index);
        if self.current.as_deref() == Some(path) {
            let fallback = self.documents.last().map(|d| d.path.clone());
            self.make_current(fallback);
        }
        true
    }

    pub(crate) fn get(&self, path: &str) -> Option<&Document> {
        self.documents.iter().find(|d| d.path == path)
    }

    pub(crate) fn documents(&self) -> &[Document] {
        &self.documents
    }

    pub(crate) fn current(&self) -> Option<&Document> {
        self.get(self.current.as_deref()?)
    }

    pub(crate) fn location(&self) -> Option<&Location> {
        self.location.as_ref()
    }

    /// Raised each time the session itself moves the current location.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    fn make_current(&mut self, path: Option<String>) {
        self.location = path.as_ref().map(|path| {
            Location::new(
                path.clone(),
                Pos {
                    offset: 0,
                    line: 1,
                    col: 1,
                },
            )
        });
        self.current = path;
        self.generation += 1;
    }
}

#[cfg(test)]
mod tests {
    use codeless_text::TextStore;

    use super::*;

    fn doc(path: &str) -> Document {
        Document::from_text(path, TextStore::from_bytes(b"x\n"))
    }

    fn paths(open: &Open) -> Vec<&str> {
        open.documents().iter().map(|d| d.path.as_str()).collect()
    }

    #[test]
    fn nothing_is_open_at_first() {
        let open = Open::default();
        assert!(open.current().is_none());
        assert!(open.location().is_none());
        assert_eq!(open.generation(), 0);
    }

    #[test]
    fn opening_makes_the_document_current_and_moves_the_location() {
        let mut open = Open::default();
        open.open(doc("/a"));
        assert_eq!(open.current().unwrap().path, "/a");
        let location = open.location().unwrap();
        assert_eq!((location.path.as_str(), location.pos.line), ("/a", 1));
        assert_eq!(open.generation(), 1);
    }

    #[test]
    fn opening_an_open_path_keeps_one_entry_and_raises_the_generation() {
        let mut open = Open::default();
        open.open(doc("/a"));
        open.open(doc("/b"));
        open.open(doc("/a"));
        assert_eq!(paths(&open), ["/b", "/a"]);
        assert_eq!(open.current().unwrap().path, "/a");
        assert_eq!(open.generation(), 3);
    }

    #[test]
    fn closing_the_current_falls_back_to_the_most_recent_remaining() {
        let mut open = Open::default();
        for p in ["/a", "/b", "/c"] {
            open.open(doc(p));
        }
        assert!(open.close("/c"));
        assert_eq!(open.current().unwrap().path, "/b");
        assert_eq!(open.location().unwrap().path, "/b");
        assert!(open.close("/b"));
        assert!(open.close("/a"));
        assert!(open.current().is_none());
        assert!(open.location().is_none());
    }

    #[test]
    fn closing_another_document_leaves_current_and_generation_alone() {
        let mut open = Open::default();
        open.open(doc("/a"));
        open.open(doc("/b"));
        let generation = open.generation();
        assert!(open.close("/a"));
        assert_eq!(open.current().unwrap().path, "/b");
        assert_eq!(open.generation(), generation);
    }

    #[test]
    fn closing_what_is_not_open_changes_nothing() {
        let mut open = Open::default();
        open.open(doc("/a"));
        assert!(!open.close("/z"));
        assert_eq!(paths(&open), ["/a"]);
        assert_eq!(open.generation(), 1);
    }
}
