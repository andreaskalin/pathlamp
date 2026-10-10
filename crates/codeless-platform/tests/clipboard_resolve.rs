//! How `auto` picks a clipboard mechanism: a table of environments.

use codeless_platform::clipboard::{Mechanism, Os, Signals, resolve, signals_with};

fn signals(os: Os, vars: &[(&str, &str)]) -> Signals {
    let get = |name: &str| {
        vars.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| (*v).to_owned())
    };
    Signals {
        os,
        ssh_connection: get("SSH_CONNECTION"),
        ssh_tty: get("SSH_TTY"),
        display: get("DISPLAY"),
        wayland_display: get("WAYLAND_DISPLAY"),
    }
}

const SSH: (&str, &str) = ("SSH_CONNECTION", "10.0.0.1 5000 10.0.0.2 22");

#[test]
fn ssh_connection_means_remote_on_every_os() {
    for os in [Os::Unix, Os::MacOs, Os::Windows] {
        assert_eq!(resolve(&signals(os, &[SSH])), Mechanism::Osc52, "{os:?}");
    }
}

#[test]
fn ssh_tty_means_remote_on_every_os() {
    for os in [Os::Unix, Os::MacOs, Os::Windows] {
        let s = signals(os, &[("SSH_TTY", "/dev/pts/3")]);
        assert_eq!(resolve(&s), Mechanism::Osc52, "{os:?}");
    }
}

#[test]
fn ssh_wins_over_a_display_forwarded_with_x11() {
    let s = signals(Os::Unix, &[SSH, ("DISPLAY", "localhost:10.0")]);
    assert_eq!(resolve(&s), Mechanism::Osc52);
}

#[test]
fn a_local_unix_session_with_a_display_is_native() {
    assert_eq!(
        resolve(&signals(Os::Unix, &[("DISPLAY", ":0")])),
        Mechanism::Native
    );
    assert_eq!(
        resolve(&signals(Os::Unix, &[("WAYLAND_DISPLAY", "wayland-0")])),
        Mechanism::Native
    );
}

#[test]
fn a_unix_session_with_no_display_and_no_ssh_is_remote() {
    // Eternal Terminal, mosh without SSH_CONNECTION, a bare console.
    assert_eq!(resolve(&signals(Os::Unix, &[])), Mechanism::Osc52);
}

#[test]
fn empty_variables_count_as_unset() {
    let s = signals(
        Os::Unix,
        &[("SSH_CONNECTION", ""), ("SSH_TTY", ""), ("DISPLAY", "")],
    );
    assert_eq!(resolve(&s), Mechanism::Osc52);
    let s = signals(Os::Unix, &[("SSH_TTY", ""), ("DISPLAY", ":0")]);
    assert_eq!(resolve(&s), Mechanism::Native);
}

#[test]
fn macos_and_windows_without_a_display_are_local() {
    assert_eq!(resolve(&signals(Os::MacOs, &[])), Mechanism::Native);
    assert_eq!(resolve(&signals(Os::Windows, &[])), Mechanism::Native);
}

#[test]
fn eternal_terminal_as_the_research_documents_it_is_detected_by_the_missing_display() {
    // Research section 0: et forwards TERM and configured variables, and
    // sets no SSH_CONNECTION or SSH_TTY that anyone has verified [U].
    // This records what `auto` does with exactly that environment: it is
    // remote, because there is no DISPLAY. If et turns out to set
    // SSH_CONNECTION as ssh does, the result is the same. If a user
    // forwards DISPLAY through et, auto would say native: UNVERIFIED on a
    // real et session.
    let et = signals(Os::Unix, &[("TERM", "xterm-256color")]);
    assert_eq!(resolve(&et), Mechanism::Osc52);
}

#[test]
fn every_combination_of_signals_resolves_by_the_rule() {
    let some = |on: bool| on.then(|| "x".to_owned());
    for os in [Os::Unix, Os::MacOs, Os::Windows] {
        for bits in 0..16u8 {
            let s = Signals {
                os,
                ssh_connection: some(bits & 1 != 0),
                ssh_tty: some(bits & 2 != 0),
                display: some(bits & 4 != 0),
                wayland_display: some(bits & 8 != 0),
            };
            let ssh = bits & 3 != 0;
            let display = bits & 12 != 0;
            let expected = if ssh || (os == Os::Unix && !display) {
                Mechanism::Osc52
            } else {
                Mechanism::Native
            };
            assert_eq!(resolve(&s), expected, "{os:?} {bits:04b}");
        }
    }
}

#[test]
fn signals_are_read_from_the_four_variables_and_empty_ones_are_unset() {
    let env = [
        ("SSH_CONNECTION", "a b c d"),
        ("SSH_TTY", ""),
        ("DISPLAY", ":0"),
        ("WAYLAND_DISPLAY", "wayland-1"),
        ("OTHER", "ignored"),
    ];
    let get = |name: &str| {
        env.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| (*v).to_owned())
    };
    let s = signals_with(Os::MacOs, &get);
    assert_eq!(s.os, Os::MacOs);
    assert_eq!(s.ssh_connection.as_deref(), Some("a b c d"));
    assert_eq!(s.ssh_tty, None);
    assert_eq!(s.display.as_deref(), Some(":0"));
    assert_eq!(s.wayland_display.as_deref(), Some("wayland-1"));
}
