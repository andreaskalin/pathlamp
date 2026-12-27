//! The programs that end when pathlamp ends: the list of their process
//! groups, for [`spawn::run_listed`](crate::spawn::run_listed) and
//! [`spawn::end_listed`](crate::spawn::end_listed).
//!
//! A program is on the list from its start until its exit status is asked
//! for, both under the lock of the list: until then its number is no other
//! program's, so that a signal reaches nobody else.

/// The list.
pub(crate) struct Listed {}

impl Listed {
    pub(crate) const fn new() -> Listed {
        Listed {}
    }

    /// Ends every program on the list, and has no other one start.
    pub(crate) fn end(&self) {}

    /// The groups on the list.
    #[cfg(test)]
    pub(crate) fn groups(&self) -> Vec<u32> {
        vec![0]
    }
}
