//! The environment layer (`PATHLAMP`, in the manner of `LESS`) and the
//! command-line layer (`--set NAME=VALUE`). Pure: the text in, the
//! options and the problems out; reading the environment belongs to the
//! caller.

use serde_json::{Value, json};

use crate::{Options, Source};

/// The option a short flag of `PATHLAMP` sets, and the value it sets it
/// to. `-i` is less's smart case: ignore case unless the pattern has an
/// upper-case letter. The one table of the letters, for `PATHLAMP` and
/// for the command line.
pub fn flag(letter: char) -> Option<(&'static str, Value)> {
    Some(match letter {
        'N' => ("view.line_numbers", json!(true)),
        'S' => ("view.wrap", json!(false)),
        'i' => ("search.case", json!("smart")),
        'R' => ("view.raw_control", json!(true)),
        'F' => ("term.quit_if_one_screen", json!(true)),
        'X' => ("term.alternate_screen", json!(false)),
        _ => return None,
    })
}

impl Options {
    /// Applies the value of `PATHLAMP`: whitespace-separated words, each
    /// a cluster of short flags (`-NS` is `-N -S`), as the environment
    /// layer. A word that is not such a cluster and a flag that is not
    /// mapped are reported, each distinct one once, and skipped while
    /// everything else applies.
    pub fn apply_env_flags(&mut self, value: &str) -> Vec<String> {
        let mut issues: Vec<String> = Vec::new();
        let mut report = |message: String| {
            if !issues.contains(&message) {
                issues.push(message);
            }
        };
        let mut set = Vec::new();
        for word in value.split_whitespace() {
            let flags = word.strip_prefix('-').unwrap_or("");
            if !flags.starts_with(|c: char| c.is_ascii_alphabetic()) {
                report(format!(
                    "`{word}` is not a flag; expected short flags such as `-N`"
                ));
                continue;
            }
            for letter in flags.chars() {
                match flag(letter) {
                    Some(setting) => set.push(setting),
                    None => report(format!("unknown flag `-{letter}`")),
                }
            }
        }
        for (name, value) in set {
            self.set_from(name, value, Source::Environment)
                .expect("every flag maps to a registered option it fits");
        }
        issues
    }

    /// Applies `NAME=VALUE` as the command-line layer. VALUE is JSON, or
    /// a plain string when it is not valid JSON. An unknown name or a
    /// value that does not fit the option is an error and changes
    /// nothing.
    pub fn apply_assignment(&mut self, assignment: &str) -> Result<(), String> {
        let (name, text) = assignment
            .split_once('=')
            .filter(|(name, _)| !name.is_empty())
            .ok_or_else(|| format!("`{assignment}` is not NAME=VALUE"))?;
        let value = serde_json::from_str(text).unwrap_or_else(|_| Value::String(text.to_owned()));
        self.set_from(name, value, Source::CommandLine)
            .map_err(|e| e.message().to_owned())
    }
}
