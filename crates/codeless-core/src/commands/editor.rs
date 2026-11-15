//! `user.open_editor`: the current document in the reader's editor, at
//! the current line and column. The editor is `$VISUAL`, else
//! `$EDITOR`, else the option `editor.command`, else the platform's
//! default found on `PATH` (P84); the arguments that
//! position it come from the editor table (`codeless_ext::editors`,
//! the user's `editors.toml` over the shipped one); and it runs as a
//! `foreground` user command does, through [`run_composed`].
//!
//! Shipped in the `user` namespace (`user::SHIPPED`): a declaration
//! `[commands.open_editor]` replaces it.

use std::ffi::{OsStr, OsString};
use std::time::SystemTime;

use codeless_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use codeless_ext::{Mode, choose};
use codeless_platform::clipboard::find_on_path;
use codeless_platform::editor::default_editors;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use super::open::Open;
use super::user::run_composed;
use crate::config_files::ConfigLoad;
use crate::jobs::Handle;
use crate::watch::has_file;

const NAME: &str = "user.open_editor";

/// Looks up an environment variable.
pub type Lookup = Box<dyn Fn(&str) -> Option<OsString> + Send>;

/// The slot for the lookup of `VISUAL` and `EDITOR`, by default the
/// process's environment. A test replaces it, so that it neither sets
/// its own environment nor depends on the one it was started in.
pub struct EditorEnv(Lookup);

impl Default for EditorEnv {
    fn default() -> Self {
        EditorEnv(Box::new(|name| std::env::var_os(name)))
    }
}

impl EditorEnv {
    /// Makes `lookup` the one the command reads the variables through.
    pub fn install(&mut self, lookup: Lookup) {
        self.0 = lookup;
    }

    /// The variable `name`, when it is set and UTF-8.
    fn get(&self, name: &str) -> Option<String> {
        (self.0)(name).and_then(|value| value.into_string().ok())
    }
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

/// Registers `user.open_editor`, and the lookup's slot the first time.
/// Called again when a declaration of the same name is removed.
pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    if registry.state::<EditorEnv>().is_none() {
        registry.insert_state(EditorEnv::default())?;
    }
    registry.register_with_context(
        CommandSpec::new(
            NAME,
            Layer::Session,
            Stability::Unstable,
            "Opens the current document in the reader's editor at the current \
             line and column, and gives it the terminal until it exits. The \
             editor is `$VISUAL`, else `$EDITOR`, else the option \
             `editor.command`, else the platform's default found on `PATH`: \
             `editor`, else `vi` (`notepad` on Windows); the position is added \
             in that editor's form (`<config>/editors.toml` over the shipped \
             table). The editor has exited when the command answers: the \
             handle says `running`, as every handle does, but the job's \
             result is settled (`exit`, empty `stdout` and `stderr`, \
             `truncated`), `job.wait` returns it at once and `job.status` \
             says `done` as soon as the job has been collected. Error 1004 \
             `editor.none` when none of these is found; 1001 `doc.no_current`; 1003 `doc.not_a_file`; 1004 \
             `user.program_missing` for an editor that is not there.",
        ),
        |ctx: &mut Context<'_, EditorEnv>, _: NoParams| open_editor(ctx),
    )
}

fn open_editor(ctx: &mut Context<'_, EditorEnv>) -> Result<Handle, Error> {
    let (visual, editor, path) = {
        let env = ctx.state_mut();
        (env.get("VISUAL"), env.get("EDITOR"), env.get("PATH"))
    };
    let registry = ctx.registry_mut();
    let (file, line, col) = position(registry)?;
    let config = registry
        .state::<ConfigLoad>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the configuration slot is missing"))?;
    let configured = config
        .options
        .get("editor.command")
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    let words = match choose(visual.as_deref(), editor.as_deref(), &configured) {
        Some(words) => words,
        None => default_editor(path.as_deref())?,
    };
    let argv = config.editors.argv(&words, &file, line, col);
    let before = stamp(&file);
    let handle = run_composed(registry, argv, Mode::Foreground, None, NAME)?;
    // The editor has exited. A file that changed is shown again, at the
    // same place; one that is gone stays shown as it was.
    let after = stamp(&file);
    if after.is_some() && after != before {
        let _ = registry.dispatch("doc.reload", json!({"path": file}));
    }
    Ok(handle)
}

/// The platform's default editor found in `path`, as the absolute path
/// it was found at; error 1004 `editor.none` naming what was tried when
/// there is none.
fn default_editor(path: Option<&str>) -> Result<Vec<String>, Error> {
    let defaults = default_editors();
    let found = path.and_then(|path| {
        defaults.iter().find_map(|name| {
            find_on_path(name, OsStr::new(path)).map(|found| found.display().to_string())
        })
    });
    found.map(|program| vec![program]).ok_or_else(|| {
        let tried = defaults
            .iter()
            .map(|name| format!("`{name}`"))
            .collect::<Vec<_>>()
            .join(" or ");
        Error::unavailable(
            "editor.none",
            format!(
                "no editor: set `VISUAL` or `EDITOR`, or the option \
                 `editor.command`; there is no {tried} on `PATH` either"
            ),
        )
    })
}

/// What the file looks like to `stat`: its length and modification
/// time, or `None` when it cannot be read.
fn stamp(file: &str) -> Option<(u64, Option<SystemTime>)> {
    let metadata = std::fs::metadata(file).ok()?;
    Some((metadata.len(), metadata.modified().ok()))
}

/// The current document's path, line and column (1-based), when it is
/// a file on disk.
fn position(registry: &Registry) -> Result<(String, usize, usize), Error> {
    let open = registry
        .state::<Open>()
        .ok_or_else(|| Error::internal("rpc.missing_state", "the documents slot is missing"))?;
    let document = super::doc::current(open)?;
    if !has_file(&document.path, document.kind) {
        return Err(super::doc::not_a_file(&document.path));
    }
    let (line, col) = open
        .location()
        .map_or((1, 1), |location| (location.pos.line, location.pos.col));
    Ok((document.path.clone(), line, col))
}
