//! The TeX of a formula as an SVG.

use crate::{FormulaSvg, NotDrawn};

/// See [`formula_svg`](crate::formula_svg).
pub(crate) fn svg(_tex: &str, _block: bool) -> Result<FormulaSvg, NotDrawn> {
    Err(NotDrawn::Unsupported)
}
