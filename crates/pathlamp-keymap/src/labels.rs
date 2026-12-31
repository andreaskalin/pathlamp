//! Short labels for bound commands, as data keyed by command string.
//!
//! `profiles/labels.toml` holds the ordered list of groups, the display
//! titles of the groups that need one, and a table from a command
//! string, as the profiles write it, to `[group, label]`.
//! It is embedded in the binary like the profiles. `keys.lint` keeps it
//! in step with them (see [`crate::lint_labels`]).

use std::fmt;
use std::sync::OnceLock;

/// A command's group and its label.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub group: String,
    pub label: String,
}

/// The label table: the ordered groups and the labels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Labels {
    groups: Vec<String>,
    titles: Vec<(String, String)>,
    entries: Vec<(String, Label)>,
    own: Vec<String>,
}

/// Why a label table did not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelsError(pub String);

impl fmt::Display for LabelsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "labels.toml: {}", self.0)
    }
}

impl std::error::Error for LabelsError {}

impl Labels {
    /// The groups, in display order.
    pub fn groups(&self) -> &[String] {
        &self.groups
    }

    /// Every entry: command string and label, in the order written.
    pub fn entries(&self) -> &[(String, Label)] {
        &self.entries
    }

    /// The display title of `group`: its own, or its name capitalised.
    pub fn title(&self, group: &str) -> String {
        if let Some((_, title)) = self.titles.iter().find(|(name, _)| name == group) {
            return title.clone();
        }
        let mut letters = group.chars();
        letters
            .next()
            .map(|first| first.to_uppercase().chain(letters).collect())
            .unwrap_or_default()
    }

    /// Whether `command` has its label for keys of a reader's own, so
    /// no shipped profile needs to bind it.
    pub fn is_own(&self, command: &str) -> bool {
        self.own.iter().any(|c| c == command)
    }

    /// The label of `command`, if the table has it.
    pub fn get(&self, command: &str) -> Option<&Label> {
        self.entries
            .iter()
            .find(|(c, _)| c == command)
            .map(|(_, label)| label)
    }
}

/// Parses a label table: `groups = [..]`, an optional `own = [..]` of
/// command strings for a reader's own keys, an optional `[titles]` table
/// of `group = "Title"`, and a `[labels]` table of
/// `"command string" = [group, label]`.
pub fn load_labels(text: &str) -> Result<Labels, LabelsError> {
    let error = |what: String| LabelsError(what);
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| error(format!("invalid TOML: {e}")))?;
    let groups = match table.get("groups") {
        Some(toml::Value::Array(items)) => items
            .iter()
            .map(|g| {
                g.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| error("`groups` must be strings".into()))
            })
            .collect::<Result<Vec<_>, _>>()?,
        _ => return Err(error("`groups` must be an array of strings".into())),
    };
    let own = match table.get("own") {
        None => Vec::new(),
        Some(toml::Value::Array(items)) => items
            .iter()
            .map(|c| {
                c.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| error("`own` must be strings".into()))
            })
            .collect::<Result<Vec<_>, _>>()?,
        Some(_) => return Err(error("`own` must be an array of strings".into())),
    };
    let mut titles = Vec::new();
    match table.get("titles") {
        None => {}
        Some(toml::Value::Table(rows)) => {
            for (group, title) in rows {
                if !groups.contains(group) {
                    return Err(error(format!("the title `{group}` names no group")));
                }
                let Some(title) = title.as_str() else {
                    return Err(error(format!("the title of `{group}` must be a string")));
                };
                titles.push((group.clone(), title.to_owned()));
            }
        }
        Some(_) => return Err(error("`titles` must be a table".into())),
    }
    let Some(toml::Value::Table(rows)) = table.get("labels") else {
        return Err(error("`labels` must be a table".into()));
    };
    let mut entries = Vec::new();
    for (command, value) in rows {
        let pair = value.as_array().map_or(&[][..], Vec::as_slice);
        let [toml::Value::String(group), toml::Value::String(label)] = pair else {
            return Err(error(format!("`{command}` must be [group, label]")));
        };
        entries.push((
            command.clone(),
            Label {
                group: group.clone(),
                label: label.clone(),
            },
        ));
    }
    Ok(Labels {
        groups,
        titles,
        entries,
        own,
    })
}

const SHIPPED: &str = include_str!("../profiles/labels.toml");

/// The shipped table.
pub fn labels() -> &'static Labels {
    static LABELS: OnceLock<Labels> = OnceLock::new();
    LABELS.get_or_init(|| {
        load_labels(SHIPPED).unwrap_or_else(|e| panic!("shipped label data is invalid: {e}"))
    })
}
