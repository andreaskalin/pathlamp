//! The order in which definitions of one name are offered to a reader.

use std::path::Path;

use codeless_model::Symbol;

/// Orders `candidates`, the definitions of one name, for a reader at
/// the file `from`: those in that file first, then those in its
/// directory, then the rest, each group by path, then position.
/// Without a `from` there is one group.
pub fn rank(candidates: &mut [Symbol], from: Option<&str>) {
    let directory = from.map(|from| Path::new(from).parent());
    let group = |path: &str| match (from, directory) {
        (Some(from), _) if from == path => 0_u8,
        (_, Some(directory)) if Path::new(path).parent() == directory => 1,
        _ => 2,
    };
    candidates.sort_by(|a, b| {
        let (a, b) = (&a.location, &b.location);
        (group(&a.path), &a.path, a.pos.offset).cmp(&(group(&b.path), &b.path, b.pos.offset))
    });
}
