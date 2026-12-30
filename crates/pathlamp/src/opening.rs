//! Where `pathlamp` opens a file: the `+N` and `+/PATTERN` arguments and
//! the `FILE:LINE[:COL]` form.

use pathlamp_core::Session;
use pathlamp_core::named_file;
use serde_json::json;

/// The path standing for standard input.
pub const STDIN: &str = "-";

/// A place to open at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A line and column, both from 1.
    Line { line: usize, col: usize },
    /// The first match of a regular expression.
    Pattern(String),
    /// The last line, as `G` reaches it.
    End,
}

/// The positional arguments, told apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The files as written, each maybe with a `:LINE[:COL]` suffix.
    pub files: Vec<String>,
    /// The `+N` or `+/PATTERN` argument.
    pub plus: Option<Target>,
}

/// What to open, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub path: String,
    pub target: Option<Target>,
}

/// Tells the positional arguments apart: at most one `+N` or `+/PATTERN`,
/// before or after the one FILE. With no FILE and standard input not a
/// terminal (`stdin_is_terminal` false) the FILE is `-`, standard input,
/// which the names the system has for it (`/dev/stdin`) are too.
///
/// # Errors
///
/// The usage error, as a message.
pub fn parse(args: &[String], stdin_is_terminal: bool) -> Result<Request, String> {
    let mut files = Vec::new();
    let mut plus = None;
    for arg in args {
        match arg.strip_prefix('+') {
            Some(spec) => {
                if plus.replace(plus_target(arg, spec)?).is_some() {
                    return Err("only one +N or +/PATTERN is allowed".to_owned());
                }
            }
            None => {
                files.push(match pathlamp_core::names_stdin(arg) {
                    true => STDIN.to_owned(),
                    false => arg.clone(),
                });
            }
        }
    }
    if files.len() > 1 && files.iter().any(|file| file == STDIN) {
        return Err("- (standard input) cannot be one of several FILEs".to_owned());
    }
    if files.is_empty() {
        if stdin_is_terminal {
            return Err("a FILE is required".to_owned());
        }
        files.push(STDIN.to_owned());
    }
    Ok(Request { files, plus })
}

/// The target `spec`, what follows the `+` of `arg`, stands for.
fn plus_target(arg: &str, spec: &str) -> Result<Target, String> {
    if spec == "G" {
        return Ok(Target::End);
    }
    if let Some(pattern) = spec.strip_prefix('/')
        && !pattern.is_empty()
    {
        return Ok(Target::Pattern(pattern.to_owned()));
    }
    if !spec.is_empty()
        && spec.bytes().all(|b| b.is_ascii_digit())
        && let Ok(line) = spec.parse()
    {
        return Ok(Target::Line { line, col: 1 });
    }
    Err(format!("{arg}: expected +LINE or +/PATTERN"))
}

/// The place that `position`, `:LINE` or `:LINE:COL`, names.
fn line_and_column(position: &str) -> Option<Target> {
    let mut numbers = position.split(':').skip(1).map(str::parse);
    let line = numbers.next()?.ok()?;
    let col = numbers.next().unwrap_or(Ok(1)).ok()?;
    Some(Target::Line { line, col })
}

/// The file and the position `fs.resolve` finds in `file`, when it
/// names a file that exists.
fn suffix(session: &mut Session, file: &str) -> Option<(String, Option<Target>)> {
    let resolved = session
        .dispatch("fs.resolve", json!({ "target": file, "from": "" }))
        .ok()?;
    if resolved["exists"] != json!(true) {
        return None;
    }
    let line = usize::try_from(resolved["pos"]["line"].as_u64()?).ok()?;
    let col = usize::try_from(resolved["pos"]["col"].as_u64()?).ok()?;
    Some((
        resolved["path"].as_str()?.to_owned(),
        Some(Target::Line { line, col }),
    ))
}

impl Request {
    /// The files and the places to open them at, in the order given.
    /// A file that exists under the name as written, or without its
    /// `:LINE[:COL]` suffix, is that file; otherwise `fs.resolve` reads
    /// the name as a link target. The `+`
    /// argument applies to the first file only, and wins over its
    /// suffix.
    pub fn locate(self, session: &mut Session) -> Vec<Opening> {
        let Request { files, plus } = self;
        let mut plus = plus;
        files
            .into_iter()
            .map(|file| locate_one(session, file, plus.take()))
            .collect()
    }
}

/// `file` and the place to open it at.
fn locate_one(session: &mut Session, file: String, plus: Option<Target>) -> Opening {
    let split = match named_file(&file) {
        _ if file == STDIN => None,
        Some((_, "")) => None,
        Some((path, position)) if path != STDIN => {
            line_and_column(position).map(|target| (path.to_owned(), Some(target)))
        }
        _ => suffix(session, &file),
    };
    match split {
        Some((path, suffix)) => Opening {
            path,
            target: plus.or(suffix),
        },
        None => Opening {
            path: file,
            target: plus,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|a| (*a).to_owned()).collect()
    }

    fn request(list: &[&str]) -> Request {
        parse(&args(list), true).unwrap()
    }

    #[test]
    fn no_file_is_standard_input_unless_that_is_a_terminal() {
        assert_eq!(parse(&args(&[]), false).unwrap().files, ["-"]);
        let with_plus = parse(&args(&["+3"]), false).unwrap();
        assert_eq!(with_plus.files, ["-"]);
        assert_eq!(with_plus.plus, Some(Target::Line { line: 3, col: 1 }));
        assert_eq!(
            parse(&args(&[]), true),
            Err("a FILE is required".to_owned())
        );
        assert_eq!(parse(&args(&["a.rs"]), false).unwrap().files, ["a.rs"]);
    }

    #[test]
    fn an_existing_name_with_a_colon_is_the_file_not_a_place() {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-colon-")
            .tempdir()
            .unwrap();
        std::fs::write(dir.path().join("notes.md"), "# Notes\n").unwrap();
        let name = dir.path().join("notes.md:2");
        std::fs::write(&name, "# Colon\n").unwrap();
        let name = name.to_string_lossy().into_owned();
        let opening = request(&[&name]).locate(&mut Session::new()).remove(0);
        assert_eq!(opening.path, name);
        assert_eq!(opening.target, None);
    }

    #[test]
    fn an_existing_file_is_that_file_with_or_without_its_line_whatever_it_is_called() {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-hard-")
            .tempdir()
            .unwrap();
        // Beside them, what the names could be cut or decoded to.
        for decoy in ["c", "a b.txt", "a", "a#b", "app"] {
            std::fs::write(dir.path().join(decoy), "x\n").unwrap();
        }
        std::fs::create_dir(dir.path().join("c#")).unwrap();
        let mut session = Session::new();
        for name in ["c#/a.txt", "a%20b.txt", "a%23b", "app:8080", "#L3"] {
            let path = dir.path().join(name);
            std::fs::write(&path, "1\n2\n3\n").unwrap();
            let path = path.to_str().unwrap();
            for (suffix, target) in [
                ("", None),
                (":3", Some(Target::Line { line: 3, col: 1 })),
                (":3:2", Some(Target::Line { line: 3, col: 2 })),
            ] {
                let arg = format!("{path}{suffix}");

                let opening = request(&[&arg]).locate(&mut session).remove(0);

                assert_eq!((opening.path.as_str(), opening.target), (path, target));
            }
        }
    }

    #[test]
    fn a_file_that_is_not_there_is_not_cut_at_a_directory_with_a_hash_sign() {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-gone-")
            .tempdir()
            .unwrap();
        std::fs::write(dir.path().join("c"), "x\n").unwrap();
        for typed in ["c#/gone.txt", "c#/gone.txt:3"] {
            let arg = dir.path().join(typed).to_string_lossy().into_owned();

            let opening = request(&[&arg]).locate(&mut Session::new()).remove(0);

            assert_eq!((opening.path, opening.target), (arg, None));
        }
    }

    #[test]
    fn dash_is_not_split_at_a_line_suffix() {
        let mut session = Session::new();
        let opening = request(&["-"]).locate(&mut session).remove(0);
        assert_eq!(opening.path, "-");
        assert_eq!(opening.target, None);
    }

    #[test]
    fn plus_n_is_the_line_n_from_column_1() {
        let parsed = request(&["+120", "src/main.rs"]);
        assert_eq!(parsed.files, ["src/main.rs"]);
        assert_eq!(parsed.plus, Some(Target::Line { line: 120, col: 1 }));
    }

    #[test]
    fn plus_n_may_come_after_the_file() {
        assert_eq!(
            request(&["src/main.rs", "+120"]),
            request(&["+120", "src/main.rs"])
        );
    }

    #[test]
    fn plus_slash_is_a_pattern_taken_whole() {
        let parsed = request(&["+/TODO: \\d+/x", "a.rs"]);
        assert_eq!(
            parsed.plus,
            Some(Target::Pattern("TODO: \\d+/x".to_owned()))
        );
    }

    #[test]
    fn plus_g_is_the_end_of_the_file() {
        assert_eq!(request(&["+G", "a.rs"]).plus, Some(Target::End));
        assert_eq!(request(&["a.rs", "+G"]).plus, Some(Target::End));
    }

    #[test]
    fn only_a_capital_g_alone_is_plus_g() {
        for bad in ["+g", "+GG", "+G1", "+1G", "+ G"] {
            let error = parse(&args(&[bad, "a.rs"]), true).unwrap_err();
            assert!(
                error.contains("expected +LINE or +/PATTERN"),
                "{bad}: {error}"
            );
        }
    }

    #[test]
    fn several_files_are_kept_in_the_order_given() {
        let parsed = request(&["a.md", "b.md:5", "c.md"]);
        assert_eq!(parsed.files, ["a.md", "b.md:5", "c.md"]);
        assert_eq!(parsed.plus, None);
        let mixed = request(&["a.md", "+G", "b.md"]);
        assert_eq!(mixed.files, ["a.md", "b.md"]);
        assert_eq!(mixed.plus, Some(Target::End));
    }

    #[test]
    fn dash_among_several_files_is_a_usage_error() {
        for bad in [&["a.md", "-"][..], &["-", "b.md"], &["a.md", "-", "b.md"]] {
            let error = parse(&args(bad), true).unwrap_err();
            assert!(error.contains('-'), "{bad:?}: {error}");
            assert_ne!(error, "a FILE is required");
        }
        assert_eq!(request(&["-"]).files, ["-"]);
    }

    #[test]
    fn a_file_alone_has_no_plus_argument() {
        let parsed = request(&["src/main.rs:120:5"]);
        assert_eq!(parsed.files, ["src/main.rs:120:5"]);
        assert_eq!(parsed.plus, None);
    }

    #[test]
    fn a_line_past_any_file_is_still_a_line() {
        assert_eq!(
            request(&["+9999", "a.rs"]).plus,
            Some(Target::Line { line: 9999, col: 1 })
        );
    }

    #[test]
    fn malformed_arguments_are_usage_errors() {
        for bad in [
            &["+abc", "a.rs"][..],
            &["+", "a.rs"],
            &["+/", "a.rs"],
            &["+-5", "a.rs"],
            &["+12x", "a.rs"],
            &["+99999999999999999999999", "a.rs"],
            &["+1", "+2", "a.rs"],
            &["+1"],
        ] {
            let error = parse(&args(bad), true).unwrap_err();
            assert!(!error.is_empty(), "{bad:?}");
        }
    }

    /// A directory of its own, removed on drop.
    struct Scratch(tempfile::TempDir);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = tempfile::Builder::new()
                .prefix(&format!("pathlamp-opening-{name}-"))
                .tempdir()
                .unwrap();
            Scratch(dir)
        }

        fn file(&self, name: &str) -> String {
            let path = self.0.path().join(name);
            std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
            path.to_string_lossy().into_owned()
        }
    }

    fn located(file: &str, plus: Option<Target>) -> Opening {
        Request {
            files: vec![file.to_owned()],
            plus,
        }
        .locate(&mut Session::new())
        .remove(0)
    }

    #[test]
    fn file_line_col_is_the_file_at_that_line_and_column() {
        let scratch = Scratch::new("line-col");
        let file = scratch.file("main.rs");
        let opening = located(&format!("{file}:120:5"), None);
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, Some(Target::Line { line: 120, col: 5 }));
    }

    #[test]
    fn file_line_is_column_1() {
        let scratch = Scratch::new("line");
        let file = scratch.file("main.rs");
        let opening = located(&format!("{file}:7"), None);
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, Some(Target::Line { line: 7, col: 1 }));
    }

    #[test]
    fn a_file_that_exists_under_the_name_given_is_that_file() {
        let scratch = Scratch::new("literal");
        let file = scratch.file("notes:12");
        let opening = located(&file, None);
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, None);
    }

    #[test]
    fn a_suffix_on_a_file_that_does_not_exist_is_left_for_the_open_to_report() {
        let scratch = Scratch::new("missing");
        let name = format!("{}/absent.rs:12", scratch.0.path().display());
        let opening = located(&name, None);
        assert_eq!(opening.path, name);
        assert_eq!(opening.target, None);
    }

    #[test]
    fn a_plain_file_has_no_target() {
        let scratch = Scratch::new("plain");
        let file = scratch.file("main.rs");
        let opening = located(&file, None);
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, None);
    }

    #[test]
    fn several_files_are_located_each_with_its_own_suffix_and_the_plus_on_the_first() {
        let scratch = Scratch::new("several");
        let (a, b, c) = (
            scratch.file("a.rs"),
            scratch.file("b.rs"),
            scratch.file("c.rs"),
        );
        let request = Request {
            files: vec![format!("{a}:2"), format!("{b}:3:4"), c.clone()],
            plus: Some(Target::End),
        };
        let openings = request.locate(&mut Session::new());
        assert_eq!(
            openings,
            [
                Opening {
                    path: a,
                    target: Some(Target::End)
                },
                Opening {
                    path: b,
                    target: Some(Target::Line { line: 3, col: 4 })
                },
                Opening {
                    path: c,
                    target: None
                },
            ]
        );
    }

    #[test]
    fn the_plus_argument_wins_over_a_suffix() {
        let scratch = Scratch::new("wins");
        let file = scratch.file("main.rs");
        let plus = Some(Target::Pattern("two".to_owned()));
        let opening = located(&format!("{file}:3:2"), plus.clone());
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, plus);
    }
}
