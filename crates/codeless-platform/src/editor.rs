//! The editors the platform falls back on when the reader has named none
//! (P84).

use crate::os::Os;

/// The default editors on this operating system, in the order to try.
pub fn default_editors() -> Vec<&'static str> {
    default_editors_for(crate::os::current_os())
}

/// [`default_editors`] on `os`.
pub fn default_editors_for(os: Os) -> Vec<&'static str> {
    match os {
        Os::Windows => vec!["notepad"],
        Os::Unix | Os::MacOs => vec!["editor", "vi"],
    }
}
