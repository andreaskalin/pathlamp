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
//!
//! The files are a project's, so they may be made to cost much. How much
//! of them holds has limits ([`FileRules`]), and what does not is said
//! ([`leave_out`]).

mod wildcards;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use globset::Glob;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::types::Types;
use ignore::{DirEntry, Match};
use pathlamp_platform::hidden::is_hidden;
use pathlamp_platform::paths;
use pathlamp_platform::regular::{Patience, Refusal};

use crate::left_out::{SettingsFiles, leave_out};
use wildcards::{Name, RegexOf, Wildcards};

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
pub(crate) enum Decision {
    LeaveOut,
    Keep,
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
type Stacks = [Vec<FileRules>; FILES.len()];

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
                read_into(&mut above, dir, &mut files, InForce::default());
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
                .find_map(|rules| rules.decide(path, is_dir));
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
                .find_map(|rules| rules.decide(path, is_dir));
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// Has the rules in force be those for an entry at `depth`: its
    /// directory's have been read, and those the walk has left are gone.
    fn go_to(&mut self, depth: usize) {
        if let Some(before) = self.entered.get(depth) {
            for (files, before) in self.within.iter_mut().zip(before) {
                files.truncate(*before);
            }
            self.entered.truncate(depth);
        } else if depth > self.entered.len()
            && let Some(dir) = self.next.take()
        {
            self.entered.push(self.within.each_ref().map(Vec::len));
            let above = InForce::of(self.above.iter().flatten());
            read_into(&mut self.within, &dir, &mut self.files, above);
        }
    }
}

/// Adds the rules of the ignore files in `dir` to `stacks`, beside which
/// there are `others` in force.
fn read_into(stacks: &mut Stacks, dir: &Path, files: &mut SettingsFiles, others: InForce) {
    for (at, file) in FILES.iter().enumerate() {
        let mut path = dir.to_path_buf();
        path.extend(*file);
        if let Some(text) = files.read(&path) {
            let within = InForce::of(stacks.iter().flatten());
            let in_force = InForce {
                wildcards: others.wildcards + within.wildcards,
                costly: others.costly + within.costly,
            };
            let rules = FileRules::of(&path, dir, &text, in_force);
            stacks[at].extend(rules);
        }
    }
}

/// The most rules with wildcards that hold of one file. A plain rule is
/// looked up, whatever their number; one with a wildcard is matched.
const MOST_OF_A_FILE: usize = 2000;

/// The most rules with wildcards that are in force at one place.
const MOST_IN_FORCE: usize = 4000;

/// How many rules with wildcards the crate may match for us. They become
/// one automaton for each file, which grows as names are matched; with few
/// of them it stays small and is the faster way, and an ordinary project
/// has no more. Those of a file have these many bytes.
const FEW: usize = 400;
const FEW_BYTES: usize = 8 << 10;

/// With the other files in force at a place, the most rules with
/// wildcards, and the most wildcards that cost much
/// ([`costly_wildcards`]), of all that the crate matches.
const FEW_IN_FORCE: usize = 1000;
const FEW_COSTLY: usize = 100;

/// The plain rules in a row that the crate looks up faster than they are
/// matched one by one with those beside them.
const WORTH_A_LOOK_UP: usize = 16;

const TOO_MANY_OF_A_FILE: &str =
    "has more than 2000 rules with wildcards, of which the first 2000 hold";
const TOO_MANY_IN_FORCE: &str = "has rules with wildcards after the 4000 that hold at one place";
const NOT_UNDERSTOOD: &str = "has a rule with wildcards that pathlamp cannot match";
const COSTLY_LINE: &str = "has a line that is too long or has too many braces";

/// What the files in force at a place have, for which there is a limit.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct InForce {
    /// Rules with wildcards.
    wildcards: usize,
    /// Wildcards that cost much, of the rules that the crate matches.
    costly: usize,
}

impl InForce {
    pub(crate) fn of<'a>(files: impl Iterator<Item = &'a FileRules>) -> InForce {
        files.fold(InForce::default(), |sum, file| InForce {
            wildcards: sum.wildcards + file.has.wildcards,
            costly: sum.costly + file.has.costly,
        })
    }
}

/// The rules of one ignore file.
pub(crate) struct FileRules {
    dir: PathBuf,
    /// The rules in the order of the file, a run after the other: the last
    /// run with a rule for a name has the last rule for it, which is the
    /// one that decides.
    runs: Vec<Run>,
    has: InForce,
}

enum Run {
    /// Plain rules, which the crate looks up, and few with wildcards.
    Crate(Gitignore),
    /// Rules with wildcards, when there are many, and the few plain ones
    /// between them.
    Wildcards(Wildcards),
}

impl FileRules {
    /// The rules in the `text` of the ignore file at `path`, for what is
    /// below `dir`, where others are `in_force`
    /// already; none when there are no rules. As `GitignoreBuilder::add`
    /// has it, a byte order mark at the start is none of them, a line that
    /// is no pattern is passed over, and so is one that is not UTF-8. A rule
    /// that would cost too much is passed over too, and the file is noted
    /// as left out in part.
    pub(crate) fn of(path: &Path, dir: &Path, text: &[u8], in_force: InForce) -> Option<FileRules> {
        FileRules::read(path, dir, text, in_force, Glob::regex)
    }

    /// [`FileRules::of`], with what gives the regular expressions of the
    /// patterns.
    fn read(
        path: &Path,
        dir: &Path,
        text: &[u8],
        in_force: InForce,
        regex: RegexOf,
    ) -> Option<FileRules> {
        let mut left_out = None;
        // Those that hold, and whether each has a wildcard.
        let mut lines: Vec<(String, bool)> = Vec::new();
        let (mut wildcards, mut bytes, mut costly) = (0, 0, 0);
        for (number, line) in text.split(|byte| *byte == b'\n').enumerate() {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let Ok(mut line) = str::from_utf8(line) else {
                continue;
            };
            if number == 0 {
                line = line.trim_start_matches('\u{feff}');
            }
            if line.starts_with('#') || line.trim_end().is_empty() {
                continue;
            }
            if costs_too_much(line) {
                left_out = Some(COSTLY_LINE);
                continue;
            }
            let has_wildcard = has_wildcard(line);
            if has_wildcard {
                if wildcards == MOST_OF_A_FILE {
                    left_out = Some(TOO_MANY_OF_A_FILE);
                    continue;
                }
                if in_force.wildcards + wildcards >= MOST_IN_FORCE {
                    left_out = Some(TOO_MANY_IN_FORCE);
                    continue;
                }
                wildcards += 1;
                bytes += line.len();
                costly += costly_wildcards(line);
            }
            lines.push((line.to_owned(), has_wildcard));
        }
        let few = wildcards <= FEW
            && bytes <= FEW_BYTES
            && in_force.costly + costly <= FEW_COSTLY
            && in_force.wildcards + wildcards <= FEW_IN_FORCE;
        let mut rules = FileRules {
            dir: dir.to_path_buf(),
            runs: Vec::new(),
            has: InForce {
                wildcards,
                costly: if few { costly } else { 0 },
            },
        };
        for run in lines.chunk_by(|(_, one), (_, other)| few || one == other) {
            let matched = !few && (run[0].1 || run.len() < WORTH_A_LOOK_UP);
            let lines = run.iter().map(|(line, _)| line.as_str());
            if (matched || !rules.add_looked_up(lines.clone())) && !rules.add_matched(lines, regex)
            {
                left_out = Some(NOT_UNDERSTOOD);
            }
        }
        if let Some(why) = left_out {
            leave_out(path, Refusal::InPart(why));
        }
        (!rules.runs.is_empty()).then_some(rules)
    }

    /// Adds the rules `lines` for the crate, and says whether it takes
    /// them: it has a limit, which so few do not come near.
    fn add_looked_up<'a>(&mut self, lines: impl Iterator<Item = &'a str>) -> bool {
        let mut builder = GitignoreBuilder::new(&self.dir);
        for line in lines {
            let _ = builder.add_line(None, line);
        }
        let Ok(rules) = builder.build() else {
            return false;
        };
        if !rules.is_empty() {
            self.runs.push(Run::Crate(rules));
        }
        true
    }

    /// Adds the rules `lines` to those that are matched one by one, and says
    /// whether all hold. One that is not understood, as another version of
    /// `globset` may write it another way, is for the crate, but not when
    /// it would cost much there, or when there are many.
    fn add_matched<'a>(&mut self, lines: impl Iterator<Item = &'a str>, regex: RegexOf) -> bool {
        let (mut all, mut for_the_crate) = (true, 0);
        for line in lines {
            if !matches!(self.runs.last(), Some(Run::Wildcards(_))) {
                self.runs.push(Run::Wildcards(Wildcards::default()));
            }
            if let Some(Run::Wildcards(rules)) = self.runs.last_mut()
                && rules.add_rule(line, regex)
            {
                continue;
            }
            for_the_crate += usize::from(has_wildcard(line));
            let is_cheap = costly_wildcards(line) == 0 && for_the_crate <= FEW;
            all &= is_cheap && self.add_looked_up([line].into_iter());
        }
        all
    }

    /// What the last rule for `path` says, if there is one.
    pub(crate) fn decide(&self, path: &Path, is_dir: bool) -> Option<Decision> {
        let mut name = None;
        self.runs.iter().rev().find_map(|run| match run {
            Run::Crate(rules) => match rules.matched(path, is_dir) {
                Match::None => None,
                Match::Ignore(_) => Some(Decision::LeaveOut),
                Match::Whitelist(_) => Some(Decision::Keep),
            },
            Run::Wildcards(rules) => {
                let name = name
                    .get_or_insert_with(|| Name::new(path.strip_prefix(&self.dir).unwrap_or(path)));
                rules.decide(name, is_dir)
            }
        })
    }
}

/// How many wildcards of the rule `line` have the automaton that the crate
/// makes keep more places than one for the rule: all after the first star,
/// as in `*a???` and `*a*b*`. The two stars of `**/` are one, unless the
/// first is escaped.
fn costly_wildcards(line: &str) -> usize {
    let mut rest = line.as_bytes().iter();
    let mut wildcards = 0;
    let mut has_star = false;
    while let Some(byte) = rest.next() {
        match byte {
            b'\\' => {
                rest.next();
            }
            b'*' => {
                if rest.as_slice().starts_with(b"*/") {
                    rest.next();
                }
                wildcards += usize::from(has_star);
                has_star = true;
            }
            b'?' | b'[' | b'{' => wildcards += usize::from(has_star),
            _ => {}
        }
    }
    wildcards
}

/// Whether the rule `line` has a wildcard that is not escaped.
fn has_wildcard(line: &str) -> bool {
    unescaped(line).any(|byte| matches!(byte, b'*' | b'?' | b'[' | b'{'))
}

/// The bytes of `line` that no backslash is before.
fn unescaped(line: &str) -> impl Iterator<Item = u8> + '_ {
    let mut escaped = false;
    line.bytes().filter(move |byte| {
        let is_escaped = escaped;
        escaped = *byte == b'\\' && !is_escaped;
        !is_escaped
    })
}

/// The longest line that is a rule, in bytes.
const LONGEST_LINE: usize = 4096;

/// The most braces that the line of a rule opens.
const MOST_BRACES: usize = 32;

/// Whether the crate is not to be given `line`: it reads a pattern by a
/// function that calls itself at every brace, until the stack ends.
fn costs_too_much(line: &str) -> bool {
    line.len() > LONGEST_LINE || unescaped(line).filter(|byte| *byte == b'{').count() > MOST_BRACES
}

#[cfg(test)]
mod tests {
    use std::fs;

    use pathlamp_platform::regular::Refusal;

    use super::*;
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
        decides(line, "/r/a.md") == Some(Decision::LeaveOut)
    }

    fn rules(text: &str, wildcards: usize) -> Option<FileRules> {
        rules_beside(
            text,
            InForce {
                wildcards,
                costly: 0,
            },
        )
    }

    fn rules_beside(text: &str, in_force: InForce) -> Option<FileRules> {
        let dir = Path::new("/r");
        FileRules::of(&dir.join(".gitignore"), dir, text.as_bytes(), in_force)
    }

    /// What the ignore file `text` says about the file at `path`.
    fn decides(text: &str, path: &str) -> Option<Decision> {
        rules(text, 0)?.decide(Path::new(path), false)
    }

    #[test]
    fn a_wildcard_is_one_that_is_not_escaped() {
        for line in ["*", "a?", "[a", "{a", "\\\\*", "\\*?", "!*.rs"] {
            assert!(has_wildcard(line), "{line}");
        }
        for line in ["a", "", "a/", "\\*", "\\?\\[\\{", "a\\\\b", "]}"] {
            assert!(!has_wildcard(line), "{line}");
        }
    }

    /// The crate matches the rules of an ordinary file, any number of
    /// plain ones with them, and no others.
    #[test]
    fn the_crate_has_few_rules_with_wildcards_to_match() {
        let by_crate = |text: &str, in_force| {
            let runs = rules(text, in_force).unwrap().runs;
            !runs.iter().any(|run| matches!(run, Run::Wildcards(_)))
        };
        let short = |count: usize| "plain\n*a\n".repeat(count);
        assert!(by_crate(&short(400), 600));
        assert!(!by_crate(&short(400), 601));
        assert!(!by_crate(&short(401), 0));
        assert!(by_crate(&"plain\n".repeat(10_000), 4000));
        let long = format!("*{}*\n", "a".repeat(2046));
        assert!(by_crate(&long.repeat(4), 0));
        assert!(!by_crate(&long.repeat(5), 0));
        assert!(by_crate(&format!("*a{}\n", "?".repeat(100)), 0));
        assert!(!by_crate(&format!("*a{}\n", "?".repeat(101)), 0));
        assert!(by_crate(&format!("{}*\n", "?".repeat(101)), 0));
    }

    #[test]
    fn a_wildcard_after_the_first_star_is_costly() {
        for (line, costly) in [
            ("*.rs", 0),
            ("a?[bc]*", 0),
            ("**/a", 0),
            ("a/**/b", 0),
            ("*a\\*", 0),
            ("*a*", 1),
            ("**/a/*.tmp", 1),
            ("*.py[cod]", 1),
            ("*a?{b,[cd]}*", 4),
            ("*a***", 3),
        ] {
            assert_eq!(costly_wildcards(line), costly, "{line}");
        }
    }

    /// Only two stars with nothing before them but a slash are one: a star
    /// that is escaped is none, and the one after it is one.
    #[test]
    fn a_star_after_an_escaped_one_is_costly_before_a_slash_too() {
        for (line, costly) in [
            ("*a\\**/b", 1),
            ("\\**/*", 1),
            ("*\\**/", 1),
            ("**/\\**/a", 1),
            ("*a\\\\\\**/b", 1),
            ("*\\**/\\**/", 2),
        ] {
            assert_eq!(costly_wildcards(line), costly, "{line}");
        }
    }

    #[test]
    fn guard_an_escaped_star_is_no_first_star_and_an_escaped_backslash_escapes_nothing() {
        for (line, costly) in [
            ("\\**/a", 0),
            ("*a\\*/b", 0),
            ("*a\\\\**/b", 1),
            ("*a\\***/b", 1),
        ] {
            assert_eq!(costly_wildcards(line), costly, "{line}");
        }
    }

    /// Whatever file they are in: 100 wildcards that cost much, of all
    /// that the crate matches at a place.
    #[test]
    fn the_crate_has_few_costly_wildcards_of_all_files_in_force() {
        let beside = |text: &str, costly| {
            let in_force = InForce {
                wildcards: 100,
                costly,
            };
            let file = rules_beside(text, in_force).unwrap();
            let by_crate = !file.runs.iter().any(|run| matches!(run, Run::Wildcards(_)));
            (by_crate, InForce::of([&file, &file].into_iter()).costly)
        };
        assert_eq!(beside("*a*b*\n", 98), (true, 4));
        assert_eq!(beside("*a*b*\n", 99), (false, 0));
        assert_eq!(beside("*a\n", 100), (true, 0));
    }

    /// The rules with an `u` have a regular expression that is not known.
    /// The cheap one and the plain one hold in their places, and the costly
    /// one does not, which is said.
    #[test]
    fn a_rule_that_is_not_understood_is_for_the_crate_or_said_to_be_left_out() {
        fn regex(glob: &Glob) -> &str {
            match glob.glob().contains('u') {
                true => "(?-u)^\\w$",
                false => glob.regex(),
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let dir = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        let path = dir.join(".gitignore");
        let many = "*x*x*\n".repeat(60);
        let read = |rules: &str| {
            let mut untold = Untold::new();
            let text = format!("{many}{rules}{many}");
            let in_force = InForce::default();
            let file = FileRules::read(&path, &dir, text.as_bytes(), in_force, regex).unwrap();
            let told = untold.take().into_iter().find(|told| told.path == path);
            (file, told.map(|told| told.why))
        };
        let (file, told) = read("*b\n!*ub\nplainu\n*cub\n");
        assert_eq!(told, None);
        for (name, decision) in [
            ("ab", Some(Decision::LeaveOut)),
            ("aub", Some(Decision::Keep)),
            ("acub", Some(Decision::LeaveOut)),
            ("plainu", Some(Decision::LeaveOut)),
            ("xx", Some(Decision::LeaveOut)),
            ("w", None),
        ] {
            assert_eq!(file.decide(&dir.join(name), false), decision, "{name}");
        }
        let (file, told) = read("*b\n!*u*b\n");
        assert_eq!(told, Some(Refusal::InPart(NOT_UNDERSTOOD)));
        let decision = file.decide(&dir.join("aub"), false);
        assert_eq!(decision, Some(Decision::LeaveOut));
        let (_, told) = read(&"*u\n".repeat(FEW));
        assert_eq!(told, None);
        let (_, told) = read(&"*u\n".repeat(FEW + 1));
        assert_eq!(told, Some(Refusal::InPart(NOT_UNDERSTOOD)));
    }

    /// Of many rules, plain ones in a long row are looked up, and the last
    /// rule decides wherever it is.
    #[test]
    fn the_order_of_the_rules_is_kept_between_the_runs() {
        let many = "*x*\n".repeat(500);
        let row = |line: &str, count: usize| format!("{line}\n").repeat(count);
        let text = format!("{}{many}{}{many}", row("a", 16), row("!a", 15));
        let file = rules(&text, 0).unwrap();
        assert_eq!(file.runs.len(), 2);
        for (last, decision) in [
            (String::new(), Decision::Keep),
            (row("a", 1), Decision::LeaveOut),
            (row("a", 16), Decision::LeaveOut),
            (row("?", 1), Decision::LeaveOut),
        ] {
            assert_eq!(decides(&format!("{text}{last}"), "/r/a"), Some(decision));
        }
    }

    #[test]
    fn rules_with_wildcards_hold_up_to_4000_with_those_in_force_before() {
        let text = "*a*\nplain\n*b*\n";
        assert_eq!(rules(text, 3998).unwrap().has.wildcards, 2);
        assert_eq!(rules(text, 3999).unwrap().has.wildcards, 1);
        let last = rules(text, 4000).unwrap();
        assert_eq!(last.has.wildcards, 0);
        let plain = last.decide(Path::new("/r/plain"), false);
        assert_eq!(plain, Some(Decision::LeaveOut));
        assert!(rules("*a*\n", 4000).is_none());
    }

    #[test]
    fn a_file_whose_line_is_no_rule_for_its_cost_is_said_to_be_left_out_in_part() {
        let said = |text: &str| {
            let temp = tempfile::tempdir().unwrap();
            let dir = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
            let path = dir.join(".gitignore");
            let mut untold = Untold::new();
            FileRules::of(&path, &dir, text.as_bytes(), InForce::default());
            let told = untold.take();
            told.iter().any(|file| file.path == path)
        };
        let long = "a".repeat(LONGEST_LINE + 1);
        assert!(said(&long));
        assert!(said(&"{a,".repeat(MOST_BRACES + 1)));
        // No rules at any length, and one that is no pattern.
        for text in [format!("#{long}"), " ".repeat(5000), "{a\n".to_owned()] {
            assert!(!said(&text));
        }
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
