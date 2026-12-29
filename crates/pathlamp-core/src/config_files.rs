//! Loading the configuration files: base, named profiles, user file. A
//! broken file never prevents startup or a reload: every problem becomes
//! a [`ConfigIssue`] that names the file and the line, and the options it
//! does not affect keep the next-lower layer's value.

use std::fs;
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_config::{FileLayer, Options, Source};
use pathlamp_ext::EditorTable;
use pathlamp_highlight::{RuleSet, resolve_language};
use pathlamp_index::READS_QUERIES;
pub use pathlamp_index::UserQuery;
use pathlamp_keymap::PROFILE_NAMES;
use pathlamp_platform::{paths, regular};
use serde_json::json;

/// One problem found while loading a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
    /// The file; for a problem in the environment or on the command
    /// line, the name of that origin instead: `PATHLAMP` or `--set`.
    pub file: PathBuf,
    /// The 1-based line, when the problem is on one (not when the file
    /// could not be read).
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for ConfigIssue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.file.display())?;
        if let Some(line) = self.line {
            write!(f, ":{line}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// Looks up the value of `PATHLAMP`. It is called again on every
/// reload, so the environment layer follows the caller's environment.
pub type Environment = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// What to load: the user file, whose directory holds `base.toml` and
/// `profiles/NAME.toml`, the profiles `--profile` asked for, the
/// environment and the `--set` assignments.
#[derive(Clone, Default)]
pub struct ConfigSpec {
    pub file: Option<PathBuf>,
    /// Replaces the `profile` option when not empty.
    pub profiles: Vec<String>,
    /// Where the value of `PATHLAMP` comes from, if anywhere.
    pub environment: Option<Environment>,
    /// `--set` assignments, `NAME=VALUE`, applied last of the startup
    /// layers.
    pub settings: Vec<String>,
}

/// The options after loading, what went wrong on the way, and what to
/// load again on [`reload`](ConfigLoad::reload).
pub struct ConfigLoad {
    pub options: Options,
    pub issues: Vec<ConfigIssue>,
    pub spec: ConfigSpec,
    /// The user file as read, for the `[keys.<context>]` tables the
    /// keymap takes from it once the commands are known.
    pub user_file: Option<UserFile>,
    /// Every configuration file applied, as read, lowest layer first:
    /// base, the profiles in order, the user file last. For the tables
    /// read from every layer (`[commands.<name>]`).
    pub files: Vec<UserFile>,
    /// The symbol rules in effect: the shipped files, and the user's
    /// `rules/<language>.toml` over them.
    pub rules: RuleSet,
    /// The user's tags queries (`queries/<language>/tags.scm`), read
    /// only by a build with the `tree-sitter` feature.
    pub queries: Vec<UserQuery>,
    /// The editor table `user.open_editor` positions the editor by:
    /// the shipped one, with the user's `editors.toml` over it.
    pub editors: EditorTable,
}

/// A configuration file and its text.
#[derive(Debug, Clone)]
pub struct UserFile {
    pub path: PathBuf,
    pub text: String,
}

impl Default for ConfigLoad {
    fn default() -> Self {
        load(ConfigSpec::default())
    }
}

impl ConfigLoad {
    /// The default of `source.long_line_threshold`, in bytes.
    pub(crate) const DEFAULT_LONG_LINE_THRESHOLD: usize =
        pathlamp_config::DEFAULT_LONG_LINE_THRESHOLD as usize;

    /// The value of `source.long_line_threshold`, in bytes.
    pub(crate) fn long_line_threshold(&self) -> usize {
        self.options
            .get("source.long_line_threshold")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .map_or(Self::DEFAULT_LONG_LINE_THRESHOLD, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            })
    }

    /// The value of `format.max_line`, in bytes.
    pub(crate) fn max_line(&self) -> usize {
        self.options
            .get("format.max_line")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .map_or(crate::format::DEFAULT_MAX_LINE, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            })
    }

    /// The value of `format.outline_depth`.
    pub(crate) fn outline_depth(&self) -> u8 {
        self.options
            .get("format.outline_depth")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .and_then(|value| u8::try_from(value).ok())
            .unwrap_or(crate::data_outline::DEFAULT_DEPTH)
    }

    /// The value of `search.history_size`.
    pub(crate) fn history_size(&self) -> usize {
        self.options
            .get("search.history_size")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .map_or(pathlamp_config::DEFAULT_HISTORY_SIZE as usize, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            })
    }

    /// The value of `search.result_cap`.
    pub(crate) fn result_cap(&self) -> usize {
        self.options
            .get("search.result_cap")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .map_or(pathlamp_config::DEFAULT_RESULT_CAP as usize, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            })
    }

    /// The value of `search.max_file_size`, in bytes; 0 for no limit.
    pub(crate) fn max_file_size(&self) -> u64 {
        self.options
            .get("search.max_file_size")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(pathlamp_config::DEFAULT_MAX_FILE_SIZE)
    }

    /// The value of `hooks.rate_limit`: runs of one hook a second.
    pub(crate) fn hook_rate_limit(&self) -> u64 {
        self.options
            .get("hooks.rate_limit")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(pathlamp_config::DEFAULT_HOOK_RATE_LIMIT)
    }

    /// The value of `dir.preview_delay`.
    pub(crate) fn preview_delay(&self) -> std::time::Duration {
        let millis = self
            .options
            .get("dir.preview_delay")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(pathlamp_config::DEFAULT_PREVIEW_DELAY);
        std::time::Duration::from_millis(millis)
    }

    /// The value of `dir.preview_blocks`.
    pub(crate) fn preview_blocks(&self) -> usize {
        self.options
            .get("dir.preview_blocks")
            .ok()
            .and_then(serde_json::Value::as_u64)
            .map_or(pathlamp_config::DEFAULT_PREVIEW_BLOCKS as usize, |value| {
                usize::try_from(value).unwrap_or(usize::MAX)
            })
    }

    /// The value of `git.marks`.
    pub(crate) fn git_marks(&self) -> bool {
        self.options
            .get("git.marks")
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(true)
    }

    /// The value of `nav.implicit_links`.
    pub(crate) fn implicit_links(&self) -> bool {
        self.options
            .get("nav.implicit_links")
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(true)
    }

    /// The value of `view.draw`.
    pub(crate) fn draws_diagrams(&self) -> bool {
        self.options
            .get("view.draw")
            .ok()
            .and_then(|value| value.as_bool())
            .unwrap_or(true)
    }

    /// Whether image files are shown: `view.images`, and `view.draw`, which
    /// turns off all that is drawn.
    pub(crate) fn shows_images(&self) -> bool {
        let shows = self.options.get("view.images").ok();
        self.draws_diagrams() && shows.and_then(|value| value.as_bool()).unwrap_or(true)
    }

    /// Reads every file again. What `config.set` changed is kept; a file
    /// that is broken now contributes only what is valid in it.
    pub fn reload(&mut self) {
        let mut fresh = load(self.spec.clone());
        fresh.options.keep_runtime_of(&self.options);
        *self = fresh;
    }
}

/// The text of the reader's configuration file at `path`, a link
/// followed. What is no regular file is an error and is not opened, so
/// that nothing waits or reads for ever; the null device is an empty
/// file, as people name it for no configuration.
fn read_text(path: &Path) -> io::Result<String> {
    let mut text = String::new();
    if !regular::is_null_device(path) {
        regular::open(path)?.read_to_string(&mut text)?;
    }
    Ok(text)
}

/// Applies the file at `path` as `layer` and returns its text. No file
/// there is no configuration and no issue.
fn apply_file(
    options: &mut Options,
    path: &Path,
    layer: FileLayer,
    issues: &mut Vec<ConfigIssue>,
) -> Option<String> {
    match read_text(path) {
        Ok(text) => {
            issues.extend(
                options
                    .apply_toml(&text, layer, path)
                    .into_iter()
                    .map(|issue| ConfigIssue {
                        file: path.to_path_buf(),
                        line: Some(issue.line),
                        message: issue.message,
                    }),
            );
            Some(text)
        }
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            issues.push(ConfigIssue {
                file: path.to_path_buf(),
                line: None,
                message: error.to_string(),
            });
            None
        }
    }
}

fn origin_issue(origin: &str, message: String) -> ConfigIssue {
    ConfigIssue {
        file: PathBuf::from(origin),
        line: None,
        message,
    }
}

/// The shipped rule files with the user's over them: the files
/// `rules/<language>.toml` of the directory `dir`, which each replace
/// the file of their language or add one. A file that cannot be read,
/// names no language or does not parse is an issue and is left out, so
/// the shipped file stays in effect.
fn load_rules(dir: Option<&Path>, issues: &mut Vec<ConfigIssue>) -> RuleSet {
    let mut rules = RuleSet::shipped();
    let Some(dir) = dir.map(|d| d.join("rules")) else {
        return rules;
    };
    let mut files: Vec<PathBuf> = match fs::read_dir(paths::literal(&dir)) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| paths::plain(entry.path()))
            .filter(|path| path.extension().is_some_and(|ext| ext == "toml"))
            .collect(),
        Err(error) if error.kind() == ErrorKind::NotFound => return rules,
        Err(error) => {
            issues.push(ConfigIssue {
                file: dir,
                line: None,
                message: error.to_string(),
            });
            return rules;
        }
    };
    files.sort();
    for path in files {
        let issue = |line, message: String| ConfigIssue {
            file: path.clone(),
            line,
            message,
        };
        let name = path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let Some(language) = resolve_language(name).filter(|id| id.as_str() == name) else {
            issues.push(issue(
                None,
                format!("unknown language `{name}`: the file is ignored"),
            ));
            continue;
        };
        match read_text(&path) {
            Ok(text) => {
                if let Err(error) = rules.replace(language, &path.to_string_lossy(), &text) {
                    issues.push(issue(Some(error.line), error.kind.to_string()));
                }
            }
            Err(error) => issues.push(issue(None, error.to_string())),
        }
    }
    rules
}

/// The shipped editor table with the user's `editors.toml`, in the
/// directory `dir`, over it. A file that cannot be read or has a
/// problem is an issue, and the shipped table stays in effect; no file
/// is no issue.
fn load_editors(dir: Option<&Path>, issues: &mut Vec<ConfigIssue>) -> EditorTable {
    let mut editors = EditorTable::shipped();
    let Some(path) = dir.map(|d| d.join("editors.toml")) else {
        return editors;
    };
    match read_text(&path) {
        Ok(text) => {
            if let Err(issue) = editors.replace(&text) {
                issues.push(ConfigIssue {
                    file: path,
                    line: Some(issue.line),
                    message: issue.message,
                });
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => issues.push(ConfigIssue {
            file: path,
            line: None,
            message: error.to_string(),
        }),
    }
    editors
}

/// The user's tags queries: the files `queries/<language>/tags.scm` of
/// the directory `dir`, for a build that reads them (the `tree-sitter`
/// feature); otherwise the directory is not looked at. A file that
/// cannot be read, or whose directory names no language, is an issue
/// and is left out. Whether the build has a grammar for the language,
/// and whether the query compiles, the index crate says.
fn load_queries(dir: Option<&Path>, issues: &mut Vec<ConfigIssue>) -> Vec<UserQuery> {
    let Some(dir) = dir.map(|d| d.join("queries")).filter(|_| READS_QUERIES) else {
        return Vec::new();
    };
    let mut directories: Vec<PathBuf> = match fs::read_dir(paths::literal(&dir)) {
        Ok(entries) => entries
            .filter_map(Result::ok)
            .map(|entry| paths::plain(entry.path()))
            .filter(|path| path.is_dir())
            .collect(),
        Err(error) if error.kind() == ErrorKind::NotFound => return Vec::new(),
        Err(error) => {
            issues.push(ConfigIssue {
                file: dir,
                line: None,
                message: error.to_string(),
            });
            return Vec::new();
        }
    };
    directories.sort();
    let mut queries = Vec::new();
    for directory in directories {
        let path = paths::join(&directory, "tags.scm");
        if !path.is_file() {
            continue;
        }
        let issue = |message: String| ConfigIssue {
            file: path.clone(),
            line: None,
            message,
        };
        let name = directory
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let Some(language) = resolve_language(name).filter(|id| id.as_str() == name) else {
            issues.push(issue(format!(
                "unknown language `{name}`: the file is ignored"
            )));
            continue;
        };
        match read_text(&path) {
            Ok(text) => queries.push(UserQuery {
                language: language.as_str().to_owned(),
                path: path.to_string_lossy().into_owned(),
                text,
            }),
            Err(error) => issues.push(issue(error.to_string())),
        }
    }
    queries
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\'])
}

/// The options with the layers applied: built-in defaults, base, named
/// profiles, user file, environment, command line. No file anywhere is no
/// configuration and no issue.
pub fn load(spec: ConfigSpec) -> ConfigLoad {
    let mut issues = Vec::new();
    let dir = spec.file.as_deref().and_then(Path::parent);
    let base = dir.map(|d| d.join("base.toml"));
    let mut selection = Options::builtin();
    for (path, layer) in [(&base, FileLayer::Base), (&spec.file, FileLayer::User)] {
        if let Some(path) = path {
            apply_file(&mut selection, path, layer, &mut Vec::new());
        }
    }
    let profiles = if spec.profiles.is_empty() {
        selection.profiles()
    } else {
        spec.profiles.clone()
    };

    let mut options = Options::builtin();
    let mut files = Vec::new();
    let mut read = |path: &Path, text: Option<String>| {
        if let Some(text) = &text {
            files.push(UserFile {
                path: path.to_path_buf(),
                text: text.clone(),
            });
        }
        text
    };
    if let Some(base) = &base {
        read(
            base,
            apply_file(&mut options, base, FileLayer::Base, &mut issues),
        );
    }
    for name in &profiles {
        let problem = |message: String| ConfigIssue {
            file: dir.map(|d| d.join("profiles")).unwrap_or_default(),
            line: None,
            message,
        };
        match dir {
            _ if !is_plain_name(name) => {
                issues.push(problem(format!("`{name}` is not a profile name")))
            }
            None => issues.push(problem(format!(
                "no configuration directory for profile `{name}`"
            ))),
            Some(dir) => {
                let path = paths::join(&dir.join("profiles"), &format!("{name}.toml"));
                if path.is_file() {
                    read(
                        &path,
                        apply_file(&mut options, &path, FileLayer::Profile, &mut issues),
                    );
                } else {
                    let hint = if PROFILE_NAMES.contains(&name.as_str()) {
                        format!(" (for the key profile use `--keys {name}`)")
                    } else {
                        String::new()
                    };
                    issues.push(ConfigIssue {
                        file: path,
                        line: None,
                        message: format!("profile `{name}` not found{hint}"),
                    });
                }
            }
        }
    }
    let user_file = spec.file.as_ref().and_then(|path| {
        read(
            path,
            apply_file(&mut options, path, FileLayer::User, &mut issues),
        )
        .map(|text| UserFile {
            path: path.clone(),
            text,
        })
    });
    let from_env = spec.environment.as_ref().and_then(|lookup| lookup());
    if let Some(value) = from_env {
        issues.extend(
            options
                .apply_env_flags(&value)
                .into_iter()
                .map(|message| origin_issue("PATHLAMP", message)),
        );
    }
    for assignment in &spec.settings {
        if let Err(message) = options.apply_assignment(assignment) {
            issues.push(origin_issue("--set", message));
        }
    }
    if !spec.profiles.is_empty() {
        options
            .set_from("profile", json!(spec.profiles), Source::CommandLine)
            .expect("a list of names is a valid profile option");
    }
    let rules = load_rules(dir, &mut issues);
    let queries = load_queries(dir, &mut issues);
    let editors = load_editors(dir, &mut issues);
    ConfigLoad {
        options,
        issues,
        spec,
        user_file,
        files,
        rules,
        queries,
        editors,
    }
}
