//! Text store: lossy UTF-8, line index, offset ↔ line/col conversion,
//! graphemes, display width, tab expansion, and control-character sanitising.
//!
//! This is a pure crate that performs no I/O.
//!
//! Offsets are byte offsets into the *decoded* (lossy UTF-8) text, which
//! equals the file for valid UTF-8. Each invalid sequence becomes one
//! U+FFFD, and a [`Replacement`] records its decoded offset together with
//! the original byte offset and length. A file declared to be Latin-1
//! is decoded with [`TextStore::from_latin1`] instead, which replaces
//! nothing.

mod cut;
mod json;
mod names;
mod sanitise;
mod store;
mod width;

pub use cut::cut_middle;
pub use json::escape_json;
pub use names::{Place, Sought, places_alone};
pub use sanitise::{
    PASTE_LIMIT, PasteLine, Piece, is_unsafe, is_unsafe_in_url, paste_line, pieces, sanitise,
    sanitise_line,
};
pub use store::{
    LineEnding, Pos, PosSpec, Range, RangeSpec, Replacement, TextError, TextStore,
    byte_order_mark_len, complete_prefix_len,
};
pub use width::{
    AmbiguousWidth, LineUnit, WidthOptions, expand_tabs, grapheme_boundary_at_or_after,
    grapheme_width, graphemes, is_printable_ascii, joins, line_units, next_tab_stop, row_width,
    width_of,
};
