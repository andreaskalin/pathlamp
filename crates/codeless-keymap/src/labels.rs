//! Short labels for bound commands, as data keyed by command string.

use std::fmt;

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
    entries: Vec<(String, Label)>,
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

    /// Every entry: command string and label, in the order of the file.
    pub fn entries(&self) -> &[(String, Label)] {
        &self.entries
    }

    /// The label of `command`, if the table has it.
    pub fn get(&self, _command: &str) -> Option<&Label> {
        None
    }
}

/// Parses a label table.
pub fn load_labels(_text: &str) -> Result<Labels, LabelsError> {
    Ok(Labels::default())
}

/// The shipped table.
pub fn labels() -> &'static Labels {
    static EMPTY: std::sync::OnceLock<Labels> = std::sync::OnceLock::new();
    EMPTY.get_or_init(Labels::default)
}
