//! The TeX of an author, written anew: a stub.

mod list;
mod tokens;

use list::{Environment, Takes};
use tokens::Token;

use crate::NotDrawn;

const MAX_WRITTEN: usize = 20_000;

/// `tex` as it is given to the library.
pub(super) fn written(_tex: &str) -> Result<String, NotDrawn> {
    Err(NotDrawn::Unsupported)
}

#[path = "tex/tests.rs"]
mod tests;

pub(super) use tests::{Argument, samples, samples_within};
