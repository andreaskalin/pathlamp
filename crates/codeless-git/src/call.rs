//! The argument list of each git call, as data.

/// One git call: the arguments after `git` and the options every call
/// gets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCall {
    pub args: Vec<String>,
}

/// The call that shows the commit, or any object, `id`.
pub fn show_call(_id: &str) -> GitCall {
    todo!("commit-show")
}
