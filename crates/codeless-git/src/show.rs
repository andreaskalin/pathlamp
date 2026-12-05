//! Parsing `git show` output into a commit document.

/// The parent ids in the header of `git show --format=raw` output.
///
/// The header is the lines from the `commit` line to the first empty
/// line; output that does not start with a `commit` line (a blob, a
/// tree) has none.
pub fn parents(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    if !lines.next().is_some_and(|line| line.starts_with("commit ")) {
        return Vec::new();
    }
    lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.strip_prefix("parent "))
        .map(str::to_owned)
        .collect()
}
