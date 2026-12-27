//! How `auto` picks a clipboard mechanism: a table of environments.

use pathlamp_platform::clipboard::{
    Mechanism, Os, Signals, native_reaches_reader, resolve, signals_with,
};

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
        zellij: get("ZELLIJ"),
        tmux: get("TMUX"),
        sty: get("STY"),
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
                zellij: None,
                tmux: None,
                sty: None,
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

// Inside a multiplexer (P51).

const ZELLIJ: (&str, &str) = ("ZELLIJ", "0");
const TMUX: (&str, &str) = ("TMUX", "/nonexistent/tmux-1000/default,1,0");
const STY: (&str, &str) = ("STY", "1234.pts-0.host");
const DISPLAY: (&str, &str) = ("DISPLAY", ":0");

#[test]
fn plain_local_with_a_display_is_native_and_ssh_tty_or_et_is_osc52() {
    assert_eq!(resolve(&signals(Os::Unix, &[DISPLAY])), Mechanism::Native);
    let tty = signals(Os::Unix, &[("SSH_TTY", "/dev/pts/3"), DISPLAY]);
    assert_eq!(resolve(&tty), Mechanism::Osc52);
    assert_eq!(resolve(&signals(Os::Unix, &[])), Mechanism::Osc52);
}

#[test]
fn a_multiplexer_with_a_display_copies_both_ways_whichever_multiplexer() {
    for mux in [ZELLIJ, TMUX, STY] {
        let local = signals(Os::Unix, &[mux, DISPLAY]);
        assert_eq!(resolve(&local), Mechanism::Osc52Native, "{mux:?}");
        let wayland = signals(Os::Unix, &[mux, ("WAYLAND_DISPLAY", "wayland-0")]);
        assert_eq!(resolve(&wayland), Mechanism::Osc52Native, "{mux:?}");
    }
}

#[test]
fn a_multiplexer_with_ssh_variables_and_a_display_still_copies_both_ways() {
    for mux in [ZELLIJ, TMUX, STY] {
        let s = signals(Os::Unix, &[mux, SSH, DISPLAY]);
        assert_eq!(resolve(&s), Mechanism::Osc52Native, "{mux:?}");
    }
}

#[test]
fn a_multiplexer_with_no_display_on_a_unix_is_osc52_alone() {
    for mux in [ZELLIJ, TMUX, STY] {
        assert_eq!(resolve(&signals(Os::Unix, &[mux])), Mechanism::Osc52);
        assert_eq!(resolve(&signals(Os::Unix, &[mux, SSH])), Mechanism::Osc52);
    }
}

#[test]
fn macos_and_windows_in_a_multiplexer_copy_both_ways_with_no_display() {
    for os in [Os::MacOs, Os::Windows] {
        for mux in [ZELLIJ, TMUX, STY] {
            assert_eq!(
                resolve(&signals(os, &[mux])),
                Mechanism::Osc52Native,
                "{os:?} {mux:?}"
            );
        }
        assert_eq!(resolve(&signals(os, &[])), Mechanism::Native, "{os:?}");
    }
}

#[test]
fn every_variable_set_to_the_empty_string_is_the_plain_local_row() {
    let empty = |os, display: &'static str| {
        signals(
            os,
            &[
                ("SSH_CONNECTION", ""),
                ("SSH_TTY", ""),
                ("DISPLAY", display),
                ("WAYLAND_DISPLAY", ""),
                ("ZELLIJ", ""),
                ("TMUX", ""),
                ("STY", ""),
            ],
        )
    };
    assert_eq!(resolve(&empty(Os::Unix, "")), Mechanism::Osc52);
    assert_eq!(resolve(&empty(Os::Unix, ":0")), Mechanism::Native);
    assert_eq!(resolve(&empty(Os::MacOs, "")), Mechanism::Native);
}

#[test]
fn the_multiplexer_variables_are_read_and_empty_ones_are_unset() {
    let env = [("ZELLIJ", "0"), ("TMUX", ""), ("STY", "1.pts-0.h")];
    let get = |name: &str| {
        env.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| (*v).to_owned())
    };
    let s = signals_with(Os::Unix, &get);
    assert_eq!(s.zellij.as_deref(), Some("0"));
    assert_eq!(s.tmux, None);
    assert_eq!(s.sty.as_deref(), Some("1.pts-0.h"));
}

// Whose clipboard a native program writes.

/// What is set, and whether the reader is reached on a Unix, on macOS and
/// on Windows.
type Reached<'a> = (&'a [(&'a str, &'a str)], [bool; 3]);

#[test]
fn a_native_copy_reaches_the_reader_by_system_ssh_and_display() {
    let ssh_tty = ("SSH_TTY", "/dev/pts/3");
    let wayland = ("WAYLAND_DISPLAY", "wayland-0");
    // Over ssh a display is a forwarded one, which only a Unix copies by.
    let table: [Reached<'_>; 10] = [
        (&[], [false, true, true]),
        (&[DISPLAY], [true, true, true]),
        (&[wayland], [true, true, true]),
        (&[SSH], [false, false, false]),
        (&[ssh_tty], [false, false, false]),
        (&[SSH, DISPLAY], [true, false, false]),
        (&[SSH, wayland], [true, false, false]),
        (&[ssh_tty, DISPLAY], [true, false, false]),
        (&[ssh_tty, wayland], [true, false, false]),
        // Empty is unset.
        (
            &[("SSH_CONNECTION", ""), ("SSH_TTY", ""), ("DISPLAY", "")],
            [false, true, true],
        ),
    ];
    for (vars, expected) in table {
        let reached =
            [Os::Unix, Os::MacOs, Os::Windows].map(|os| native_reaches_reader(&signals(os, vars)));
        assert_eq!(reached, expected, "{vars:?}");
    }
}

mod property {
    use super::*;
    use pathlamp_platform::clipboard::Os;
    use proptest::prelude::*;

    fn variable() -> impl Strategy<Value = Option<String>> {
        prop_oneof![
            Just(None),
            Just(Some(String::new())),
            "[a-z0-9:./ ]{1,12}".prop_map(Some),
        ]
    }

    fn os() -> impl Strategy<Value = Os> {
        prop_oneof![Just(Os::Unix), Just(Os::MacOs), Just(Os::Windows)]
    }

    fn signals_strategy() -> impl Strategy<Value = Signals> {
        (
            os(),
            [variable(), variable(), variable(), variable()],
            [variable(), variable(), variable()],
        )
            .prop_map(
                |(os, [conn, tty, display, wayland], [zellij, tmux, sty])| Signals {
                    os,
                    ssh_connection: conn,
                    ssh_tty: tty,
                    display,
                    wayland_display: wayland,
                    zellij,
                    tmux,
                    sty,
                },
            )
    }

    fn set(value: &Option<String>) -> bool {
        value.as_deref().is_some_and(|v| !v.is_empty())
    }

    proptest! {
        #[test]
        fn auto_follows_the_rule_and_a_multiplexer_always_includes_osc52(
            s in signals_strategy()
        ) {
            let mux = set(&s.zellij) || set(&s.tmux) || set(&s.sty);
            let display = set(&s.display) || set(&s.wayland_display);
            let ssh = set(&s.ssh_connection) || set(&s.ssh_tty);
            let local_native = display || s.os != Os::Unix;
            let expected = if mux {
                if local_native { Mechanism::Osc52Native } else { Mechanism::Osc52 }
            } else if ssh || (s.os == Os::Unix && !display) {
                Mechanism::Osc52
            } else {
                Mechanism::Native
            };
            prop_assert_eq!(resolve(&s), expected);
            if mux {
                prop_assert!(matches!(
                    resolve(&s),
                    Mechanism::Osc52 | Mechanism::Osc52Native
                ));
            }
        }
    }
}
