//! `prompt.complete`: completion of a command line, the way a shell
//! completes it. The editing state of a prompt belongs to the client;
//! this takes the line and the cursor and keeps nothing.
//!
//! The word being completed is the text between the last whitespace (or
//! `=`, for a value) before the cursor and the cursor. What follows the
//! cursor is ignored. Providers, by position: command names for the
//! first word; parameter names (`name=`) once the first word is a
//! command; values for `key=` words: the enumerated values or booleans
//! of the parameter's schema, option names (`config.*` `name`), shipped
//! key profile names (`keys.profile` `name`, `keys.lint` `profiles`)
//! and paths (`path`, `file`, `from`).

use std::path::{Path, PathBuf};

use pathlamp_command::{CommandSpec, Context, Error, Layer, RegisterError, Registry, Stability};
use pathlamp_platform::paths;
use pathlamp_platform::sight::Sight;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use unicode_segmentation::UnicodeSegmentation;

use crate::config_files::ConfigLoad;
use crate::discovery::Discovery;

use super::fs::{document_base, fallback_root, home_dir, project_root};
use super::open::Open;

/// The most directory entries one completion reads, so that a huge
/// directory cannot stall the main loop.
const MAX_ENTRIES: usize = 5000;

/// Parameters whose values are filesystem paths.
const PATH_PARAMS: [&str; 3] = ["path", "file", "from"];

#[derive(Deserialize, JsonSchema)]
struct CompleteParams {
    /// The line being edited, such as `nav.f` or `fs.list path=do`.
    line: String,
    /// The cursor, in graphemes from the start of the line, as
    /// `prompt.edit` counts it. A value past the end is the end.
    cursor: usize,
}

/// A completion: the longest common prefix and every candidate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
struct Completion {
    /// The longest word every candidate starts with; the empty string
    /// when there is no candidate. It begins with the word typed so far,
    /// so what to insert is the part of `prefix` after the longest
    /// ending of the text before the cursor that `prefix` starts with.
    prefix: String,
    /// Every matching word, in a stable order: command order
    /// (sorted by name), otherwise sorted.
    candidates: Vec<String>,
}

/// The state slot of `prompt.complete`: it has none of its own, the
/// command reads the command list and the options from other slots.
struct Complete;

/// What the providers draw on.
struct Sources<'a> {
    /// Each command's name and the JSON Schema of its parameters.
    commands: Vec<(&'a str, &'a Value)>,
    options: Vec<&'a str>,
    profiles: &'a [&'a str],
    /// Lists a directory: entry names, and whether each is a directory.
    list_dir: &'a dyn Fn(&Path) -> Vec<(String, bool)>,
    /// The current document 's directory (see `fs::document_base`), in
    /// which relative paths are completed.
    from: Option<&'a Path>,
    /// Where relative paths are completed when nothing matches beside
    /// the document: the project root, or the working directory.
    root: &'a Path,
    home: Option<&'a Path>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Complete)?;
    registry.register_with_context(
        CommandSpec::new(
            "prompt.complete",
            Layer::Primitive,
            Stability::Unstable,
            "Completes the command line `line` at `cursor` (graphemes, as \
             `prompt.edit` counts them) the way a shell does, and keeps no \
             state. Returns the longest common `prefix` of the matching \
             words and every one of them in `candidates`. Providers: \
             command names for the first word; parameter names (`key=`) \
             after a command; values after `key=`: enumerated values and \
             booleans from the parameter's schema, option names, key \
             profile names and paths (directories end in `/`; a name with \
             whitespace or a quote is left out, since it could not be \
             typed unquoted). No match is not an error: an empty prefix \
             and no candidates.",
        ),
        |context: &mut Context<'_, Complete>, p: CompleteParams| {
            let options: Vec<String> = context
                .other_state::<ConfigLoad>()
                .map(|c| c.options.list().into_iter().map(|o| o.name).collect())
                .unwrap_or_default();
            let discovery = context.other_state::<Discovery>().cloned();
            let discovery = discovery.unwrap_or_default();
            let sight = context.other_state::<Open>().map(|o| o.sight().clone());
            let sight = sight.unwrap_or_default();
            let base = context.other_state::<Open>().and_then(|o| document_base(o));
            let root = base.as_deref().map_or_else(fallback_root, project_root);
            let home = home_dir();
            // A typed name is joined to these, whatever it is.
            let literal = |dir: Option<PathBuf>| dir.map(|dir| paths::literal(&dir));
            let (base, home) = (literal(base), literal(home));
            let sources = Sources {
                commands: discovery
                    .methods
                    .iter()
                    .map(|m| (m.name.as_str(), &m.params_schema))
                    .collect(),
                options: options.iter().map(String::as_str).collect(),
                profiles: &pathlamp_keymap::PROFILE_NAMES,
                list_dir: &|dir| read_dir(&sight, dir),
                from: base.as_deref(),
                root: &paths::literal(&root),
                home: home.as_deref(),
            };
            Ok::<_, Error>(complete(&p.line, p.cursor, &sources))
        },
    )
}

/// The entries of `dir`, at most [`MAX_ENTRIES`], and whether each is a
/// directory; none when it cannot be read. A link that leads away is not
/// looked through: it is no directory, and has no entries.
fn read_dir(sight: &Sight, dir: &Path) -> Vec<(String, bool)> {
    if sight.leads_by_now(dir).away().is_some() {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .take(MAX_ENTRIES)
        .filter_map(Result::ok)
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let path = e.path();
            let is_link = e.file_type().is_ok_and(|kind| kind.is_symlink());
            let is_away = is_link && sight.entry_leads(&path).away().is_some();
            let is_dir = !is_away && std::fs::metadata(path).is_ok_and(|m| m.is_dir());
            Some((name, is_dir))
        })
        .collect()
}

fn complete(line: &str, cursor: usize, sources: &Sources) -> Completion {
    let end = line
        .grapheme_indices(true)
        .nth(cursor)
        .map_or(line.len(), |(i, _)| i);
    let left = &line[..end];
    let word_start = left.rfind(char::is_whitespace).map_or(0, |i| {
        i + left[i..].chars().next().map_or(1, char::len_utf8)
    });
    let (before, word) = left.split_at(word_start);
    if word.contains(['\'', '"']) {
        return finish(Vec::new());
    }
    let previous: Vec<&str> = before.split_whitespace().collect();
    let candidates = match previous.first() {
        None => sources
            .commands
            .iter()
            .map(|(name, _)| *name)
            .filter(|name| name.starts_with(word))
            .map(String::from)
            .collect(),
        Some(method) => {
            let Some((_, schema)) = sources.commands.iter().find(|(name, _)| name == method) else {
                return finish(Vec::new());
            };
            match word.split_once('=') {
                Some((key, value)) => complete_value(method, key, value, schema, sources),
                None => complete_param(word, &previous[1..], schema),
            }
        }
    };
    finish(candidates)
}

/// `name=` for each parameter of `schema` that starts with `word` and
/// is not given yet.
fn complete_param(word: &str, given: &[&str], schema: &Value) -> Vec<String> {
    let Some(Value::Object(properties)) = schema.get("properties") else {
        return Vec::new();
    };
    properties
        .keys()
        .filter(|name| name.starts_with(word))
        .filter(|name| {
            !given
                .iter()
                .any(|g| g.split('=').next() == Some(name.as_str()))
        })
        .map(|name| format!("{name}="))
        .collect()
}

fn complete_value(
    method: &str,
    key: &str,
    value: &str,
    schema: &Value,
    sources: &Sources,
) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut sort = true;
    if method.starts_with("config.") && key == "name" {
        found.extend(sources.options.iter().map(|s| s.to_string()));
    } else if (method == "keys.profile" && key == "name")
        || (method == "keys.lint" && key == "profiles")
    {
        found.extend(sources.profiles.iter().map(|s| s.to_string()));
        sort = false;
    } else if PATH_PARAMS.contains(&key) {
        found.extend(pathlamp_nav::complete_path(
            value,
            sources.from,
            sources.root,
            sources.home,
            sources.list_dir,
        ));
    } else if let Some(property) = schema.get("properties").and_then(|p| p.get(key)) {
        found.extend(enumerated(property, schema, 0));
        sort = false;
    }
    if sort {
        found.sort();
    }
    found.retain(|c| c.starts_with(value));
    found
}

/// The values a parameter's schema enumerates: strings of `enum`,
/// `const` and the variants of `oneOf`/`anyOf`, through `$ref`; `true`
/// and `false` for a boolean.
fn enumerated(property: &Value, root: &Value, depth: usize) -> Vec<String> {
    if depth > 4 {
        return Vec::new();
    }
    let mut out = Vec::new();
    if let Some(target) = property
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|r| r.strip_prefix("#/"))
        .and_then(|path| path.split('/').try_fold(root, |v, k| v.get(k)))
    {
        out.extend(enumerated(target, root, depth + 1));
    }
    if let Some(Value::Array(values)) = property.get("enum") {
        out.extend(values.iter().filter_map(Value::as_str).map(String::from));
    }
    if let Some(s) = property.get("const").and_then(Value::as_str) {
        out.push(s.to_string());
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(Value::Array(variants)) = property.get(key) {
            for variant in variants {
                out.extend(enumerated(variant, root, depth + 1));
            }
        }
    }
    let is_boolean = match property.get("type") {
        Some(Value::String(t)) => t == "boolean",
        Some(Value::Array(types)) => types.iter().any(|t| t == "boolean"),
        _ => false,
    };
    if is_boolean {
        out.extend(["true".to_string(), "false".to_string()]);
    }
    out
}

/// Drops duplicates (keeping the first) and takes the common prefix.
fn finish(candidates: Vec<String>) -> Completion {
    let mut unique: Vec<String> = Vec::new();
    for candidate in candidates {
        if !unique.contains(&candidate) {
            unique.push(candidate);
        }
    }
    let prefix = common_prefix(&unique);
    Completion {
        prefix,
        candidates: unique,
    }
}

/// The longest string, by graphemes, that every one starts with.
fn common_prefix(words: &[String]) -> String {
    let Some((first, rest)) = words.split_first() else {
        return String::new();
    };
    let mut end = first.len();
    for word in rest {
        let mut common = 0;
        for (a, b) in first[..end].graphemes(true).zip(word.graphemes(true)) {
            if a != b {
                break;
            }
            common += a.len();
        }
        end = common;
    }
    first[..end].to_string()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    fn no_dir(_: &Path) -> Vec<(String, bool)> {
        Vec::new()
    }

    fn run(line: &str, schemas: &[(&str, Value)]) -> Completion {
        let sources = Sources {
            commands: schemas.iter().map(|(n, s)| (*n, s)).collect(),
            options: Vec::new(),
            profiles: &[],
            list_dir: &no_dir,
            from: None,
            root: Path::new("."),
            home: None,
        };
        complete(line, line.graphemes(true).count(), &sources)
    }

    fn bare(names: &[&'static str]) -> Vec<(&'static str, Value)> {
        names.iter().map(|n| (*n, json!({}))).collect()
    }

    #[test]
    fn parameter_names_come_from_the_methods_schema() {
        let schemas = [(
            "view.scroll",
            json!({"properties": {"unit": {}, "amount": {}}}),
        )];
        let got = run("view.scroll un", &schemas);
        assert_eq!(got.candidates, ["unit="]);
        assert_eq!(got.prefix, "unit=");
    }

    #[test]
    fn a_given_parameter_is_not_offered_again() {
        let schemas = [("a.b", json!({"properties": {"unit": {}, "up": {}}}))];
        assert_eq!(run("a.b unit=x u", &schemas).candidates, ["up="]);
    }

    #[test]
    fn enumerated_values_follow_the_key() {
        let schemas = [(
            "a.b",
            json!({
                "properties": {"unit": {"$ref": "#/$defs/Unit"}},
                "$defs": {"Unit": {"oneOf": [{"const": "line"}, {"const": "page"}]}}
            }),
        )];
        let got = run("a.b unit=", &schemas);
        assert_eq!(got.candidates, ["line", "page"]);
        assert_eq!(run("a.b unit=p", &schemas).prefix, "page");
    }

    #[test]
    fn the_text_after_the_cursor_is_ignored() {
        let schemas = bare(&["nav.back", "nav.forward"]);
        let sources = Sources {
            commands: schemas.iter().map(|(n, s)| (*n, s)).collect(),
            options: Vec::new(),
            profiles: &[],
            list_dir: &no_dir,
            from: None,
            root: Path::new("."),
            home: None,
        };
        assert_eq!(complete("nav.b xyz", 5, &sources).prefix, "nav.back");
    }

    #[test]
    fn a_quoted_word_has_no_completion() {
        let schemas = [("a.b", json!({"properties": {"path": {}}}))];
        assert!(run("a.b path='x", &schemas).candidates.is_empty());
    }

    fn word() -> impl Strategy<Value = String> {
        "[abc.]{0,6}"
    }

    proptest! {
        #[test]
        fn the_prefix_is_the_longest_common_prefix(
            names in proptest::collection::vec("[abc]{1,2}\\.[abc]{1,4}", 0..8),
            typed in word(),
        ) {
            let schemas: Vec<(&str, Value)> =
                names.iter().map(|n| (n.as_str(), json!({}))).collect();
            let got = run(&typed, &schemas);
            for candidate in &got.candidates {
                prop_assert!(candidate.starts_with(&got.prefix));
                prop_assert!(candidate.starts_with(&typed));
            }
            if got.candidates.is_empty() {
                prop_assert_eq!(got.prefix, "");
            } else {
                let next: Vec<Option<char>> = got
                    .candidates
                    .iter()
                    .map(|c| c[got.prefix.len()..].chars().next())
                    .collect();
                let all_equal_and_present =
                    next[0].is_some() && next.iter().all(|n| *n == next[0]);
                prop_assert!(!all_equal_and_present);
            }
        }
    }
}
