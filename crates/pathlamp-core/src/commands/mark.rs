//! `mark.*`: named locations, as in vi. The marks themselves are
//! `pathlamp_nav::Marks`, held in the session's [`Open`] state; `mark.jump`
//! goes through [`Open::jump`], so it is a jump like `nav.goto` is.

use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_model::Location;
use pathlamp_nav::PREVIOUS;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::doc::{STDIN, load, load_noted, long_line_threshold};
use super::nav::{START, position};
use super::open::{Open, place_in};

#[derive(Deserialize, JsonSchema)]
struct SetParams {
    /// One letter: lower-case is local to the document, upper-case is
    /// global.
    name: String,
    /// The file to mark; `-` is standard input, as `doc.text` reads it.
    /// Omitted: the current document.
    #[serde(default)]
    path: Option<String>,
    /// 1-based line. With no `path` and no `line`, the mark is set to the
    /// current location.
    #[serde(default)]
    line: Option<usize>,
    /// 1-based column in Unicode scalar values; needs `line`. Default 1.
    #[serde(default)]
    col: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
struct NameParams {
    /// A letter, or `'` for the position before the last jump.
    name: String,
}

/// One mark, as `mark.list` lists it.
#[derive(Serialize, JsonSchema)]
struct MarkEntry {
    name: String,
    location: Location,
}

#[derive(Serialize, JsonSchema)]
struct MarkList {
    marks: Vec<MarkEntry>,
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.register_with_context(
        CommandSpec::new(
            "mark.set",
            Layer::Session,
            Stability::Unstable,
            "Sets the mark `name` (one letter) to the current location, as \
             the client last reported it with `nav.update`, or to `path`, \
             `line` and `col` when given (`path` defaults to the current \
             document). A lower-case name is local to the document it is \
             set in; an upper-case name is global. `'` cannot be set: it is \
             the position before the last jump. With no location to use, \
             error 1001. Returns an empty object.",
        ),
        |context: &mut Context<'_, Open>, p: SetParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let name = letter(&p.name)?;
            let location = if p.path.is_none() && p.line.is_none() && p.col.is_none() {
                open.location().cloned().ok_or_else(no_document)?
            } else {
                let document = match &p.path {
                    Some(path) => load(open, threshold, path)?,
                    None => open.current().cloned().ok_or_else(no_document)?,
                };
                let pos = position(&document.text, None, p.line, p.col)?.unwrap_or(START);
                Location::new(document.path.clone(), pos)
            };
            open.marks_mut()
                .set(name, location)
                .map_err(|e| invalid_name(&e.0.to_string()))?;
            Ok::<Empty, Error>(Empty {})
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "mark.get",
            Layer::Session,
            Stability::Unstable,
            "Returns the location of the mark `name`; `'` is the position \
             before the last jump. When a file that changed while it was \
             closed is opened again, the marks in it are kept within its \
             text: a line past the end becomes the last line. A mark in a \
             directory stays as it was set, also when a filter or a \
             collapsed folder leaves the listing without that line. A name \
             that is not set: error 1001, `mark.not_set`.",
        ),
        |open: &mut Open, p: NameParams| find(open, &p.name),
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "mark.list",
            Layer::Session,
            Stability::Unstable,
            "Lists the marks: every global mark, then the local marks of \
             the current document, each as `name` and `location`, the one \
             `mark.get` gives. Local marks of other documents are not \
             listed.",
        ),
        |open: &mut Open, _: NoParams| {
            let current = open.current().map(|d| d.path.as_str());
            Ok::<MarkList, Error>(MarkList {
                marks: open
                    .marks()
                    .list(current)
                    .into_iter()
                    .map(|(name, location)| MarkEntry {
                        name: name.to_string(),
                        location: location.clone(),
                    })
                    .collect(),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "mark.delete",
            Layer::Session,
            Stability::Unstable,
            "Removes the mark `name`. A name that is not set: error 1001, \
             `mark.not_set`. Returns an empty object.",
        ),
        |open: &mut Open, p: NameParams| {
            let name = name_of(&p.name)?;
            let current = open.current().map(|d| d.path.clone());
            if open.marks_mut().delete(name, current.as_deref()) {
                Ok(Empty {})
            } else {
                Err(not_set(&p.name))
            }
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "mark.jump",
            Layer::Session,
            Stability::Unstable,
            "Jumps to the mark `name`, as `nav.goto` does: opens its \
             document if it is not open (standard input or a pipe as \
             `doc.open` opens it), moves to its position and records \
             the jump in the history. In a file that changed while it was \
             closed that is the mark's line and column, or the start of the \
             line when it no longer has the column, the last line when the \
             file is shorter. `'` jumps to the position before the \
             last jump, and the position left becomes the new `'`. A name \
             that is not set: error 1001, `mark.not_set`; a mark whose file \
             is gone: error 1001, `mark.target_missing`. Returns the \
             location.",
        ),
        |context: &mut Context<'_, Open>, p: NameParams| {
            let threshold = long_line_threshold(context);
            let open = context.state_mut();
            let mark = find(open, &p.name)?;
            let closed = open.get(&mark.path).is_none();
            if closed && mark.path != STDIN && std::path::Path::new(&mark.path).is_dir() {
                let document = super::dir::reopen(open, &mark.path)?;
                let pos = pathlamp_nav::line_start(&document, mark.pos.line);
                return Ok(open.jump(document, pos).clone());
            }
            let document = load_noted(open, threshold, &mark.path).map_err(|e| {
                if matches!(e.kind(), "doc.not_found" | "doc.not_open") {
                    Error::not_found(
                        "mark.target_missing",
                        format!("the file of mark `{}` is gone: {}", p.name, mark.path),
                    )
                } else {
                    e
                }
            })?;
            let pos = place_in(&document, mark.pos);
            Ok::<Location, Error>(open.jump(document, pos).clone())
        },
    )
}

/// The mark `name`, or `1001 mark.not_set`.
fn find(open: &Open, name: &str) -> Result<Location, Error> {
    let current = open.current().map(|d| d.path.as_str());
    open.marks()
        .get(name_of(name)?, current)
        .cloned()
        .ok_or_else(|| not_set(name))
}

/// A name to read or delete: a letter or `'`.
fn name_of(name: &str) -> Result<char, Error> {
    let mut chars = name.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) if c.is_ascii_alphabetic() || c == PREVIOUS => Ok(c),
        _ => Err(invalid_name(name)),
    }
}

/// A name to set: a letter.
fn letter(name: &str) -> Result<char, Error> {
    name_of(name).and_then(|c| {
        if c == PREVIOUS {
            Err(invalid_name(name))
        } else {
            Ok(c)
        }
    })
}

fn invalid_name(name: &str) -> Error {
    Error::invalid_params(
        "mark.invalid_name",
        format!("`{name}` is not a mark name: use one letter (`'` can only be read)"),
    )
}

fn not_set(name: &str) -> Error {
    Error::not_found("mark.not_set", format!("mark `{name}` is not set"))
}

fn no_document() -> Error {
    Error::not_found("nav.no_document", "no document is open")
}
