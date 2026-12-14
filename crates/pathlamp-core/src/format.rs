//! The plan of formatted data (`view.format`, code 6): whether a
//! document is JSON, JSON Lines or XML, valid, and at what depth each
//! of its lines starts ([`pathlamp_data::plan`]).
//!
//! The plan does not depend on the width of any view, so it is made once
//! for a document and revision, here, and a client lays the document out
//! with it. The [`Formats`] slot keeps the last one made for each open
//! document; closing the document drops it, and a new revision makes it
//! again when it is asked for.

use std::collections::HashMap;
use std::sync::Arc;

use pathlamp_data::{Kind, Plan};
use pathlamp_model::{Document, DocumentKind};

/// What a document is as formatted data.
#[derive(Debug, Clone)]
pub enum Format {
    /// Not a document of data: markdown, a directory, a diff, a source
    /// file in another language, text that does not look like data.
    NotData,
    /// Valid: the plan to lay the document out with.
    Ready(Arc<Plan>),
    /// Of a kind of data, and not valid.
    Invalid {
        kind: Kind,
        /// The byte offset in the text where the check stopped.
        offset: usize,
        /// Its line, from 1.
        line: usize,
        /// Its column, in characters from 1.
        col: usize,
        /// In our own words; never a piece of the text.
        message: String,
    },
    /// A line is longer than `format.max_line`: shown as written.
    TooLong {
        /// The length in bytes of the longest line.
        bytes: usize,
    },
    /// The plan is being made by a job.
    Pending {
        /// The job's id, for `job.wait`.
        job: String,
    },
}

/// The plans made so far, by document path, with the revision each was
/// made for.
#[derive(Default)]
pub struct Formats {
    made: HashMap<String, (u64, Format)>,
}

impl Formats {
    /// The document as formatted data, made once for its path and
    /// revision.
    pub fn of(&mut self, document: &Document) -> Format {
        if !matches!(document.kind, DocumentKind::Source | DocumentKind::Text) {
            return Format::NotData;
        }
        if let Some((revision, format)) = self.made.get(&document.path)
            && *revision == document.revision
        {
            return format.clone();
        }
        let text = document.text.text();
        let Some(kind) = Kind::of(&document.path, document.language.as_deref(), text) else {
            return Format::NotData;
        };
        let format = match pathlamp_data::plan(text, kind) {
            Ok(plan) => Format::Ready(Arc::new(plan)),
            Err(stopped) => {
                let before = &text[..stopped.offset.min(text.len())];
                let line = before.matches('\n').count() + 1;
                let col = before
                    .rsplit('\n')
                    .next()
                    .map_or(0, |last| last.chars().count())
                    + 1;
                Format::Invalid {
                    kind,
                    offset: stopped.offset,
                    line,
                    col,
                    message: stopped.message,
                }
            }
        };
        self.made
            .insert(document.path.clone(), (document.revision, format.clone()));
        format
    }

    /// Drops the plan of the document at `path`, which was closed.
    pub(crate) fn close(&mut self, path: &str) {
        self.made.remove(path);
    }
}
