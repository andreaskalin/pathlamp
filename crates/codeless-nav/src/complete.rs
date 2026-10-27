//! Path completion for the command line.

use std::path::Path;

/// The path words that continue `typed`: the entries of its directory
/// part whose names start with the last segment, directories with a
/// trailing `/`. Every word starts with `typed`, with a leading `~` kept.
///
/// The directory part resolves as `fs.resolve` resolves a target: `~` and
/// `~/…` are under `home` (no home: no candidates); an absolute part is
/// listed as written; a relative one is listed beside the document
/// `from` and, when nothing there matches, under `root`.
pub fn complete_path(
    typed: &str,
    from: Option<&Path>,
    root: &Path,
    home: Option<&Path>,
    list_dir: &dyn Fn(&Path) -> Vec<(String, bool)>,
) -> Vec<String> {
    let _ = (typed, from, root, home, list_dir);
    Vec::new()
}
