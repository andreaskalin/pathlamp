//! TeX as commands, signs and groups: a stub.

use crate::NotDrawn;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Token<'a> {
    Command(&'a str),
    Open,
    Close,
}

pub(super) fn tokens(_tex: &str) -> Result<Vec<Token<'_>>, NotDrawn> {
    Ok(Vec::new())
}
