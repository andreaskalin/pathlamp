//! Key profiles as TOML data: a loader that takes text, and the shipped
//! files embedded in the binary.
//!
//! A file has one array per context, named after it; each row is
//! `[keys, command]`, and an optional `give_way` table lists keys per
//! context (see `profiles/base.toml` for the schema comment).
//! The loader returns the [`Layer`] and the raw rows, because a layer is
//! a map and drops a duplicate silently while the lint must see it.

use std::fmt;

use crate::{BindError, Context, Key, KeyParseError, Layer, parse};

/// One row of a profile file, as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawEntry {
    pub context: Context,
    /// The key sequence as written in the file.
    pub notation: String,
    pub keys: Vec<Key>,
    pub command: String,
}

/// A loaded file: the layer it builds and its rows, in the order of the
/// file (a context's rows are together, since a TOML key appears once);
/// when a sequence appears twice in a context, the later row
/// is the one in `layer`.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub layer: Layer,
    pub entries: Vec<RawEntry>,
}

/// Why a file did not load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadErrorKind {
    /// The text is not valid TOML.
    Syntax(String),
    /// A top-level key is not a context name.
    UnknownContext,
    /// A context is not an array of `[keys, command]` rows.
    NotRows,
    /// A row is not two strings.
    BadRow,
    /// `give_way` is not key contexts, each with an array of single keys.
    BadGiveWay,
    /// The key sequence has no keys.
    EmptySequence,
    /// A key of the sequence does not parse.
    BadKey(KeyParseError),
}

/// A load failure, naming the file, the context and the row (counted
/// from 1 within the context) where known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    pub file: String,
    pub context: Option<String>,
    pub row: Option<usize>,
    pub kind: LoadErrorKind,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if let Some(context) = &self.context {
            write!(f, ", context `{context}`")?;
        }
        if let Some(row) = self.row {
            write!(f, ", row {row}")?;
        }
        f.write_str(": ")?;
        match &self.kind {
            LoadErrorKind::Syntax(e) => write!(f, "invalid TOML: {e}"),
            LoadErrorKind::UnknownContext => f.write_str("unknown context"),
            LoadErrorKind::NotRows => f.write_str("expected an array of [keys, command] rows"),
            LoadErrorKind::BadRow => f.write_str("expected [keys, command], two strings"),
            LoadErrorKind::BadGiveWay => {
                f.write_str("expected key contexts, each with an array of single keys")
            }
            LoadErrorKind::EmptySequence => f.write_str("empty key sequence"),
            LoadErrorKind::BadKey(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// The top-level key that is no context: per context, the keys whose
/// binding alone gives way to a sequence of the `user` layer.
const GIVE_WAY: &str = "give_way";

fn load_give_way(layer: &mut Layer, value: &toml::Value) -> Option<()> {
    for (name, keys) in value.as_table()? {
        let context = name.parse::<Context>().ok()?;
        for key in keys.as_array()? {
            layer.let_give_way(context, parse(key.as_str()?).ok()?);
        }
    }
    Some(())
}

/// Parses profile file `text`. `file` names it in errors.
pub fn load(file: &str, text: &str) -> Result<Loaded, LoadError> {
    let error = |context: Option<&str>, row: Option<usize>, kind| LoadError {
        file: file.to_string(),
        context: context.map(str::to_string),
        row,
        kind,
    };
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| error(None, None, LoadErrorKind::Syntax(e.to_string())))?;
    let mut layer = Layer::new();
    let mut entries = Vec::new();
    for (name, value) in &table {
        if name == GIVE_WAY {
            load_give_way(&mut layer, value)
                .ok_or_else(|| error(Some(name), None, LoadErrorKind::BadGiveWay))?;
            continue;
        }
        let Ok(context) = name.parse::<Context>() else {
            return Err(error(Some(name), None, LoadErrorKind::UnknownContext));
        };
        let toml::Value::Array(rows) = value else {
            return Err(error(Some(name), None, LoadErrorKind::NotRows));
        };
        for (i, row) in rows.iter().enumerate() {
            let at = |kind| error(Some(name), Some(i + 1), kind);
            let [toml::Value::String(notation), toml::Value::String(command)] =
                row.as_array().map_or(&[][..], Vec::as_slice)
            else {
                return Err(at(LoadErrorKind::BadRow));
            };
            let keys = notation
                .split_whitespace()
                .map(|k| parse(k).map_err(|e| at(LoadErrorKind::BadKey(e))))
                .collect::<Result<Vec<_>, _>>()?;
            layer
                .bind(context, &keys, command.as_str())
                .map_err(|BindError::EmptySequence| at(LoadErrorKind::EmptySequence))?;
            entries.push(RawEntry {
                context,
                notation: notation.clone(),
                keys,
                command: command.clone(),
            });
        }
    }
    Ok(Loaded { layer, entries })
}

/// The profile active at the start of a session.
pub const DEFAULT_PROFILE: &str = "vi";

/// The shipped profile names.
pub const PROFILE_NAMES: [&str; 3] = ["vi", "emacs", "less"];

const BASE: (&str, &str) = ("base.toml", include_str!("../profiles/base.toml"));
const PROFILES: [(&str, &str); 3] = [
    ("vi.toml", include_str!("../profiles/vi.toml")),
    ("emacs.toml", include_str!("../profiles/emacs.toml")),
    ("less.toml", include_str!("../profiles/less.toml")),
];

/// Every shipped file as `(file name, text)`: the base layer first,
/// then the profiles in [`PROFILE_NAMES`] order.
pub fn shipped_files() -> Vec<(&'static str, &'static str)> {
    std::iter::once(BASE).chain(PROFILES).collect()
}

fn load_shipped((file, text): (&str, &str)) -> Loaded {
    load(file, text).unwrap_or_else(|e| panic!("shipped profile data is invalid: {e}"))
}

/// The base layer, loaded from the shipped data.
pub fn base() -> Loaded {
    load_shipped(BASE)
}

/// The shipped profile called `name`, or `None` for another name.
pub fn profile(name: &str) -> Option<Loaded> {
    let i = PROFILE_NAMES.iter().position(|n| *n == name)?;
    Some(load_shipped(PROFILES[i]))
}
