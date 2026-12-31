//! `user.open_with`: a file in the program that suits it. The program is
//! the `[open_with.<ext>]` rule for the file's extension (lower case,
//! without the dot; the rules of every configuration file are read by
//! `pathlamp-ext`, the later layer replacing), else the platform's
//! opener (`pathlamp_platform::spawn::opener`). The file is the
//! program's last argument, one argument as it is. A rule runs as a
//! user command's declaration does ([`run_rule`]), `async` unless it
//! says otherwise; the opener runs `async`, its input closed. The output
//! of the opener, and of an `async` rule that does nothing with it, goes
//! nowhere: the program may be the application itself, which is to live on
//! when pathlamp has ended.
//!
//! On Windows the opener is no program but the shell's `open`
//! (`pathlamp_platform::spawn::shell_open`), so that no path reaches
//! `cmd.exe`. It is called on the job's worker, and the job's result is
//! made from what it returns, shaped as a program's: `exit` 0 when the
//! shell opened the file, else 1 with the reason in `stderr`.
//! Windows' `open` runs a file whose type is a program or a script, and
//! for some other types contacts a server or mounts a disk image, so a
//! file of such a type (`pathlamp_platform::spawn::runs_as_program`)
//! with no rule for its extension is refused before anything starts:
//! 1003 `open_with.executable` (P85). Both the path as given and the
//! path it leads to are judged ([`judge`]); the shell gets the path as
//! given, and a rule is chosen by it. A program beside the file is not
//! run in its place: `shell_open` gives Windows a path that it does not
//! complete (`pathlamp_platform::spawn::shell_path`).
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.open_with]` replaces it.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_ext::open_with::{is_extension, parse};
use pathlamp_ext::{Declaration, Mode};
use pathlamp_platform::os::{Os, current_os};
use pathlamp_platform::spawn::{Captured, Finished, opener, runs_as_program, shell_open};
use pathlamp_platform::{paths, regular};
use schemars::JsonSchema;
use serde::Deserialize;

use super::fs::{fallback_root, resolve_path};
use super::open::Open;
use super::user::{declared_by, run_composed, run_rule};
use super::user_output;
use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs};
use crate::stream::STDIN;

const NAME: &str = "user.open_with";

/// The rules in effect, by extension.
#[derive(Default)]
pub(crate) struct OpenWith {
    rules: BTreeMap<String, Declaration>,
}

/// The slot for the platform's opener, read at each call: by default
/// `pathlamp_platform::spawn::opener()`, or where the platform has no
/// opener program (Windows), `pathlamp_platform::spawn::shell_open`;
/// and on Windows its check of a file that opening would run as a
/// program, `pathlamp_platform::spawn::runs_as_program`. A test replaces
/// them, so that no test starts the real opener, and a test on any
/// platform can decide as Windows does.
pub struct Opener {
    way: Way,
    /// `None` where opening a file never runs it: everywhere but Windows.
    runs: Option<RunsAsProgram>,
}

/// How a file with no rule is opened.
#[derive(Clone)]
enum Way {
    /// By this program and its fixed arguments, the file added last.
    Program(Vec<String>),
    /// By the shell's open: the error is the reason it did not open it.
    Shell(ShellOpen),
}

type ShellOpen = Arc<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// The type (lower case, without the dot) of a file that opening would
/// run as a program, or `None`.
type RunsAsProgram = Arc<dyn Fn(&Path) -> Option<String> + Send + Sync>;

impl Default for Opener {
    fn default() -> Self {
        let words = opener();
        Opener {
            way: if words.is_empty() {
                Way::Shell(Arc::new(shell_open))
            } else {
                Way::Program(words)
            },
            runs: (current_os() == Os::Windows).then(|| Arc::new(runs_as_program) as RunsAsProgram),
        }
    }
}

impl Opener {
    /// Makes `words` (a program and its fixed arguments) the opener.
    pub fn install(&mut self, words: Vec<String>) {
        self.way = Way::Program(words);
    }

    /// Makes `runs` the check of a file that opening would run as a
    /// program: the type it returns is refused unless a rule names it.
    pub fn install_runs_as_program(
        &mut self,
        runs: impl Fn(&Path) -> Option<String> + Send + Sync + 'static,
    ) {
        self.runs = Some(Arc::new(runs));
    }

    /// Makes `open` the shell's open, which opens a file where the
    /// platform has no opener program (Windows).
    pub fn install_shell(
        &mut self,
        open: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static,
    ) {
        self.way = Way::Shell(Arc::new(open));
    }
}

#[derive(Deserialize, JsonSchema)]
struct Params {
    /// The file; default the current document's file. Resolved as
    /// `nav.goto` resolves one.
    path: Option<String>,
}

/// Registers `user.open_with`, and the rules' slot the first time.
/// Called again when a declaration of the same name is removed.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    if registry.state::<OpenWith>().is_none() {
        registry.insert_state(OpenWith::default())?;
    }
    if registry.state::<Opener>().is_none() {
        registry.insert_state(Opener::default())?;
    }
    registry.register_with_context(
        CommandSpec::new(
            NAME,
            Layer::Session,
            Stability::Unstable,
            "Opens the file `path` (default the current document's file) in \
             the program that suits it: the `[open_with.<ext>]` rule for its \
             extension (lower case, without the dot), else the platform's \
             opener (`xdg-open`, `open`), with the path as the last argument; \
             on Windows the shell's `open` (`ShellExecuteW`), whose failure \
             is exit 1 with the reason in `stderr`. On Windows a file of a \
             type that it runs as a program (in `PATHEXT`, or a program, \
             script or shortcut type), that may contact a server or that \
             it mounts as a disk is not opened without a rule for its \
             extension; a link or a short name is judged also by the file \
             it leads to. Runs `async` unless the rule says otherwise. \
             Returns a job handle; the job's result is `exit`, `stdout`, `stderr` and `truncated`, and a nonzero exit is not \
             an error. The output of the opener, and of an `async` rule with \
             `stdout = \"ignore\"`, goes nowhere, so that the program can go on \
             when pathlamp has ended: `stdout` and `stderr` are empty. \
             Error 1001 `fs.not_found`, 1003 `fs.unreadable`; \
             without a path 1001 `doc.no_current` or 1003 `doc.not_a_file`; \
             1003 `open_with.executable` for a file of such a type with no \
             rule for its extension; 1004 `user.program_missing` for a program that \
             is not there.",
        ),
        |ctx: &mut Context<'_, OpenWith>, params: Params| open_with(ctx, params),
    )
}

/// Installs the rules the configuration declares, at start-up; their
/// problems join the configuration's issues.
pub(crate) fn apply(registry: &mut Registry) {
    let declared = declared(
        registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration"),
    );
    install(registry, declared);
}

/// `config.reload`: replaces the rules with those the files, read
/// again, declare.
pub(super) fn reload(ctx: &mut Context<'_, ConfigLoad>) {
    let declared = declared(ctx.state_mut());
    install(ctx.registry_mut(), declared);
}

/// The rules of every file `config` read, the later layer replacing by
/// extension; their problems are added to its issues.
fn declared(config: &mut ConfigLoad) -> Vec<Declaration> {
    declared_by(config, parse, |ext| format!("open_with.{ext}"))
}

fn install(registry: &mut Registry, declarations: Vec<Declaration>) {
    let rules = registry
        .state_mut::<OpenWith>()
        .expect("the open-with slot is inserted at registration");
    rules.rules = declarations
        .into_iter()
        .map(|rule| (rule.name.clone(), rule))
        .collect();
}

fn open_with(ctx: &mut Context<'_, OpenWith>, params: Params) -> Result<Handle, Error> {
    let path = target(ctx.registry_mut(), params.path.as_deref())?;
    readable(&path)?;
    let rule = Path::new(&path)
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .and_then(|ext| ctx.state_mut().rules.get(&ext).cloned());
    let registry = ctx.registry_mut();
    match rule {
        Some(rule) => {
            let mut argv = rule.argv();
            argv.push(path);
            run_rule(registry, argv, &rule, NAME)
        }
        None => {
            let (way, runs) = registry.state::<Opener>().map_or_else(
                || {
                    let slot = Opener::default();
                    (slot.way, slot.runs)
                },
                |slot| (slot.way.clone(), slot.runs.clone()),
            );
            if let Some(runs) = runs {
                judge(&path, &*runs, paths::canonicalize(&path))?;
            }
            match way {
                Way::Program(mut argv) => {
                    argv.push(path);
                    run_composed(registry, argv, Mode::Async, None, NAME)
                }
                Way::Shell(open) => shell(registry, open, path),
            }
        }
    }
}

/// Refuses the file `path` when `runs` says that opening it would run a
/// program, by the name given or by `canonical`, the path it leads to:
/// a link or a short name (Windows' `EVIL~1.THE` for `evil.theme`) hides
/// the file's type. A file whose own path cannot be found is refused
/// too.
fn judge(
    path: &str,
    runs: &dyn Fn(&Path) -> Option<String>,
    canonical: io::Result<PathBuf>,
) -> Result<(), Error> {
    if let Some(ext) = runs(Path::new(path)) {
        return Err(runs_as_program_error(path, &ext));
    }
    let file = canonical.map_err(|e| unjudged_error(path, &e))?;
    match runs(&file) {
        Some(ext) => Err(leads_to_program_error(path, &ext)),
        None => Ok(()),
    }
}

/// 1003 `open_with.executable`: the file `path` is of the type `ext`,
/// which opening would run as a program, and no rule names the type.
fn runs_as_program_error(path: &str, ext: &str) -> Error {
    executable_error(
        path,
        ext,
        &format!("`.{ext}` files run as programs on Windows"),
        &format!("add an `[open_with.{ext}]` rule to open them in a program of your choice"),
    )
}

/// 1003 `fs.unreadable`: the path that `path` leads to is not known, so
/// neither is whether opening it would run a program.
fn unjudged_error(path: &str, e: &io::Error) -> Error {
    Error::not_permitted(
        "fs.unreadable",
        format!(
            "cannot tell which file `{path}` leads to, and so whether it would run as a \
             program: {e}"
        ),
    )
    .with_data("path", path.into())
}

/// 1003 `open_with.executable`: the file `path` leads to one of the type
/// `ext`, which opening would run as a program. A rule is chosen by the
/// typed name, so one for `ext` opens the file by its own path only.
fn leads_to_program_error(path: &str, ext: &str) -> Error {
    executable_error(
        path,
        ext,
        &format!("the file leads to a `.{ext}` file, which runs as a program on Windows"),
        &format!(
            "open that file by its own path, with an `[open_with.{ext}]` rule for a \
             program of your choice"
        ),
    )
}

/// 1003 `open_with.executable` with the `reason` and, where the
/// configuration takes a rule for `ext`, the `advice` to use one.
fn executable_error(path: &str, ext: &str, reason: &str, advice: &str) -> Error {
    let advice = if is_extension(ext) {
        advice
    } else {
        "no rule can name the type"
    };
    Error::not_permitted("open_with.executable", format!("{reason}; {advice}"))
        .with_data("path", path.into())
}

/// Opens `path` with the shell's `open` on a job's worker; the job's
/// result is [`shell_result`]'s.
fn shell(registry: &mut Registry, open: ShellOpen, path: String) -> Result<Handle, Error> {
    let jobs = registry
        .state_mut::<Jobs>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the jobs slot is missing"))?;
    Ok(jobs.spawn(
        NAME,
        Box::new(move |_| Ok(shell_result(open(Path::new(&path))))),
    ))
}

/// The result of the shell's `open`, shaped as an `async` program's
/// whose output is ignored: `exit` 0, or 1 with the reason in `stderr`.
fn shell_result(opened: Result<(), String>) -> serde_json::Value {
    let (code, stderr) = match opened {
        Ok(()) => (0, Vec::new()),
        Err(reason) => (1, reason.into_bytes()),
    };
    let (output, _) = user_output::prepare(&Declaration {
        name: String::new(),
        run: String::new(),
        mode: Mode::Async,
        stdin: None,
        stdout: pathlamp_ext::Stdout::Ignore,
        timeout: None,
    });
    output.result(Finished {
        code: Some(code),
        signal: None,
        stdout: Captured::default(),
        stderr: Captured {
            bytes: stderr,
            truncated: false,
        },
    })
}

/// The file to open: `typed` resolved as `nav.goto` resolves one, else
/// the current document's file.
fn target(registry: &Registry, typed: Option<&str>) -> Result<String, Error> {
    let open = registry
        .state::<Open>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the documents slot is missing"))?;
    if let Some(typed) = typed {
        // Absolute, so that no program takes a name such as `-x.pdf` for
        // an option; a path left as typed is taken in the root.
        let resolved = resolve_path(open, typed);
        let resolved = if resolved.is_absolute() || resolved == Path::new(STDIN) {
            resolved
        } else {
            paths::join(&fallback_root(), &resolved.to_string_lossy())
        };
        return Ok(resolved.to_string_lossy().into_owned());
    }
    let document = super::doc::current(open)?;
    if !open.has_file(document) {
        return Err(super::doc::not_a_file(&document.path));
    }
    Ok(document.path.clone())
}

/// Whether `path` can be opened for reading; nothing is started for a
/// file that cannot. A directory passes without being opened, and so
/// does nothing but a regular file: a pipe would block the open until a
/// writer came, and a device or socket is not a file to hand on.
fn readable(path: &str) -> Result<(), Error> {
    let kind = std::fs::metadata(path)
        .map_err(|e| unreadable(path, &e))?
        .file_type();
    if kind.is_dir() {
        return Ok(());
    }
    if !kind.is_file() {
        let other = io::Error::other("it is not a regular file or a directory");
        return Err(unreadable(path, &other));
    }
    regular::open(Path::new(path))
        .map(drop)
        .map_err(|e| unreadable(path, &e.into()))
}

fn unreadable(path: &str, e: &io::Error) -> Error {
    let message = format!("cannot open `{path}`: {e}");
    let error = if e.kind() == io::ErrorKind::NotFound {
        Error::not_found("fs.not_found", message)
    } else {
        Error::not_permitted("fs.unreadable", message)
    };
    error.with_data("path", path.into())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::*;
    use crate::Session;

    /// A fixture file in a private directory, removed on drop.
    struct Scratch {
        file: PathBuf,
        _temp: tempfile::TempDir,
    }

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let temp = tempfile::Builder::new()
                .prefix("pathlamp-shell-open-")
                .tempdir()
                .unwrap();
            std::fs::write(temp.path().join(name), "text\n").unwrap();
            Scratch {
                file: temp.path().join(name),
                _temp: temp,
            }
        }

        fn file(&self) -> String {
            self.file.display().to_string()
        }
    }

    /// A session whose opener is the shell's open `open`, and no program.
    fn session_opening_with(
        open: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static,
    ) -> Session {
        let mut session = Session::new();
        session
            .state_mut::<Opener>()
            .expect("the opener slot")
            .install_shell(open);
        session
    }

    /// `user.open_with path=<file>` and its job's outcome.
    fn opened(session: &mut Session, file: &str) -> Result<Value, Error> {
        let handle = session.dispatch(NAME, json!({ "path": file }))?;
        let job = handle["job"]
            .as_str()
            .unwrap_or_else(|| panic!("{handle}"))
            .to_owned();
        session.wait_job(&job, Some(Duration::from_secs(20)))
    }

    #[test]
    fn the_shell_s_open_that_succeeds_is_exit_0_and_gets_the_path_as_it_is() {
        let scratch = Scratch::new("a&calc.txt");
        let seen = Arc::new(Mutex::new(Vec::new()));
        let record = Arc::clone(&seen);
        let mut session = session_opening_with(move |path| {
            record.lock().unwrap().push(path.to_path_buf());
            Ok(())
        });
        let result = opened(&mut session, &scratch.file()).unwrap();
        assert_eq!(
            result,
            json!({"exit": 0, "stdout": "", "stderr": "", "truncated": false})
        );
        assert_eq!(*seen.lock().unwrap(), std::slice::from_ref(&scratch.file));
    }

    #[test]
    fn the_shell_s_open_that_fails_is_a_nonzero_exit_with_the_reason_in_stderr() {
        let scratch = Scratch::new("a.unknown");
        let reason = "no program is associated with this file (ShellExecuteW returned 31)";
        let mut session = session_opening_with(move |_| Err(reason.to_owned()));
        let result = opened(&mut session, &scratch.file()).unwrap();
        assert_eq!(
            result,
            json!({"exit": 1, "stdout": "", "stderr": reason, "truncated": false})
        );
    }

    /// [`judge`] of `path` with `js` and `search-ms` files the ones that
    /// run.
    fn judged(path: &str, canonical: io::Result<&str>) -> Result<(), Error> {
        let runs = |path: &Path| {
            let ext = path.extension()?.to_str()?;
            ["js", "search-ms"].contains(&ext).then(|| ext.to_owned())
        };
        judge(path, &runs, canonical.map(PathBuf::from))
    }

    #[test]
    fn a_link_to_a_type_that_runs_is_told_to_open_the_file_by_its_own_path() {
        // A rule is chosen by the typed name: `[open_with.js]` would not
        // open `note.txt`.
        let error = judged("/a/note.txt", Ok("/a/x.js")).unwrap_err();
        assert_eq!(error.kind(), "open_with.executable");
        assert_eq!(
            error.message(),
            "the file leads to a `.js` file, which runs as a program on Windows; \
             open that file by its own path, with an `[open_with.js]` rule for a \
             program of your choice"
        );
    }

    #[test]
    fn a_link_to_a_type_no_rule_can_name_is_not_told_to_add_one() {
        let error = judged("/a/note.txt", Ok("/a/x.search-ms")).unwrap_err();
        assert_eq!(
            error.message(),
            "the file leads to a `.search-ms` file, which runs as a program on Windows; \
             no rule can name the type"
        );
    }

    #[test]
    fn a_file_whose_own_path_is_not_known_is_refused() {
        let unknown = io::Error::other("incorrect function");
        let error = judged("/a/note.txt", Err(unknown)).unwrap_err();
        assert_eq!(error.code(), 1003);
        assert_eq!(error.kind(), "fs.unreadable");
        assert_eq!(
            error.message(),
            "cannot tell which file `/a/note.txt` leads to, and so whether it would run \
             as a program: incorrect function"
        );
    }
}
