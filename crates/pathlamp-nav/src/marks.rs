//! Marks: named locations, as in vi. A lower-case letter is local to
//! the document it was set in; an upper-case letter is global; `'` is
//! the position before the last jump, set only by jumps.

use std::collections::BTreeMap;

use pathlamp_model::Location;

/// The name of the previous-position mark.
pub const PREVIOUS: char = '\'';

/// A name that is neither a letter (`a`-`z`, `A`-`Z`) nor, for reading,
/// `'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidName(pub char);

/// The session's marks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Marks {
    /// Keyed by the document's path and the letter.
    local: BTreeMap<(String, char), Location>,
    global: BTreeMap<char, Location>,
    previous: Option<Location>,
}

impl Marks {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets `name` to `location`: a lower-case name for the document at
    /// `location.path`, an upper-case name globally. `'` is not
    /// settable here (see [`set_previous`](Marks::set_previous)).
    pub fn set(&mut self, name: char, location: Location) -> Result<(), InvalidName> {
        if name.is_ascii_lowercase() {
            self.local.insert((location.path.clone(), name), location);
        } else if name.is_ascii_uppercase() {
            self.global.insert(name, location);
        } else {
            return Err(InvalidName(name));
        }
        Ok(())
    }

    /// The location a jump was made from; what `'` reads.
    pub fn set_previous(&mut self, location: Location) {
        self.previous = Some(location);
    }

    /// Every mark in the document at `path`, `'` included.
    pub fn in_path<'a>(&'a self, path: &'a str) -> impl Iterator<Item = &'a Location> {
        self.local
            .values()
            .chain(self.global.values())
            .chain(self.previous.as_ref())
            .filter(move |location| location.path == path)
    }

    /// Replaces every mark in the document at `path`, `'` included, by
    /// what `f` makes of it, as a reload re-anchors them.
    pub fn map_path(&mut self, path: &str, mut f: impl FnMut(&Location) -> Location) {
        let marks = self
            .local
            .values_mut()
            .chain(self.global.values_mut())
            .chain(self.previous.as_mut());
        for location in marks.filter(|l| l.path == path) {
            *location = f(location);
        }
    }

    /// The mark `name`, a lower-case one as seen from the document at
    /// `current`.
    pub fn get(&self, name: char, current: Option<&str>) -> Option<&Location> {
        if name == PREVIOUS {
            self.previous.as_ref()
        } else if name.is_ascii_uppercase() {
            self.global.get(&name)
        } else {
            self.local.get(&(current?.to_owned(), name))
        }
    }

    /// Removes the mark `name` as [`get`](Marks::get) sees it; false
    /// when it is not set.
    pub fn delete(&mut self, name: char, current: Option<&str>) -> bool {
        if name == PREVIOUS {
            self.previous.take().is_some()
        } else if name.is_ascii_uppercase() {
            self.global.remove(&name).is_some()
        } else {
            current.is_some_and(|path| self.local.remove(&(path.to_owned(), name)).is_some())
        }
    }

    /// Every global mark, then the local marks of the document at
    /// `current`, each group in name order. `'` is not listed.
    pub fn list(&self, current: Option<&str>) -> Vec<(char, &Location)> {
        let mut marks: Vec<_> = self.global.iter().map(|(n, l)| (*n, l)).collect();
        if let Some(current) = current {
            marks.extend(
                self.local
                    .iter()
                    .filter(|((path, _), _)| path == current)
                    .map(|((_, n), l)| (*n, l)),
            );
        }
        marks
    }
}
