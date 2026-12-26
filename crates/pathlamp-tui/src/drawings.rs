//! The drawings of a markdown document's diagrams (`view.draw`): the
//! `mermaid` code blocks the area shows as rows of text.
//!
//! The core draws them, by jobs (`Session::drawings`), and the layout
//! puts them in their frames (`LayoutOptions::drawings`). The client asks
//! for those of the document and the width shown after every dispatch and
//! at every resize, and lays the document out again when they are others
//! than it has: the end of a job wakes the loop, and that turn's frame
//! shows the drawing. The view stays on the place it shows
//! ([`crate::held`]), as over every new layout the reader did not ask
//! for.
//!
//! A drawing is of one text at one width: a view that shows another text
//! ([`crate::view::follow`]) or has another width
//! ([`DocView::lay_out`]) has none until it has asked again.
//!
//! The rows of a drawing all lead to the whole code of the block, and no
//! cell of them is a character of it. So what is painted by source
//! offset, the colours of the code and the matches of a search, is not
//! painted on them ([`DocView::is_drawn`]).

use pathlamp_core::{Document, Session};
use pathlamp_layout::Drawings;

use crate::mouse::markup_only;
use crate::view::{DocView, view_state};

/// Shows the drawings there are of the document the area shows, and has
/// the core make those that are missing. While the link hints show, the
/// layout waits, as it does for links ([`crate::implicit`]).
pub(crate) fn refresh(session: &mut Session) {
    let view = view_state(session);
    let area = view.area();
    let (Some(_), None) = (view.size(), &area.hints) else {
        return;
    };
    let Some((document, path)) = area.document_shown().zip(area.path.clone()) else {
        return;
    };
    let edition = area.edition();
    // A document that was closed or reloaded meanwhile is not drawn.
    if edition.is_none() || session.edition_of(&path) != edition {
        return;
    }
    let drawings = known(session, &document);
    view_state(session).set_drawings(drawings);
}

/// The drawings there are of `document` at the width the area has now.
pub(crate) fn known(session: &mut Session, document: &Document) -> Drawings {
    let view = view_state(session);
    let (glyphs, area) = (view.glyphs, view.area());
    let (width, measured) = (area.text_width, area.options.width);
    if width == 0 {
        return Drawings::default();
    }
    session.drawings(document, width, measured, glyphs)
}

impl DocView {
    /// Whether layout line `index` is a row of a drawing.
    pub(crate) fn is_drawn(&self, index: usize) -> bool {
        let line = self.layout.lines.get(index);
        line.is_some_and(|line| {
            self.options.drawings.contains_key(&line.block) && !markup_only(line)
        })
    }
}
