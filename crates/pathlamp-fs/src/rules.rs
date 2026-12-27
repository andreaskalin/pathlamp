//! The ignore files of a tree, read here and applied to what a walk
//! finds. The `ignore` crate reads them too, but opens whatever has the
//! name; so it is given their text, for the syntax, and which files
//! apply to an entry, and in what order, is decided here as the crate
//! decides it.
//!
//! The files of a directory hold for all below it, those of the
//! directories above the walk's root too, a repository or not. For an
//! entry the nearest `.ignore` that says anything about it decides, else
//! the nearest `.gitignore`, else the nearest `.git/info/exclude`: an
//! `.ignore` wins over any `.gitignore`, however far up it is.

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::types::Types;
use ignore::{DirEntry, Match};
use pathlamp_platform::hidden::is_hidden;
use pathlamp_platform::paths;
use pathlamp_platform::regular::Patience;

use crate::left_out::SettingsFiles;

/// The ignore files of a directory, the one that wins first.
const FILES: [&[&str]; 3] = [&[".ignore"], &[".gitignore"], &[".git", "info", "exclude"]];

/// What a walk leaves out.
pub(crate) struct Filter {
    /// The ignore files, when they are honoured. A walk asks from one
    /// thread, entry after entry.
    rules: Option<Mutex<Rules>>,
    /// Whether hidden files are left out.
    hidden: bool,
    types: Option<Types>,
}

impl Filter {
    /// The filter of a walk of `root`, whose opens share `patience`: with `ignore` what the ignore
    /// files match is left out, with `hidden` what is hidden, and with
    /// `types` every file of another type.
    pub(crate) fn new(
        root: &Path,
        ignore: bool,
        hidden: bool,
        types: Option<Types>,
        patience: &Patience,
    ) -> Filter {
        let rules = || {
            Mutex::new(Rules::of(
                root,
                SettingsFiles::ignore_files(patience.clone()),
            ))
        };
        Filter {
            rules: ignore.then(rules),
            hidden,
            types,
        }
    }

    /// Whether the walk goes on with `entry`. To be asked about every
    /// entry the walk comes to but the root, a directory before what is
    /// in it, and about nothing in a directory that it said no to.
    pub(crate) fn keeps(&self, entry: &DirEntry) -> bool {
        let path = entry.path();
        let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
        // What a rule or a type asks for is not left out as hidden.
        let mut wanted = false;
        if let Some(rules) = &self.rules {
            let mut rules = rules.lock().unwrap_or_else(PoisonError::into_inner);
            match rules.decide(path, entry.depth(), is_dir) {
                Some(Decision::LeaveOut) => return false,
                Some(Decision::Keep) => wanted = true,
                None => {}
            }
        }
        if let Some(types) = &self.types {
            match types.matched(path, is_dir) {
                Match::Ignore(_) => return false,
                Match::Whitelist(_) => wanted = true,
                Match::None => {}
            }
        }
        wanted || !self.hidden || !is_hidden(path, || entry.metadata().ok())
    }
}

/// What a rule says about an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    LeaveOut,
    Keep,
}

fn decision(rules: &Gitignore, path: &Path, is_dir: bool) -> Option<Decision> {
    match rules.matched(path, is_dir) {
        Match::None => None,
        Match::Ignore(_) => Some(Decision::LeaveOut),
        Match::Whitelist(_) => Some(Decision::Keep),
    }
}

/// The rules in force at a place of a walk.
struct Rules {
    root: PathBuf,
    /// The canonical path of the root, by which the rules above it are
    /// matched.
    real_root: PathBuf,
    /// Those of the directories above the root.
    above: Stacks,
    /// Those of the directories from the root down to the one whose
    /// entries the walk is at.
    within: Stacks,
    /// How many of each stack in `within` there were before each
    /// directory entered, the root first.
    entered: Vec<[usize; FILES.len()]>,
    /// The directory the walk came to last, which it may enter: its
    /// ignore files are read when something in it is asked about.
    next: Option<PathBuf>,
    files: SettingsFiles,
}

/// The files with rules, by name as in [`FILES`], each the nearest last.
type Stacks = [Vec<Gitignore>; FILES.len()];

impl Rules {
    fn of(root: &Path, mut files: SettingsFiles) -> Rules {
        let mut above = Stacks::default();
        let mut real_root = PathBuf::new();
        if root.is_dir()
            && let Ok(real) = paths::canonicalize(root)
        {
            real_root = paths::literal(&real);
            let mut dirs: Vec<&Path> = real_root.ancestors().skip(1).collect();
            dirs.reverse();
            for dir in dirs {
                read_into(&mut above, dir, &mut files);
            }
        }
        Rules {
            root: root.to_path_buf(),
            real_root,
            above,
            within: Stacks::default(),
            entered: Vec::new(),
            next: Some(root.to_path_buf()),
            files,
        }
    }

    /// What the rules say about `path`, an entry `depth` levels below
    /// the root.
    fn decide(&mut self, path: &Path, depth: usize, is_dir: bool) -> Option<Decision> {
        self.go_to(depth);
        self.next = is_dir.then(|| path.to_path_buf());
        // Joined once, and only when there are rules to match it with.
        let mut from_above: Option<PathBuf> = None;
        for (within, above) in self.within.iter().zip(&self.above) {
            let found = within
                .iter()
                .rev()
                .find_map(|rules| decision(rules, path, is_dir));
            if found.is_some() {
                return found;
            }
            if above.is_empty() {
                continue;
            }
            let path = from_above.get_or_insert_with(|| {
                self.real_root
                    .join(path.strip_prefix(&self.root).unwrap_or(path))
            });
            let found = above
                .iter()
                .rev()
                .find_map(|rules| decision(rules, path, is_dir));
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Has the rules in force be those for an entry at `depth`: its
    /// directory's have been read, and those the walk has left are gone.
    fn go_to(&mut self, depth: usize) {
        if depth <= self.entered.len() {
            if let Some(before) = self.entered.get(depth) {
                for (files, before) in self.within.iter_mut().zip(before) {
                    files.truncate(*before);
                }
                self.entered.truncate(depth);
            }
        } else if let Some(dir) = self.next.take() {
            self.entered.push(self.within.each_ref().map(Vec::len));
            read_into(&mut self.within, &dir, &mut self.files);
        }
    }
}

/// Adds the rules of the ignore files in `dir`.
fn read_into(stacks: &mut Stacks, dir: &Path, files: &mut SettingsFiles) {
    for (rules, file) in stacks.iter_mut().zip(FILES) {
        let mut path = dir.to_path_buf();
        path.extend(file);
        let Some(text) = files.read(&path) else {
            continue;
        };
        let mut builder = GitignoreBuilder::new(dir);
        add_text(&mut builder, &text);
        rules.extend(builder.build().ok().filter(|rules| !rules.is_empty()));
    }
}

/// Adds the rules in the `text` of an ignore file, as
/// `GitignoreBuilder::add` does with a file: a byte order mark at the
/// start is none of them, a line that is no pattern is passed over, and
/// the text ends before a line that is not UTF-8. A line that would cost
/// too much ([`costs_too_much`]) is passed over too.
pub(crate) fn add_text(builder: &mut GitignoreBuilder, text: &[u8]) {
    for (number, line) in text.lines().map_while(Result::ok).enumerate() {
        let line = match number {
            0 => line.trim_start_matches('\u{feff}'),
            _ => &line,
        };
        if !costs_too_much(line) {
            let _ = builder.add_line(None, line);
        }
    }
}

/// The longest line that is a rule, in bytes.
const LONGEST_LINE: usize = 4096;

/// The most braces that the line of a rule opens.
const MOST_BRACES: usize = 32;

/// Whether the crate is not to be given `line`: it reads a pattern by a
/// function that calls itself at every brace, until the stack ends.
fn costs_too_much(line: &str) -> bool {
    let mut braces = 0;
    let mut escaped = false;
    for byte in line.bytes() {
        braces += usize::from(byte == b'{' && !escaped);
        escaped = byte == b'\\' && !escaped;
    }
    line.len() > LONGEST_LINE || braces > MOST_BRACES
}

#[cfg(test)]
mod tests {
    use std::fs;

    use ignore::gitignore::GitignoreBuilder;
    use pathlamp_platform::regular::Refusal;

    use super::add_text;
    use crate::{ListOptions, Untold, WalkOptions, list, walk};

    /// The ignore files too large to be read that `find` came to, by
    /// their directories in a tree of `in`, `out`, which the root's
    /// rules leave out, and `.hidden`.
    fn come_to(find: impl FnOnce(&std::path::Path)) -> Vec<String> {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-rules-")
            .tempdir()
            .unwrap();
        let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        fs::write(root.join(".gitignore"), "out\n").unwrap();
        for dir in ["in", "out", ".hidden"] {
            fs::create_dir(root.join(dir)).unwrap();
            fs::write(root.join(dir).join("a.md"), "a\n").unwrap();
            fs::write(root.join(dir).join(".ignore"), vec![b'#'; (1 << 20) + 1]).unwrap();
        }
        let mut untold = Untold::new();
        find(&root);
        untold
            .take()
            .iter()
            .filter_map(|file| file.path.strip_prefix(&root).ok()?.parent())
            .map(|dir| dir.to_str().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn the_ignore_files_of_a_directory_that_is_not_entered_are_not_read() {
        let walked = come_to(|root| assert_eq!(walk(root, WalkOptions::default()).len(), 1));
        assert_eq!(walked, ["in"]);
        let options = ListOptions {
            ignore: true,
            ..ListOptions::default()
        };
        let listed = come_to(|root| assert_eq!(list(root, options).unwrap().len(), 1));
        assert_eq!(listed, [""; 0]);
        let ignored = WalkOptions {
            ignore: false,
            hidden: false,
        };
        let walked = come_to(|root| assert_eq!(walk(root, ignored).len(), 2));
        assert_eq!(walked, [""; 0]);
    }

    /// The ignore files of a walk have 1 MiB together: eight at the
    /// limit fill it, and what comes then is left out, and said to be.
    #[test]
    fn the_ignore_files_of_one_walk_are_read_until_they_fill_1_mib() {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-rules-")
            .tempdir()
            .unwrap();
        let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        let mut rules = "ignored.md\n".to_owned();
        rules.push_str(&"#".repeat((128 << 10) - rules.len()));
        for n in 0..10 {
            let dir = root.join(format!("d{n}"));
            fs::create_dir(&dir).unwrap();
            fs::write(dir.join("ignored.md"), "a\n").unwrap();
            fs::write(dir.join(".gitignore"), &rules).unwrap();
        }
        // Each walk has as much.
        for _ in 0..2 {
            let mut untold = Untold::new();
            let found = walk(&root, WalkOptions::default());
            let dirs = ["d8", "d9"].map(|dir| root.join(dir));
            assert_eq!(found, dirs.each_ref().map(|dir| dir.join("ignored.md")));
            let told: Vec<_> = untold
                .take()
                .into_iter()
                .filter(|file| file.path.starts_with(&root))
                .collect();
            let paths: Vec<_> = told.iter().map(|file| file.path.clone()).collect();
            assert_eq!(paths, dirs.map(|dir| dir.join(".gitignore")));
            assert_eq!(told[0].why, Refusal::NoRoomIn(1 << 20));
        }
    }

    /// Whether `line` in an ignore file leaves `a.md` out.
    fn holds(line: &str) -> bool {
        let mut builder = GitignoreBuilder::new("/r");
        add_text(&mut builder, line.as_bytes());
        let rules = builder.build().unwrap();
        rules.matched("/r/a.md", false).is_ignore()
    }

    #[test]
    fn a_line_that_is_too_long_or_has_too_many_braces_is_no_rule() {
        let long = |bytes: usize| format!("{{a.md,{}}}\r\n", "z".repeat(bytes - 7));
        assert!(holds(&long(4096)));
        assert!(!holds(&long(4097)));
        let nested =
            |count: usize| format!("{{a.md,{}{}", "{z,".repeat(count - 1), "}".repeat(count));
        assert!(holds(&nested(32)));
        assert!(!holds(&nested(33)));
        // Escaped ones open nothing, but after an escaped backslash.
        assert!(holds(&format!("{{a.md,{}}}", "\\{".repeat(100))));
        assert!(!holds(&format!("{{a.md,{}}}", "\\\\{z}".repeat(100))));
        assert!(!holds(&format!("{}\n", "{a,".repeat(16_000))));
    }
}
