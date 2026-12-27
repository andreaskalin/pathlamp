//! Which directory the ignore rules leave a file out with: what a
//! project search of a document in an ignored folder also searches.

use std::path::{Path, PathBuf};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use pathlamp_platform::paths;
use pathlamp_platform::regular::Patience;

use crate::left_out::SettingsFiles;
use crate::rules::add_text;

/// The outermost directory below `root` that the ignore rules (the
/// `.gitignore` and `.ignore` files from `root` down, and what hides
/// dotfiles) leave out and `file` lies in. When the rules leave out
/// `file` itself but no directory above it, that is the directory
/// `file` is in, unless this is `root`. `None` when a walk of `root`
/// would list `file`, or when `file` is not under `root`. Under a
/// canonical `root` it has the canonical form ([`paths::canonicalize`]).
pub fn ignored_ancestor(root: &Path, file: &Path) -> Option<PathBuf> {
    let relative = paths::below(file, root)?;
    let names: Vec<_> = relative.components().collect();
    let (last, directories) = names.split_last()?;
    let root = paths::literal(root);
    // The rules in force at each level, outermost first.
    let mut files = SettingsFiles::ignore_files(Patience::default());
    let mut rules: Vec<Gitignore> = vec![rules_in(&root, true, &mut files)];
    let mut at = root.clone();
    for name in directories {
        at.push(name);
        if left_out(&rules, &at, true) {
            return Some(paths::plain(at));
        }
        rules.push(rules_in(&at, false, &mut files));
    }
    let own = at.join(last);
    (left_out(&rules, &own, false) && at != root).then(|| paths::plain(at))
}

/// The rules of the ignore files in `dir`; those of the repository's
/// `.git/info/exclude` too when `dir` is the root.
fn rules_in(dir: &Path, root: bool, files: &mut SettingsFiles) -> Gitignore {
    let mut builder = GitignoreBuilder::new(dir);
    let exclude = root.then(|| dir.join(".git").join("info").join("exclude"));
    for file in exclude
        .into_iter()
        .chain([dir.join(".gitignore"), dir.join(".ignore")])
    {
        if let Some(text) = files.read(&file) {
            add_text(&mut builder, &text);
        }
    }
    builder.build().unwrap_or_else(|_| Gitignore::empty())
}

/// Whether a walk leaves `path` out: hidden, or matched by the nearest
/// rule that says anything about it.
fn left_out(rules: &[Gitignore], path: &Path, is_dir: bool) -> bool {
    if path
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"."))
    {
        return true;
    }
    rules
        .iter()
        .rev()
        .find_map(|rules| match rules.matched(path, is_dir) {
            Match::None => None,
            Match::Ignore(_) => Some(true),
            Match::Whitelist(_) => Some(false),
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// The canonical root, and the handle that removes it on drop.
    struct Tree(PathBuf, #[allow(dead_code)] tempfile::TempDir);

    impl Tree {
        fn new() -> Tree {
            let handle = tempfile::Builder::new()
                .prefix("pathlamp-ignored-")
                .tempdir()
                .unwrap();
            fs::create_dir_all(handle.path().join(".git")).unwrap();
            Tree(fs::canonicalize(handle.path()).unwrap(), handle)
        }

        fn write(&self, name: &str, text: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
    }

    #[test]
    fn a_directory_the_root_ignore_file_names_is_the_ancestor() {
        let tree = Tree::new();
        tree.write(".gitignore", "untracked/\n");
        let file = tree.write("untracked/notes.md", "x\n");
        assert_eq!(
            ignored_ancestor(&tree.0, &file),
            Some(tree.0.join("untracked"))
        );
    }

    #[test]
    fn a_directory_whose_own_ignore_file_holds_a_star_is_the_ancestor() {
        let tree = Tree::new();
        tree.write("untracked/.gitignore", "*\n");
        let file = tree.write("untracked/notes.md", "x\n");
        assert_eq!(
            ignored_ancestor(&tree.0, &file),
            Some(tree.0.join("untracked"))
        );
    }

    #[test]
    fn the_outermost_of_nested_ignored_directories_is_the_ancestor() {
        let tree = Tree::new();
        tree.write(".gitignore", "out/\n");
        let file = tree.write("out/deep/more/notes.md", "x\n");
        assert_eq!(ignored_ancestor(&tree.0, &file), Some(tree.0.join("out")));
    }

    #[test]
    fn a_hidden_directory_is_ignored() {
        let tree = Tree::new();
        let file = tree.write(".notes/a.md", "x\n");
        assert_eq!(
            ignored_ancestor(&tree.0, &file),
            Some(tree.0.join(".notes"))
        );
    }

    #[test]
    fn a_file_a_walk_lists_has_no_ancestor() {
        let tree = Tree::new();
        tree.write(".gitignore", "target/\n");
        let file = tree.write("src/a.md", "x\n");
        assert_eq!(ignored_ancestor(&tree.0, &file), None);
    }

    #[test]
    fn an_ignored_file_directly_in_the_root_has_no_ancestor() {
        let tree = Tree::new();
        tree.write(".gitignore", "scratch.md\n");
        let file = tree.write("scratch.md", "x\n");
        assert_eq!(ignored_ancestor(&tree.0, &file), None);
    }

    #[test]
    fn a_file_outside_the_root_has_no_ancestor() {
        let tree = Tree::new();
        let other = Tree::new();
        let file = other.write("a.md", "x\n");
        assert_eq!(ignored_ancestor(&tree.0, &file), None);
    }

    #[test]
    fn an_ignored_file_in_a_listed_directory_gives_that_directory() {
        let tree = Tree::new();
        tree.write("docs/.gitignore", "*.tmp\n");
        let file = tree.write("docs/x.tmp", "x\n");
        assert_eq!(ignored_ancestor(&tree.0, &file), Some(tree.0.join("docs")));
    }
}
