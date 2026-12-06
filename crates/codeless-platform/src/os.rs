//! The operating system family this build runs on.

/// The operating system family, as far as the clipboard cares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux and the other Unixes, where a graphical session sets
    /// `DISPLAY` or `WAYLAND_DISPLAY`.
    Unix,
    /// macOS: `pbcopy` works with no `DISPLAY`.
    MacOs,
    /// Windows: `clip.exe` works with no `DISPLAY`.
    Windows,
}

/// The operating system this build runs on.
pub fn current_os() -> Os {
    if cfg!(target_os = "macos") {
        Os::MacOs
    } else if cfg!(windows) {
        Os::Windows
    } else {
        Os::Unix
    }
}
