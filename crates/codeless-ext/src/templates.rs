//! Instruction templates: named texts with the selection, path, line
//! and language filled in.

use crate::Issue;

/// What a template is filled with. Taken as values: the caller reads
/// them from the selection and the document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fill {
    pub selection: String,
    pub path: String,
    pub line: usize,
    pub language: Option<String>,
}

/// A rendered template.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rendered {
    pub text: String,
    pub unknown: Vec<String>,
}

/// The named templates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Templates {}

impl Templates {
    pub fn shipped() -> Self {
        todo!()
    }
    pub fn replace(&mut self, _name: &str, _text: &str) {
        todo!()
    }
    pub fn get(&self, _name: &str) -> Option<&str> {
        todo!()
    }
    pub fn names(&self) -> Vec<&str> {
        todo!()
    }
    pub fn apply(&mut self, _file: &str) -> Vec<Issue> {
        todo!()
    }
}

pub fn render(_text: &str, _fill: &Fill) -> Rendered {
    todo!()
}
