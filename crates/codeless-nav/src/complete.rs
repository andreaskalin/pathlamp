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
    let (dir, name) = typed
        .rsplit_once('/')
        .map_or(("", typed), |(d, n)| (&typed[..d.len() + 1], n));
    let entries_of = |at: &Path| matching(&list_dir(at), dir, name);
    if typed == "~" {
        return home.map(|_| "~/".to_string()).into_iter().collect();
    }
    if let Some(rest) = dir.strip_prefix("~/") {
        return home.map_or_else(Vec::new, |h| entries_of(&h.join(rest)));
    }
    if Path::new(dir).is_absolute() {
        return entries_of(Path::new(dir));
    }
    let beside = from
        .and_then(Path::parent)
        .map(|d| entries_of(&d.join(dir)))
        .unwrap_or_default();
    if beside.is_empty() {
        entries_of(&root.join(dir))
    } else {
        beside
    }
}

/// The words `{dir}{entry}` for the entries that continue `name`.
fn matching(entries: &[(String, bool)], dir: &str, name: &str) -> Vec<String> {
    entries
        .iter()
        .filter(|(entry, _)| entry.starts_with(name))
        .filter(|(entry, _)| name.starts_with('.') || !entry.starts_with('.'))
        .filter(|(entry, _)| !entry.contains(|c: char| c.is_whitespace() || c == '\'' || c == '"'))
        .map(|(entry, is_dir)| format!("{dir}{entry}{}", if *is_dir { "/" } else { "" }))
        .collect()
}
