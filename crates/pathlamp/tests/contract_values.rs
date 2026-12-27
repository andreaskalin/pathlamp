//! Every value that `docs/command-signatures.md` gives for a parameter
//! is one that the schema of the command takes, as `rpc.discover`
//! describes it. Nothing is run.
//!
//! The values are read from the contract in three notations: a span
//! `name=a|b` in the parameter column of a command's row, a command
//! string such as `prompt.open kind=search direction=backward` anywhere,
//! and the table of the targets of `view.goto`. Those that the contract
//! says in words are listed here by hand ([`IN_WORDS`]).

mod common;
mod described;

use std::collections::BTreeSet;
use std::path::Path;

use described::{fits, run};
use pathlamp_command::parse_command_string;
use serde_json::{Value, json};

/// A command, a parameter and a value.
type Claim = (String, String, String);

/// Values that the contract gives in words, or in the row of another
/// command: commands, a parameter and its values.
const IN_WORDS: [(&[&str], &str, &[&str]); 7] = [
    (&["view.goto"], "direction", &["next", "prev"]),
    // The motions of the column cursor, told in prose above the table.
    (
        &["view.goto"],
        "target",
        &[
            "char",
            "word",
            "word_end",
            "row",
            "line_start",
            "line_end",
            "find",
            "till",
        ],
    ),
    (&["keys.effective"], "format", &["json", "markdown"]),
    (&["keys.profile"], "name", &["vi", "emacs", "less"]),
    (
        &["clip.policy"],
        "policy",
        &["auto", "osc52", "native", "osc52+native", "off"],
    ),
    (
        &["search.start", "search.tree", "search.filter_lines"],
        "mode",
        &["plain", "regex"],
    ),
    (
        &["search.start", "search.tree", "search.filter_lines"],
        "case",
        &["smart", "sensitive", "insensitive"],
    ),
];

/// What stands for `\|`, a bar within a cell of a table.
const BAR: char = '\u{1}';

/// The cells of a table row; empty for any other line.
fn cells(line: &str) -> Vec<String> {
    let Some(row) = line.strip_prefix('|') else {
        return Vec::new();
    };
    let row = row.replace("\\|", &BAR.to_string());
    let row = row.trim_end().trim_end_matches('|');
    row.split('|').map(|cell| cell.replace(BAR, "|")).collect()
}

/// The code spans of `text`.
fn spans(text: &str) -> impl Iterator<Item = &str> {
    text.split('`').skip(1).step_by(2)
}

/// The values of `name=a|b`; `None` for what is not of that form, as a
/// placeholder (`<kind>`, `TOOL`, `…`) is not.
fn assignment(word: &str) -> Option<(&str, Vec<&str>)> {
    let (name, values) = word.split_once('=')?;
    let plain = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "_-.+".contains(c))
    };
    let values: Vec<&str> = values.split('|').collect();
    (plain(name) && values.iter().all(|v| plain(v))).then_some((name, values))
}

fn claim(claims: &mut BTreeSet<Claim>, command: &str, param: &str, values: &[&str]) {
    for value in values {
        claims.insert((command.into(), param.into(), (*value).into()));
    }
}

/// What the contract says; `commands` are the names there are.
fn claims(contract: &str, commands: &BTreeSet<String>) -> BTreeSet<Claim> {
    let mut claims = BTreeSet::new();
    let mut section = "";
    for line in contract.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            section = heading;
        }
        let cells = cells(line);

        // The parameter column of the rows of the commands.
        if (section.starts_with("Layer ") || section == "Later phases") && cells.len() > 1 {
            // `user.<name>` is whatever the user declares.
            for command in spans(&cells[0]).filter(|c| !c.contains('<')) {
                for (param, values) in spans(&cells[1]).filter_map(assignment) {
                    claim(&mut claims, command, param, &values);
                }
            }
        }

        // The targets of `view.goto`, but those said not to be built.
        if section == "Moving between things" && cells.len() > 1 && !cells[1].contains("(not built")
        {
            for target in spans(&cells[0]).filter(|&t| t != "target") {
                claim(&mut claims, "view.goto", "target", &[target]);
            }
        }

        // Command strings. The first column of the decisions holds what
        // was asked, rejected spellings among it.
        let text = if section == "Decisions recorded here" {
            cells.get(1).cloned().unwrap_or_default()
        } else if cells.is_empty() {
            line.to_owned()
        } else {
            cells.join(" ; ")
        };
        for span in spans(&text) {
            let mut words = span.split(' ');
            let command = words.next().unwrap_or_default();
            if commands.contains(command) {
                for (param, values) in words.filter_map(assignment) {
                    claim(&mut claims, command, param, &values);
                }
            }
        }
    }
    for (named, param, values) in IN_WORDS {
        for command in named {
            claim(&mut claims, command, param, values);
        }
    }
    claims
}

/// What is wrong with `claim`, going by `methods`.
fn fault((command, param, value): &Claim, methods: &[Value]) -> Option<String> {
    let said = format!("{command} {param}={value}");
    let Some(method) = methods.iter().find(|m| m["name"] == json!(command)) else {
        return Some(format!("`{said}`: no command `{command}`"));
    };
    let described = method["params"].as_array().unwrap();
    let Some(described) = described.iter().find(|p| p["name"] == json!(param)) else {
        return Some(format!("`{said}`: no parameter `{param}`"));
    };
    let (_, given) = parse_command_string(&said).unwrap();
    let schema = &described["schema"];
    (!fits(&given[param.as_str()], schema, schema))
        .then(|| format!("`{said}`: the schema does not take the value"))
}

#[test]
fn every_value_of_the_contract_is_one_that_the_schema_takes() {
    let discovery = run(&["rpc.discover"]);
    let methods = discovery["methods"].as_array().unwrap();
    let commands = methods
        .iter()
        .map(|m| m["name"].as_str().unwrap().to_owned())
        .collect();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/command-signatures.md");
    let claims = claims(&std::fs::read_to_string(path).unwrap(), &commands);

    // Each notation is read: one value that only it gives.
    for (command, param, value) in [
        ("dir.sort", "by", "mtime"),
        ("prompt.edit", "direction", "prev"),
        ("prompt.open", "direction", "backward"),
        ("view.goto", "target", "hunk"),
        ("keys.profile", "name", "less"),
    ] {
        let wanted = (command.into(), param.into(), value.into());
        assert!(claims.contains(&wanted), "not read: {wanted:?}");
    }
    assert!(claims.len() > 100, "only {} values were read", claims.len());

    let faulty: Vec<String> = claims.iter().filter_map(|c| fault(c, methods)).collect();
    assert!(faulty.is_empty(), "\n{}", faulty.join("\n"));
}
