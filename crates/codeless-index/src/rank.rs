//! The order in which definitions of one name are offered to a reader.

use codeless_model::Symbol;

/// Orders `candidates`, the definitions of one name, for a reader at
/// the file `from`: those in that file first, then those in its
/// directory, then the rest, each group by path, then position.
/// Without a `from` there is one group.
pub fn rank(_candidates: &mut [Symbol], _from: Option<&str>) {
    todo!("rank the candidates")
}
