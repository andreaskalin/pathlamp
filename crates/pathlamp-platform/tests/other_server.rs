//! Whether a path is on another server than a base: what Windows would
//! contact, and may send a hash of the user's password to, when a program
//! only looks whether the path is there. The rule is text, so it is tested
//! on every system; that no path is let through on which Windows itself
//! finds another server is tested on the Windows CI job.
//!
//! Nothing here looks at a path.

use std::path::Path;

use pathlamp_platform::os::Os;
use pathlamp_platform::paths::other_server_on;
use proptest::prelude::*;

/// Bases on no server, or on another one than `evil`.
const ELSEWHERE: [&str; 6] = [
    r"C:\docs",
    r"\\?\C:\docs",
    r"\\corp\docs",
    r"\\?\UNC\corp\docs",
    "//corp/docs",
    "",
];

fn is_other(path: &str, base: &str) -> bool {
    other_server_on(Os::Windows, Path::new(path), Path::new(base))
}

#[track_caller]
fn assert_other(paths: &[&str]) {
    for path in paths {
        for base in ELSEWHERE {
            assert!(is_other(path, base), "{path} is let through from {base:?}");
        }
    }
}

#[track_caller]
fn assert_not_other(paths: &[&str], base: &str) {
    for path in paths {
        assert!(!is_other(path, base), "{path} is stopped from {base:?}");
    }
}

// Another server.

#[test]
fn a_share_of_another_server_is() {
    assert_other(&[
        r"\\evil\share\x.md",
        "//evil/share/x.md",
        r"\\EVIL\Share\X.MD",
        r"\\127.0.0.1\share\x.md",
        r"\\fe80--1.ipv6-literal.net\share\x.md",
    ]);
}

#[test]
fn a_server_with_a_port_or_ssl_is() {
    assert_other(&[
        r"\\evil@SSL@443\share\x.md",
        r"\\evil@8080\share\x.md",
        "//evil@ssl/share/x.md",
        // `corp` by another way is another server.
        r"\\corp@SSL\docs\x.md",
        r"\\corp@80\docs\x.md",
        r"\\corp.example.org\docs\x.md",
        r"\\corp.\docs\x.md",
        r"\\corporation\docs\x.md",
    ]);
}

#[test]
fn mixed_slashes_and_mixed_case_do_not_hide_it() {
    assert_other(&[
        r"\/evil/share\x.md",
        r"/\evil\share\x.md",
        r"\\evil/share/x.md",
        r"//?\UNC/evil\share\x.md",
        r"\\?/unc/evil/share/x.md",
        r"/\.\uNc\evil\share\x.md",
        r"\\?\Unc\evil\share\x.md",
        r"\\.\globalroot/Device\Mup\evil\share\x.md",
        r"//./PIPE/x",
    ]);
}

#[test]
fn a_server_in_the_extended_and_the_device_form_is() {
    assert_other(&[
        r"\\?\UNC\evil\share\x.md",
        r"\\.\UNC\evil\share\x.md",
        "//?/UNC/evil/share/x.md",
        "//./UNC/evil/share/x.md",
        r"\\.\\UNC\evil\share\x.md",
    ]);
}

#[test]
fn a_device_path_that_is_no_drive_is() {
    assert_other(&[
        r"\\?\GLOBALROOT\Device\Mup\evil\share\x.md",
        r"\\.\GLOBALROOT\Device\Mup\evil\share\x.md",
        r"\\?\GLOBALROOT\??\UNC\evil\share\x.md",
        r"\\.\pipe\x",
        r"\\?\pipe\x",
        r"\\.\Mup\evil\share\x.md",
        r"\\?\Volume{12345678-0000-0000-0000-000000000000}\x.md",
    ]);
}

/// Windows applies `..` to a path that begins with `\\.\` (and with `//?/`,
/// which it reads the same) down to that prefix: the drive is a name like
/// any other there, so these are `\\.\UNC\evil\share\x.md`.
#[test]
fn a_device_path_that_leaves_its_drive_or_server_with_dots_is() {
    assert_other(&[
        r"\\.\C:\..\UNC\evil\share\x.md",
        "//./C:/../UNC/evil/share/x.md",
        "//?/C:/../UNC/evil/share/x.md",
        r"\\.\C:\a\..\..\UNC\evil\share\x.md",
        r"\\.\UNC\corp\..\evil\share\x.md",
        "//?/UNC/corp/../evil/share/x.md",
    ]);
}

/// The NT form, which Windows takes as it takes `\\?\`.
#[test]
fn the_nt_form_of_a_server_is() {
    assert_other(&[
        r"\??\UNC\evil\share\x.md",
        r"\??\unc\evil\share\x.md",
        r"\??\GLOBALROOT\Device\Mup\evil\share\x.md",
    ]);
}

#[test]
fn a_server_with_no_share_is() {
    assert_other(&[
        r"\\evil",
        "//evil",
        r"\\evil\",
        "//evil/",
        r"\\?\UNC\evil",
        r"\\.\UNC\evil\",
    ]);
}

/// Two separators and no name after them: Windows still reads a server.
#[test]
fn more_than_two_separators_are() {
    assert_other(&[
        "///x",
        r"\\\x",
        "///evil/share/x.md",
        r"\\\\evil\share\x.md",
    ]);
}

// Not another server.

#[test]
fn a_path_on_this_machine_is_not() {
    let local = [
        "",
        "x.md",
        "docs/x.md",
        r"..\x.md",
        "../../../x.md",
        "/x",
        r"\x",
        "/evil/share/x.md",
        r"\evil\share\x.md",
        "C:x",
        r"C:\x.md",
        "c:/x.md",
        r"D:\evil\share\x.md",
        r"C:\\evil\share\x.md",
        "docs//evil/share/x.md",
        r"\\?\C:\x.md",
        r"\\?\d:\x.md",
        r"\\.\C:\x.md",
        "//?/C:/x.md",
        "//./c:/x.md",
        "con",
        "aux.md",
        "x.md:stream",
        "evil@SSL/share/x.md",
        "?/UNC/evil",
        "UNC/evil/share/x.md",
    ];
    for base in ELSEWHERE {
        assert_not_other(&local, base);
    }
}

#[test]
fn a_share_of_the_bases_own_server_is_not() {
    let own = [
        r"\\corp\docs\x.md",
        r"\\corp\other\x.md",
        r"\\CORP\Docs\x.md",
        "//corp/docs/x.md",
        r"\\corp",
        r"\\?\UNC\corp\docs\x.md",
        r"\\?\unc\Corp\docs\x.md",
        r"\\.\UNC\corp\docs\x.md",
    ];
    for base in [
        r"\\corp\docs",
        r"\\Corp\docs",
        r"\\corp\docs\",
        r"\\corp\docs\sub",
        r"\\?\UNC\corp\docs",
        r"\\?\UNC\CORP\docs",
        "//corp/docs",
    ] {
        assert_not_other(&own, base);
    }
    // It is the server of the base that counts, not of any base.
    assert!(is_other(r"\\corp\docs\x.md", r"C:\docs"));
    assert!(is_other(r"\\corp\docs\x.md", r"\\?\UNC\other\docs"));
    assert!(is_other(r"\\corp\docs\x.md", r"C:\corp\docs"));
}

#[test]
fn off_windows_no_path_is() {
    for os in [Os::Unix, Os::MacOs] {
        for path in [
            r"\\evil\share\x.md",
            "//evil/share/x.md",
            "/net/evil/share/x.md",
            r"\\?\UNC\evil\share\x.md",
            r"\\.\pipe\x",
            r"\??\UNC\evil\share\x.md",
            "///x",
            "x.md",
        ] {
            for base in ["/home/me", "//corp/docs", r"\\corp\docs", ""] {
                let other = other_server_on(os, Path::new(path), Path::new(base));
                assert!(!other, "{path} from {base:?} on {os:?}");
            }
        }
    }
}

// Properties.

/// `text` with each letter's case and each separator's direction as
/// `flips` says.
fn disguised(text: &str, flips: &[bool]) -> String {
    text.chars()
        .zip(flips.iter().cycle())
        .map(|(c, &flip)| match c {
            '\\' if flip => '/',
            c if flip => c.to_ascii_uppercase(),
            c => c,
        })
        .collect()
}

fn flips() -> impl Strategy<Value = Vec<bool>> {
    proptest::collection::vec(any::<bool>(), 1..40)
}

const FORMS: [&str; 3] = [r"\\", r"\\?\unc\", r"\\.\unc\"];

proptest! {
    #[test]
    fn a_named_server_is_other_unless_it_is_the_bases(
        server in "[a-z0-9][a-z0-9.-]{0,8}(@ssl)?(@[1-9][0-9]{0,3})?",
        form in proptest::sample::select(&FORMS[..]),
        rest in r"(\\[a-z0-9 ]{1,6}){0,4}",
        flips in flips(),
        base in proptest::sample::select(&ELSEWHERE[..]),
    ) {
        prop_assume!(server != "corp");
        let path = disguised(&format!("{form}{server}{rest}"), &flips);
        prop_assert!(is_other(&path, base), "{path} is let through from {base:?}");
        let own = format!(r"\\{server}\docs");
        prop_assert!(!is_other(&path, &own), "{path} is stopped from {own}");
        prop_assert!(
            !other_server_on(Os::Unix, Path::new(&path), Path::new("/docs")),
            "{path}"
        );
    }

    #[test]
    fn what_does_not_begin_as_a_server_does_is_not_other(
        path in r"[a-zA-Z:.?@ /\\]{0,24}",
        base in proptest::sample::select(&ELSEWHERE[..]),
    ) {
        let begins = path.replace('/', r"\");
        prop_assume!(!begins.starts_with(r"\\") && !begins.starts_with(r"\??\"));
        prop_assert!(!is_other(&path, base), "{path} is stopped from {base:?}");
    }
}

/// What Windows reads in a path, by the standard library.
#[cfg(windows)]
mod windows {
    use std::path::{Component, Prefix, absolute};

    use super::*;

    /// The pieces a path that names a server is made of, and others.
    const PIECES: [&str; 22] = [
        r"\",
        r"\",
        "/",
        "/",
        "?",
        "??",
        ".",
        "..",
        "UNC",
        "unc",
        "evil",
        "corp",
        "CORP",
        "C:",
        "GLOBALROOT",
        "Mup",
        "pipe",
        "x.md",
        "@SSL",
        "@8080",
        " ",
        "a",
    ];

    /// The server that `path` begins with, as the standard library reads
    /// it: `Some` of its name, or of the whole prefix for a device path
    /// that is no drive and may lead to any. A device that is none, such
    /// as `\\.\con`, which Windows gives for `con`, counts only when
    /// `devices` is set.
    fn server_of(path: &Path, devices: bool) -> Option<String> {
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            return None;
        };
        // `//?/C:/x`, which the library takes for the share `C:` of the
        // server `?`, is a device path to Windows.
        let device = match prefix.kind() {
            Prefix::UNC(server, name) if server == "?" || server == "." => Some(name),
            Prefix::Verbatim(name) | Prefix::DeviceNS(name) => Some(name),
            _ => None,
        };
        let drive = |name: &str| {
            name.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                && name.as_bytes().get(1) == Some(&b':')
        };
        if let Some(name) = device {
            let name = name.to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("UNC") {
                let server = components.find_map(|component| match component {
                    Component::Normal(server) => Some(server.to_string_lossy().into_owned()),
                    _ => None,
                });
                return Some(server.unwrap_or_default());
            }
            let leads_on = ["GLOBALROOT", "Mup", "pipe"]
                .iter()
                .any(|known| name.eq_ignore_ascii_case(known));
            return (leads_on || devices && !drive(&name)).then_some(name);
        }
        match prefix.kind() {
            Prefix::UNC(server, _) | Prefix::VerbatimUNC(server, _) => {
                Some(server.to_string_lossy().into_owned())
            }
            _ => None,
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(20_000))]

        /// The path as it is written, joined to its base, and as Windows
        /// makes it absolute (`GetFullPathNameW`, which looks at nothing).
        #[test]
        fn no_path_is_let_through_on_which_windows_finds_another_server(
            pieces in proptest::collection::vec(proptest::sample::select(&PIECES[..]), 0..14),
            base in proptest::sample::select(&[r"C:\docs", r"\\corp\docs", r"\\?\UNC\corp\docs"][..]),
        ) {
            let text = pieces.concat();
            let path = Path::new(&text);
            let own = server_of(Path::new(base), false);
            let joined = Path::new(base).join(path);
            let mut found = vec![server_of(path, true), server_of(&joined, false)];
            for path in [path, &joined] {
                found.push(absolute(path).ok().and_then(|path| server_of(&path, false)));
            }
            for server in found.into_iter().flatten() {
                let same = own.as_ref().is_some_and(|own| own.eq_ignore_ascii_case(&server));
                prop_assert!(
                    same || is_other(&text, base),
                    "{text:?} is let through from {base}, and Windows finds {server:?}"
                );
            }
        }
    }

    #[test]
    fn windows_leaves_the_drive_of_a_device_path_with_dots() {
        for path in [
            r"\\.\C:\..\UNC\evil\share\x.md",
            "//?/C:/../UNC/evil/share/x.md",
        ] {
            let read = absolute(path).unwrap();
            assert_eq!(server_of(&read, false).as_deref(), Some("evil"), "{read:?}");
        }
    }
}
