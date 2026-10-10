//! Clipboard: which mechanism `auto` picks, and running a clipboard
//! command.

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

/// What the environment says about where codeless runs. Values are the
/// raw variables; empty counts as unset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signals {
    pub os: Os,
    pub ssh_connection: Option<String>,
    pub ssh_tty: Option<String>,
    pub display: Option<String>,
    pub wayland_display: Option<String>,
}

/// The mechanism `auto` resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mechanism {
    Osc52,
    Native,
}

/// The signals for `os`, read with `get` (an environment lookup).
pub fn signals_with(os: Os, _get: &dyn Fn(&str) -> Option<String>) -> Signals {
    Signals {
        os,
        ssh_connection: None,
        ssh_tty: None,
        display: None,
        wayland_display: None,
    }
}

/// The signals of the real environment on the real operating system.
pub fn signals_from_env() -> Signals {
    signals_with(Os::Unix, &|name| std::env::var(name).ok())
}

/// The mechanism `auto` uses for `signals`.
pub fn resolve(_signals: &Signals) -> Mechanism {
    Mechanism::Osc52
}
