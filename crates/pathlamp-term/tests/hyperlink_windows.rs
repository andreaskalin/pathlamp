//! Which URIs may be hyperlinks on which system (`hyperlink::wire_on`).
//! On Windows the terminal opens what is clicked through the shell,
//! which may run a program or contact a server, so no `file:` URI is a
//! hyperlink there (P115): only `http`, `https` and `mailto`. The system
//! is a parameter, so these tests run everywhere.

use pathlamp_platform::os::Os;
use pathlamp_term::hyperlink::{candidate, file_uri, wire_on};
use proptest::prelude::*;

/// The wire form of the candidate of `target`, written in a document in a
/// directory that is absolute on the system that runs the test.
fn of_target(os: Os, target: &str) -> Option<String> {
    let uri = candidate(target, &std::env::current_dir().unwrap(), "box").expect("a candidate");
    wire_on(os, &uri)
}

/// Targets that name a file or a folder, by a path.
const PATHS: &[&str] = &[
    "a.md",
    "notes/a%20b.md",
    "../x.hta",
    "sub",
    "sub/",
    ".",
    "a.md#section",
    "/srv/x.md",
    "/srv/folder",
    "/srv/folder/",
];

#[test]
fn on_windows_a_path_is_no_hyperlink() {
    for target in PATHS {
        assert_eq!(of_target(Os::Windows, target), None, "{target:?}");
    }
}

/// `file:` URIs as a document may write them.
const FILE_URIS: &[&str] = &[
    "file:///C:/x.hta",
    "file:///C:/notes/a.md",
    "file:///C:/folder/",
    "file://localhost/C:/x.hta",
    "file://server/share/a",
    "FILE:///C:/x.hta",
    "FiLe://server/share/a",
    "file:/C:/x.hta",
    "file:C:/x.hta",
    "file:",
    "file://",
    "file:%2F%2F%2FC:%2Fx.hta",
    "file:///C:/%78.hta",
    "file%3A///C:/x.hta",
    " file:///C:/x.hta",
    "\tfile:///C:/x.hta",
    "\u{feff}file:///C:/x.hta",
    "%20file:///C:/x.hta",
];

#[test]
fn on_windows_a_document_s_own_file_uri_is_no_hyperlink() {
    for uri in FILE_URIS {
        assert_eq!(wire_on(Os::Windows, uri), None, "{uri:?}");
    }
}

#[test]
fn on_windows_a_web_or_mail_link_is_written_as_elsewhere() {
    for (uri, wire) in [
        ("http://example.com/", "http://example.com/"),
        ("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"),
        ("HTTPS://Example.com/X", "https://Example.com/X"),
        (
            "HtTp://example.com/a b/\u{e5}",
            "http://example.com/a%20b/%C3%A5",
        ),
        ("mailto:me@example.com", "mailto:me@example.com"),
        ("MailTo:Me@example.com", "mailto:Me@example.com"),
        (
            "https://example.com/file:///C:/x.hta",
            "https://example.com/file:///C:/x.hta",
        ),
    ] {
        for os in [Os::Windows, Os::Unix] {
            assert_eq!(wire_on(os, uri).as_deref(), Some(wire), "{uri:?} on {os:?}");
        }
    }
}

#[test]
fn off_windows_a_file_uri_is_a_hyperlink_as_before() {
    for os in [Os::Unix, Os::MacOs] {
        assert_eq!(
            wire_on(os, "FILE:///C:/x y.hta").as_deref(),
            Some("file:///C:/x%20y.hta")
        );
        assert_eq!(
            wire_on(os, "file://server/share/a").as_deref(),
            Some("file://server/share/a")
        );
        let uri = file_uri("box", std::path::Path::new("/srv/x y.md"));
        assert_eq!(
            wire_on(os, &uri).as_deref(),
            Some("file://box/srv/x%20y.md")
        );
        for target in PATHS {
            let wire = of_target(os, target);
            assert!(
                wire.as_deref()
                    .is_some_and(|w| w.starts_with("file://box/")),
                "{target:?} on {os:?}: {wire:?}"
            );
        }
    }
}

/// Any string, many of them with a scheme or nearly one.
fn uri() -> impl Strategy<Value = String> {
    prop_oneof![
        any::<String>(),
        "([hH][tT][tT][pP][sS]?|[fF][iI][lL][eE]|[mM][aA][iI][lL][tT][oO]|javascript|)(:|://|:/|)\\PC{0,40}",
        "[ \\t%]{0,3}file(:|://|:///)[a-zA-Z0-9:/%.\\\\ å-]{0,30}",
    ]
}

proptest! {
    #[test]
    fn on_windows_only_web_and_mail_are_hyperlinks(uri in uri()) {
        let windows = wire_on(Os::Windows, &uri);
        let unix = wire_on(Os::Unix, &uri);
        match &windows {
            Some(wire) => {
                prop_assert!(
                    ["http://", "https://", "mailto:"].iter().any(|s| wire.starts_with(s)),
                    "{:?}",
                    wire
                );
                prop_assert!(wire.bytes().all(|b| b.is_ascii_graphic()), "{:?}", wire);
                prop_assert_eq!(&windows, &unix);
            }
            // Only a file URI is refused there and not elsewhere.
            None => prop_assert!(
                unix.as_deref().is_none_or(|w| w.starts_with("file://")),
                "{:?}",
                unix
            ),
        }
    }

    #[test]
    fn unix_and_macos_write_the_same(uri in uri()) {
        prop_assert_eq!(wire_on(Os::Unix, &uri), wire_on(Os::MacOs, &uri));
    }
}
