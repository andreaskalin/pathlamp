//! Loading the configuration files: base, named profiles, user file. A
//! broken file never prevents startup or a reload: every problem becomes
//! a [`ConfigIssue`] that names the file and the line, and the options it
//! does not affect keep the next-lower layer's value.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use codeless_config::{FileLayer, Options, Source};
use serde_json::json;

/// One problem found while loading a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigIssue {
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

/// What to load: the user file, whose directory holds `base.toml` and
/// `profiles/NAME.toml`, and the profiles `--profile` asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigSpec {
    pub file: Option<PathBuf>,
    /// Replaces the `profile` option when not empty.
    pub profiles: Vec<String>,
}

/// The options after loading, what went wrong on the way, and what to
/// load again on [`reload`](ConfigLoad::reload).
pub struct ConfigLoad {
    pub options: Options,
    pub issues: Vec<ConfigIssue>,
    pub spec: ConfigSpec,
}

impl Default for ConfigLoad {
    fn default() -> Self {
        load(ConfigSpec::default())
    }
}

impl ConfigLoad {
    /// Reads every file again. What `config.set` changed is kept; a file
    /// that is broken now contributes only what is valid in it.
    pub fn reload(&mut self) {
        let mut fresh = load(self.spec.clone());
        fresh.options.keep_runtime_of(&self.options);
        *self = fresh;
    }
}

/// Applies the file at `path` as `layer`. No file there is no
/// configuration and no issue.
fn apply_file(options: &mut Options, path: &Path, layer: FileLayer, issues: &mut Vec<ConfigIssue>) {
    match fs::read_to_string(path) {
        Ok(text) => issues.extend(options.apply_toml(&text, layer, path).into_iter().map(
            |issue| ConfigIssue {
                file: path.to_path_buf(),
                line: Some(issue.line),
                message: issue.message,
            },
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => issues.push(ConfigIssue {
            file: path.to_path_buf(),
            line: None,
            message: error.to_string(),
        }),
    }
}

fn is_plain_name(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\'])
}

/// The options with the layers applied: built-in defaults, base, named
/// profiles, user file, command line. No file anywhere is no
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
    if let Some(base) = &base {
        apply_file(&mut options, base, FileLayer::Base, &mut issues);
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
                let path = dir.join("profiles").join(format!("{name}.toml"));
                if path.is_file() {
                    apply_file(&mut options, &path, FileLayer::Profile, &mut issues);
                } else {
                    issues.push(ConfigIssue {
                        file: path,
                        line: None,
                        message: format!("profile `{name}` not found"),
                    });
                }
            }
        }
    }
    if let Some(user) = &spec.file {
        apply_file(&mut options, user, FileLayer::User, &mut issues);
    }
    if !spec.profiles.is_empty() {
        options
            .set_from("profile", json!(spec.profiles), Source::CommandLine)
            .expect("a list of names is a valid profile option");
    }
    ConfigLoad {
        options,
        issues,
        spec,
    }
}
