//! `user.open_with`: a file in the program that suits it. The program is
//! the `[open_with.<ext>]` rule for the file's extension (lower case,
//! without the dot; the rules of every configuration file are read by
//! `codeless-ext`, the later layer replacing), else the platform's
//! opener (`codeless_platform::spawn::opener`). The file is the
//! program's last argument, one argument as it is. A rule runs as a
//! user command's declaration does ([`run_rule`]), `async` unless it
//! says otherwise; the opener runs `async`, its input closed and its
//! output ignored.
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.open_with]` replaces it.

use std::collections::BTreeMap;
use std::fs::File;
use std::io;
use std::path::Path;

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_ext::open_with::parse;
use codeless_ext::{Declaration, Mode};
use codeless_platform::spawn::opener;
use schemars::JsonSchema;
use serde::Deserialize;

use super::fs::{fallback_root, resolve_path};
use super::open::Open;
use super::user::{declared_by, run_composed, run_rule};
use crate::config_files::ConfigLoad;
use crate::jobs::Handle;
use crate::watch::has_file;

const NAME: &str = "user.open_with";

/// The rules in effect, by extension.
#[derive(Default)]
pub(crate) struct OpenWith {
    rules: BTreeMap<String, Declaration>,
}

/// The slot for the platform's opener, read at each call: by default
/// `codeless_platform::spawn::opener()`. A test replaces it, so that no
/// test starts the real one.
pub struct Opener(Vec<String>);

impl Default for Opener {
    fn default() -> Self {
        Opener(opener())
    }
}

impl Opener {
    /// Makes `words` (a program and its fixed arguments) the opener.
    pub fn install(&mut self, words: Vec<String>) {
        self.0 = words;
    }

    /// Makes `open` the shell's open, which opens a file where the
    /// platform has no opener program (Windows).
    pub fn install_shell(
        &mut self,
        open: impl Fn(&Path) -> Result<(), String> + Send + Sync + 'static,
    ) {
        drop(open);
        self.0 = Vec::new();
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
             opener (`xdg-open`, `open`, `cmd /c start \"\"`), with the path \
             as the last argument. Runs `async` unless the rule says \
             otherwise. Returns a job handle; the job's result is `exit`, \
             `stdout`, `stderr` and `truncated`, and a nonzero exit is not \
             an error. Error 1001 `fs.not_found`, 1003 `fs.unreadable`; \
             without a path 1001 `doc.no_current` or 1003 `doc.not_a_file`; \
             1004 `user.program_missing` for a program that is not there.",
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
            let mut argv = registry
                .state::<Opener>()
                .map_or_else(opener, |slot| slot.0.clone());
            argv.push(path);
            run_composed(registry, argv, Mode::Async, None, NAME)
        }
    }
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
        let resolved = if resolved.is_absolute() || typed == "-" {
            resolved
        } else {
            fallback_root().join(resolved)
        };
        return Ok(resolved.to_string_lossy().into_owned());
    }
    let document = super::doc::current(open)?;
    if !has_file(&document.path, document.kind) {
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
    File::open(path).map(drop).map_err(|e| unreadable(path, &e))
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
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::{Value, json};

    use super::*;
    use crate::Session;

    /// A fixture file in a private directory, removed on drop.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            static NEXT: AtomicU32 = AtomicU32::new(0);
            let dir = std::env::temp_dir().join(format!(
                "codeless-shell-open-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(name), "text\n").unwrap();
            Scratch(dir.join(name))
        }

        fn file(&self) -> String {
            self.0.display().to_string()
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            if let Some(dir) = self.0.parent() {
                let _ = std::fs::remove_dir_all(dir);
            }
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
        assert_eq!(*seen.lock().unwrap(), [scratch.0.clone()]);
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
}
