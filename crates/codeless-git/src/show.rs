//! Parsing `git show` output into a commit document.

/// The parent ids in the header of `git show --format=raw` output.
pub fn parents(_text: &str) -> Vec<String> {
    todo!("commit-show")
}
