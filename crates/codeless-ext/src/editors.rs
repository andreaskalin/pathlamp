//! The editor `user.open_editor` runs, and the arguments that open it
//! at a line and column: the table of editors (`editors.toml`, shipped
//! in the binary, with a user file over it) and the choice between
//! `$VISUAL`, `$EDITOR` and the option `editor.command`.

use toml::de::{DeTable, DeValue};

use crate::declare::{Issue, in_file_order, line_of};

/// The shipped table, as data.
pub const SHIPPED: &str = include_str!("../editors.toml");

/// One row of the table: the editors it positions, and how.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Editor {
    /// The program names, without a directory or `.exe`.
    pub names: Vec<String>,
    /// The arguments added after the editor's own words, with
    /// `{file}`, `{line}` and `{col}` to replace.
    pub args: Vec<String>,
    /// The flag that keeps a GUI editor in the foreground, for the
    /// documentation; never added.
    pub wait: Option<String>,
    /// Whether the form was confirmed from the editor's own help,
    /// manual or documentation.
    pub verified: bool,
}

/// The editors and the arguments for the ones it does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorTable {
    fallback: Vec<String>,
    editors: Vec<Editor>,
}

impl Default for EditorTable {
    fn default() -> Self {
        Self::shipped()
    }
}

/// What a table's text holds.
struct Parsed {
    fallback: Option<Vec<String>>,
    editors: Vec<Editor>,
}

impl EditorTable {
    /// The table shipped in the binary.
    pub fn shipped() -> EditorTable {
        let parsed = parse(SHIPPED).expect("the shipped editor table parses");
        EditorTable {
            fallback: parsed
                .fallback
                .expect("the shipped editor table has a fallback"),
            editors: parsed.editors,
        }
    }

    /// Puts the user's table `text` over this one: an entry replaces
    /// the entry before it for every name it lists, and adds the names
    /// no entry had; a `[fallback]` replaces the fallback. Text with a
    /// problem changes nothing: the first problem is returned.
    pub fn replace(&mut self, text: &str) -> Result<(), Issue> {
        let parsed = parse(text)?;
        if let Some(fallback) = parsed.fallback {
            self.fallback = fallback;
        }
        for editor in parsed.editors {
            for row in &mut self.editors {
                row.names.retain(|name| !editor.names.contains(name));
            }
            self.editors.retain(|row| !row.names.is_empty());
            self.editors.push(editor);
        }
        Ok(())
    }

    /// The editor's words, then the arguments that open `file` at
    /// `line` and `col` in the form of the row the first word names
    /// (its basename, without `.exe`, `.cmd` or `.bat`), or the
    /// fallback's. `file` is one argument, as it is, whatever it holds.
    pub fn argv(&self, words: &[String], file: &str, line: usize, col: usize) -> Vec<String> {
        let name = words.first().map(|word| basename(word)).unwrap_or_default();
        let args = self
            .editors
            .iter()
            .find(|row| row.names.iter().any(|n| n == name))
            .map_or(&self.fallback, |row| &row.args);
        let (line, col) = (line.to_string(), col.to_string());
        words
            .iter()
            .cloned()
            .chain(args.iter().map(|arg| fill(arg, file, &line, &col)))
            .collect()
    }

    /// The rows, in order.
    pub fn editors(&self) -> &[Editor] {
        &self.editors
    }

    /// The table as a markdown table, for the documentation: one line
    /// per row, then the fallback.
    pub fn markdown(&self) -> String {
        let code = |items: &[String]| {
            items
                .iter()
                .map(|item| format!("`{item}`"))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut text = String::from(
            "| Editor | Arguments added | Wait flag | Verified |\n|---|---|---|---|\n",
        );
        for row in &self.editors {
            let names: Vec<String> = row.names.iter().map(|n| format!("`{n}`")).collect();
            text.push_str(&format!(
                "| {} | {} | {} | {} |\n",
                names.join(", "),
                code(&row.args),
                row.wait
                    .as_ref()
                    .map_or("—".to_owned(), |w| format!("`{w}`")),
                if row.verified { "yes" } else { "no" },
            ));
        }
        text.push_str(&format!(
            "| any other | {} | — | — |\n",
            code(&self.fallback)
        ));
        text
    }
}

/// The program name in `word`: after the last `/` or `\`, without a
/// Windows extension that marks a program.
fn basename(word: &str) -> &str {
    let name = word.rsplit(['/', '\\']).next().unwrap_or(word);
    [".exe", ".cmd", ".bat"]
        .iter()
        .find_map(|ext| {
            let cut = name.len().checked_sub(ext.len())?;
            (name.is_char_boundary(cut) && name[cut..].eq_ignore_ascii_case(ext))
                .then(|| &name[..cut])
        })
        .unwrap_or(name)
}

/// `arg` with each placeholder replaced, in one pass, so that what
/// replaces one is never read again.
fn fill(arg: &str, file: &str, line: &str, col: &str) -> String {
    let mut out = String::new();
    let mut rest = arg;
    while let Some(at) = rest.find('{') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let value = [("{file}", file), ("{line}", line), ("{col}", col)]
            .into_iter()
            .find(|(placeholder, _)| rest.starts_with(placeholder));
        match value {
            Some((placeholder, value)) => {
                out.push_str(value);
                rest = &rest[placeholder.len()..];
            }
            None => {
                out.push('{');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// The fallback and the rows of a table's `text`, or its first problem.
fn parse(text: &str) -> Result<Parsed, Issue> {
    let root = DeTable::parse(text).map_err(|error| Issue {
        line: line_of(text, error.span().map_or(0, |span| span.start)),
        message: error.message().to_owned(),
    })?;
    let issue = |at: usize, message: String| Issue {
        line: line_of(text, at),
        message,
    };
    let mut parsed = Parsed {
        fallback: None,
        editors: Vec::new(),
    };
    for (key, value) in in_file_order(root.get_ref()) {
        let at = key.span().start;
        match (key.get_ref().as_ref(), value.get_ref()) {
            ("fallback", DeValue::Table(fields)) => {
                parsed.fallback = Some(row(text, at, "fallback", fields, false)?.args);
            }
            ("editor", DeValue::Array(rows)) => {
                for entry in rows {
                    let DeValue::Table(fields) = entry.get_ref() else {
                        return Err(issue(
                            entry.span().start,
                            "`editor` must be an array of `[[editor]]` tables".to_owned(),
                        ));
                    };
                    parsed
                        .editors
                        .push(row(text, entry.span().start, "editor", fields, true)?);
                }
            }
            ("fallback", _) => {
                return Err(issue(at, "`fallback` must be a table".to_owned()));
            }
            ("editor", _) => {
                return Err(issue(
                    at,
                    "`editor` must be an array of `[[editor]]` tables".to_owned(),
                ));
            }
            (other, _) => {
                return Err(issue(
                    at,
                    format!("no table `{other}` (the tables are `[fallback]` and `[[editor]]`)"),
                ));
            }
        }
    }
    Ok(parsed)
}

/// One `[[editor]]` (with `names`) or the `[fallback]` (without),
/// whose table starts at `at`.
fn row(
    text: &str,
    at: usize,
    label: &str,
    fields: &DeTable<'_>,
    named: bool,
) -> Result<Editor, Issue> {
    let issue = |at: usize, message: String| Issue {
        line: line_of(text, at),
        message,
    };
    let mut editor = Editor {
        names: Vec::new(),
        args: Vec::new(),
        wait: None,
        verified: true,
    };
    let (mut has_names, mut has_args) = (false, false);
    for (key, value) in in_file_order(fields) {
        let field = key.get_ref().as_ref();
        let at = value.span().start;
        let wrong = |what: &str| issue(at, format!("`{label}.{field}` must be {what}"));
        match (field, value.get_ref()) {
            ("names", value) if named => {
                editor.names = strings(value)
                    .filter(|names| !names.is_empty())
                    .ok_or_else(|| wrong("a list of program names, not empty"))?;
                has_names = true;
            }
            ("args", value) => {
                editor.args = strings(value).ok_or_else(|| wrong("a list of strings"))?;
                has_args = true;
            }
            ("wait", DeValue::String(wait)) if named => editor.wait = Some(wait.to_string()),
            ("wait", _) if named => return Err(wrong("a string")),
            ("verified", DeValue::Boolean(verified)) if named => editor.verified = *verified,
            ("verified", _) if named => return Err(wrong("true or false")),
            _ => {
                let fields = if named {
                    "names, args, wait, verified"
                } else {
                    "args"
                };
                return Err(issue(
                    key.span().start,
                    format!("no field `{field}` in `{label}` (the fields are {fields})"),
                ));
            }
        }
    }
    if named && !has_names {
        return Err(issue(at, format!("`[[{label}]]` has no `names`")));
    }
    if !has_args {
        let table = if named {
            format!("[[{label}]]")
        } else {
            format!("[{label}]")
        };
        return Err(issue(at, format!("`{table}` has no `args`")));
    }
    Ok(editor)
}

/// The strings of an array that holds only strings.
fn strings(value: &DeValue<'_>) -> Option<Vec<String>> {
    let DeValue::Array(items) = value else {
        return None;
    };
    items
        .iter()
        .map(|item| match item.get_ref() {
            DeValue::String(text) => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

/// The words of the editor to run: `visual`, else `editor`, else
/// `configured`, the first that holds more than whitespace, split on
/// whitespace.
pub fn choose(visual: Option<&str>, editor: Option<&str>, configured: &str) -> Option<Vec<String>> {
    [visual, editor, Some(configured)]
        .into_iter()
        .flatten()
        .find(|value| !value.trim().is_empty())
        .map(|value| value.split_whitespace().map(str::to_owned).collect())
}
