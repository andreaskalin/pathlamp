//! The user's bindings from the configuration file: `[keys.<context>]`
//! tables of `"key notation" = "command string"`. An empty command
//! string unbinds the key.
//!
//! Pure: text in, a [`Layer`] and the problems found out. The command
//! side is checked by a function the caller supplies, since only the
//! caller knows which commands exist.

use codeless_command::did_you_mean;
use toml::de::{DeTable, DeValue};

use crate::{Context, Entry, Layer, parse};

/// One problem in the `keys` tables; it never stops the other
/// bindings from loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserIssue {
    /// The 1-based line the problem is on.
    pub line: usize,
    pub message: String,
}

/// What [`load_user`] found.
#[derive(Debug, Clone, Default)]
pub struct UserKeys {
    /// The valid bindings and unbinds.
    pub layer: Layer,
    pub issues: Vec<UserIssue>,
}

/// The name of the top-level table that holds key bindings. It is not
/// an option: the options loader (`codeless-config`) leaves it alone.
const KEYS_TABLE: &str = "keys";

fn line_of(text: &str, at: usize) -> usize {
    let end = at.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

/// Reads the `keys` table of the configuration file `text`. `command_ok`
/// judges a non-empty command string and returns why it is not valid.
/// Text that is not TOML gives no bindings and no issues: the options
/// loader reports that.
pub fn load_user(text: &str, command_ok: &dyn Fn(&str) -> Result<(), String>) -> UserKeys {
    let mut out = UserKeys::default();
    let Ok(table) = DeTable::parse(text) else {
        return out;
    };
    let mut issue = |at: usize, message: String| {
        out.issues.push(UserIssue {
            line: line_of(text, at),
            message,
        })
    };
    let Some((_, keys)) = table.get_ref().get_key_value(KEYS_TABLE) else {
        return out;
    };
    let DeValue::Table(contexts) = keys.get_ref() else {
        issue(keys.span().start, "`keys` must be a table".to_owned());
        return out;
    };
    let mut bindings = Vec::new();
    for (name, value) in contexts {
        let DeValue::Table(entries) = value.get_ref() else {
            // A plain value under `keys` is an option (`keys.profile`),
            // which the options loader applies and reports.
            continue;
        };
        let Ok(context) = name.get_ref().parse::<Context>() else {
            let meant = did_you_mean(name.get_ref(), Context::ALL.map(Context::name))
                .map(|meant| format!("; did you mean `{meant}`?"))
                .unwrap_or_default();
            issue(
                name.span().start,
                format!("unknown key context `{}`{meant}", name.get_ref()),
            );
            continue;
        };
        for (notation, command) in entries {
            bindings.push((context, notation, command));
        }
    }
    for (context, notation, command) in bindings {
        let at = notation.span().start;
        let keys = match notation
            .get_ref()
            .split_whitespace()
            .map(parse)
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(keys) if !keys.is_empty() => keys,
            Ok(_) => {
                issue(at, "empty key sequence".to_owned());
                continue;
            }
            Err(e) => {
                issue(at, format!("key `{}`: {e}", notation.get_ref()));
                continue;
            }
        };
        let value_at = command.span().start;
        let DeValue::String(command) = command.get_ref() else {
            issue(
                value_at,
                format!("`{}` must be bound to a command string", notation.get_ref()),
            );
            continue;
        };
        let entry = if command.is_empty() {
            Entry::Unbind
        } else if let Err(why) = command_ok(command) {
            issue(value_at, format!("key `{}`: {why}", notation.get_ref()));
            continue;
        } else {
            Entry::Command(command.to_string())
        };
        out.layer
            .set(context, &keys, entry)
            .expect("a parsed sequence is not empty");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accept(command: &str) -> Result<(), String> {
        if command.starts_with("view.") {
            Ok(())
        } else {
            Err(format!("unknown command `{command}`"))
        }
    }

    fn key(notation: &str) -> Vec<crate::Key> {
        notation
            .split_whitespace()
            .map(|k| parse(k).unwrap())
            .collect()
    }

    #[test]
    fn a_binding_lands_in_the_layer_of_its_context() {
        let text = "[keys.document]\n\"ctrl-j\" = \"view.scroll unit=line count=5\"\n";
        let loaded = load_user(text, &accept);
        assert!(loaded.issues.is_empty());
        assert_eq!(
            loaded.layer.get(Context::Document, &key("ctrl-j")),
            Some(&Entry::Command("view.scroll unit=line count=5".into()))
        );
        assert_eq!(loaded.layer.get(Context::Toc, &key("ctrl-j")), None);
    }

    #[test]
    fn an_empty_command_is_an_unbind() {
        let loaded = load_user("[keys.document]\nj = \"\"\n", &accept);
        assert_eq!(
            loaded.layer.get(Context::Document, &key("j")),
            Some(&Entry::Unbind)
        );
    }

    #[test]
    fn a_sequence_and_dotted_keys_work() {
        let text = "keys.document.\"g x\" = \"view.top\"\n";
        let loaded = load_user(text, &accept);
        assert!(loaded.issues.is_empty());
        assert!(loaded.layer.get(Context::Document, &key("g x")).is_some());
    }

    #[test]
    fn an_unknown_command_is_reported_with_its_line_and_the_rest_loads() {
        let text = "[keys.document]\na = \"nope.x\"\nb = \"view.top\"\n";
        let loaded = load_user(text, &accept);
        assert_eq!(loaded.issues.len(), 1);
        assert_eq!(loaded.issues[0].line, 2);
        assert!(loaded.issues[0].message.contains("nope.x"));
        assert!(loaded.layer.get(Context::Document, &key("a")).is_none());
        assert!(loaded.layer.get(Context::Document, &key("b")).is_some());
    }

    #[test]
    fn unparsable_notation_is_reported_with_its_line_and_skipped() {
        let text = "[keys.document]\n\n\"ctrl-\" = \"view.top\"\nb = \"view.top\"\n";
        let loaded = load_user(text, &accept);
        assert_eq!(loaded.issues.len(), 1);
        assert_eq!(loaded.issues[0].line, 3);
        assert!(loaded.layer.get(Context::Document, &key("b")).is_some());
    }

    #[test]
    fn an_unknown_context_and_a_non_string_command_are_reported() {
        let text = "[keys.bogus]\na = \"view.top\"\n[keys.document]\nb = 3\nc = \"view.top\"\n";
        let loaded = load_user(text, &accept);
        let lines: Vec<_> = loaded.issues.iter().map(|i| i.line).collect();
        assert_eq!(lines, [1, 4]);
        assert!(loaded.layer.get(Context::Document, &key("c")).is_some());
    }

    #[test]
    fn no_keys_table_and_invalid_toml_give_nothing() {
        assert!(load_user("view.wrap = false\n", &accept).issues.is_empty());
        let broken = load_user("[keys.document\n", &accept);
        assert!(broken.issues.is_empty());
    }
}
