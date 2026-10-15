//! Where `codeless` opens a file: the `+N` and `+/PATTERN` arguments and
//! the `FILE:LINE[:COL]` form.

use std::path::Path;

use codeless_core::Session;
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
}

/// The positional arguments, told apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The file as written, maybe with a `:LINE[:COL]` suffix.
    pub file: String,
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
/// terminal (`stdin_is_terminal` false) the FILE is `-`, standard input.
///
/// # Errors
///
/// The usage error, as a message.
pub fn parse(args: &[String], stdin_is_terminal: bool) -> Result<Request, String> {
    let mut file = None;
    let mut plus = None;
    for arg in args {
        match arg.strip_prefix('+') {
            Some(spec) => {
                if plus.replace(plus_target(arg, spec)?).is_some() {
                    return Err("only one +N or +/PATTERN is allowed".to_owned());
                }
            }
            None => {
                if file.replace(arg.clone()).is_some() {
                    return Err("only one FILE is allowed".to_owned());
                }
            }
        }
    }
    let file = match file {
        Some(file) => file,
        None if stdin_is_terminal => return Err("a FILE is required".to_owned()),
        None => STDIN.to_owned(),
    };
    Ok(Request { file, plus })
}

/// The target `spec`, what follows the `+` of `arg`, stands for.
fn plus_target(arg: &str, spec: &str) -> Result<Target, String> {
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
    /// The file and the place to open it at. A file that exists under the
    /// name as written is that file; otherwise `fs.resolve` splits a
    /// `:LINE[:COL]` suffix off. The `+` argument wins over a suffix.
    pub fn locate(self, session: &mut Session) -> Opening {
        let Request { file, plus } = self;
        let split = if file == STDIN || Path::new(&file).exists() {
            None
        } else {
            suffix(session, &file)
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
        assert_eq!(parse(&args(&[]), false).unwrap().file, "-");
        let with_plus = parse(&args(&["+3"]), false).unwrap();
        assert_eq!(with_plus.file, "-");
        assert_eq!(with_plus.plus, Some(Target::Line { line: 3, col: 1 }));
        assert_eq!(
            parse(&args(&[]), true),
            Err("a FILE is required".to_owned())
        );
        assert_eq!(parse(&args(&["a.rs"]), false).unwrap().file, "a.rs");
    }

    #[test]
    fn an_existing_name_with_a_colon_is_the_file_not_a_place() {
        let dir = std::env::temp_dir().join(format!("codeless-colon-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("notes.md"), "# Notes\n").unwrap();
        let name = dir.join("notes.md:2");
        std::fs::write(&name, "# Colon\n").unwrap();
        let name = name.to_string_lossy().into_owned();
        let opening = request(&[&name]).locate(&mut Session::new());
        assert_eq!(opening.path, name);
        assert_eq!(opening.target, None);
    }

    #[test]
    fn dash_is_not_split_at_a_line_suffix() {
        let mut session = Session::new();
        let opening = request(&["-"]).locate(&mut session);
        assert_eq!(opening.path, "-");
        assert_eq!(opening.target, None);
    }

    #[test]
    fn plus_n_is_the_line_n_from_column_1() {
        let parsed = request(&["+120", "src/main.rs"]);
        assert_eq!(parsed.file, "src/main.rs");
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
    fn a_file_alone_has_no_plus_argument() {
        let parsed = request(&["src/main.rs:120:5"]);
        assert_eq!(parsed.file, "src/main.rs:120:5");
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
            &["a.rs", "b.rs"],
        ] {
            let error = parse(&args(bad), true).unwrap_err();
            assert!(!error.is_empty(), "{bad:?}");
        }
    }

    /// A directory of its own, removed on drop.
    struct Scratch(std::path::PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir =
                std::env::temp_dir().join(format!("cl-opening-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Scratch(dir)
        }

        fn file(&self, name: &str) -> String {
            let path = self.0.join(name);
            std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
            path.to_string_lossy().into_owned()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn located(file: &str, plus: Option<Target>) -> Opening {
        Request {
            file: file.to_owned(),
            plus,
        }
        .locate(&mut Session::new())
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
        let name = format!("{}/absent.rs:12", scratch.0.display());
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
    fn the_plus_argument_wins_over_a_suffix() {
        let scratch = Scratch::new("wins");
        let file = scratch.file("main.rs");
        let plus = Some(Target::Pattern("two".to_owned()));
        let opening = located(&format!("{file}:3:2"), plus.clone());
        assert_eq!(opening.path, file);
        assert_eq!(opening.target, plus);
    }
}
