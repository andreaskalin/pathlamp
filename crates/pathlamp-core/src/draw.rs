//! The drawings of a document's diagrams (`doc.draw`, `view.draw`).

use std::sync::Arc;

/// What a worker calls before it draws; a test holds it.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The slot of the drawings and of the jobs making them.
#[derive(Default)]
pub(crate) struct Drawings {
    hold: Option<Hold>,
}

impl Drawings {
    /// Sets what every worker calls before it draws.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}
