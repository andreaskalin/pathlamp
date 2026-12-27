//! What the layout of a formula may cost, weighed beforehand.

use crate::NotDrawn;

pub(super) fn has_dots_that_grow(_tex: &str) -> bool {
    false
}

pub(super) fn allowed(_tree: &str) -> Result<(), NotDrawn> {
    Ok(())
}
