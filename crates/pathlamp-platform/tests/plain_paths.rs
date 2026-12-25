//! The plain form of a Windows path, as people write it: `C:\work\a.md`
//! for `\\?\C:\work\a.md`, which `std::fs::canonicalize` gives. Windows
//! passes what follows `\\?\` to the file system as it is and reads a
//! plain path first ("Naming Files, Paths, and Namespaces"): where the
//! two would not name the same file, the extended form stays. The rule
//! is text, so it is tested on every system; that Windows then finds the
//! file is tested in `canonical_paths`.

use pathlamp_platform::os::Os;
use pathlamp_platform::paths::plain_on;
use pathlamp_platform::spawn::shell_path;
use proptest::prelude::*;

#[track_caller]
fn assert_plain(path: &str, plain: &str) {
    assert_eq!(plain_on(Os::Windows, path), plain, "the path {path}");
}

#[track_caller]
fn assert_unchanged(path: &str) {
    assert_plain(path, path);
}

/// `\\?\C:\work\<name>` stays, and so does it with `<name>` a directory
/// on the way.
#[track_caller]
fn assert_name_keeps_the_extended_form(name: &str) {
    assert_unchanged(&format!(r"\\?\C:\work\{name}"));
    assert_unchanged(&format!(r"\\?\C:\{name}\a.md"));
    assert_unchanged(&format!(r"\\?\UNC\server\share\{name}"));
}

/// `\\?\C:\work\<name>` loses its prefix.
#[track_caller]
fn assert_name_is_plain(name: &str) {
    let plain = format!(r"C:\work\{name}");
    assert_plain(&format!(r"\\?\{plain}"), &plain);
}

// What becomes plain.

#[test]
fn a_path_on_a_drive_loses_the_prefix() {
    assert_plain(r"\\?\C:\Users\me\doc.md", r"C:\Users\me\doc.md");
    assert_plain(r"\\?\d:\LICENSE", r"d:\LICENSE");
    assert_plain(r"\\?\C:\två ord\日本.md", r"C:\två ord\日本.md");
}

#[test]
fn the_root_of_a_drive_keeps_its_backslash() {
    assert_plain(r"\\?\C:\", r"C:\");
}

#[test]
fn a_network_path_begins_with_its_server() {
    assert_plain(
        r"\\?\UNC\server\share\docs\a.md",
        r"\\server\share\docs\a.md",
    );
    assert_plain(r"\\?\UNC\server\share", r"\\server\share");
}

#[test]
fn a_dot_or_a_space_inside_a_name_is_no_hindrance() {
    for name in [
        ".gitignore",
        "..a",
        " a",
        "a. b",
        "report v1.0 final",
        "a.tar.gz",
    ] {
        assert_name_is_plain(name);
    }
}

#[test]
fn a_name_that_only_looks_like_a_device_s_is_no_hindrance() {
    for name in [
        "CONSOLE",
        "console.md",
        "auxiliary",
        "null",
        "COM",
        "COM10",
        "LPT.txt",
        "a.con",
        "my nul",
        "CONIN",
        "CONOUT$S",
    ] {
        assert_name_is_plain(name);
    }
}

/// `MAX_PATH` is 260 with the NUL at the end.
#[test]
fn a_plain_form_of_259_units_is_the_longest() {
    let drive = format!(r"C:\{}", "a".repeat(256));
    assert_plain(&format!(r"\\?\{drive}"), &drive);
    assert_unchanged(&format!(r"\\?\{drive}a"));

    let share = format!(r"\\server\share\{}", "a".repeat(244));
    assert_eq!(share.len(), 259);
    let extended = share.replacen(r"\\", r"\\?\UNC\", 1);
    assert_plain(&extended, &share);
    assert_unchanged(&format!("{extended}a"));
}

#[test]
fn the_length_is_counted_in_utf_16_units() {
    // One unit and two bytes each.
    let short = format!(r"C:\{}", "å".repeat(256));
    assert_plain(&format!(r"\\?\{short}"), &short);
    // Two units each: 259, and 261 in 132 characters.
    let short = format!(r"C:\{}", "🙂".repeat(128));
    assert_plain(&format!(r"\\?\{short}"), &short);
    assert_unchanged(&format!(r"\\?\{short}🙂"));
}

// What stays as it is.

#[test]
fn a_reserved_device_name_keeps_the_extended_form() {
    let mut names: Vec<String> = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .map(str::to_owned)
        .to_vec();
    for port in ["COM", "LPT"] {
        for digit in "123456789¹²³".chars() {
            names.push(format!("{port}{digit}"));
        }
    }
    for name in names {
        assert_name_keeps_the_extended_form(&name);
        assert_name_keeps_the_extended_form(&name.to_lowercase());
        assert_name_keeps_the_extended_form(&format!("{name}.md"));
        assert_name_keeps_the_extended_form(&format!("{name}.tar.gz"));
    }
    assert_name_keeps_the_extended_form("Aux.h");
}

/// Older Windows drops the spaces before the extension, and takes what
/// follows a colon for no part of the name.
#[test]
fn a_device_name_before_spaces_or_a_colon_keeps_the_extended_form() {
    for name in ["nul .txt", "con  .tar.gz", "com1:a", "aux :a"] {
        assert_name_keeps_the_extended_form(name);
    }
}

#[test]
fn a_name_that_ends_in_a_dot_or_a_space_keeps_the_extended_form() {
    for name in ["a.", "a ", "a. ", "a .", "a...", "...", " "] {
        assert_name_keeps_the_extended_form(name);
    }
}

/// In the extended form these are names; a plain path is taken up or
/// down by them.
#[test]
fn a_component_of_dots_keeps_the_extended_form() {
    for name in [".", ".."] {
        assert_name_keeps_the_extended_form(name);
    }
}

/// A slash is part of a name in the extended form, and separates two in
/// the plain one.
#[test]
fn a_slash_in_a_name_keeps_the_extended_form() {
    assert_name_keeps_the_extended_form("a/b");
    assert_unchanged(r"\\?\C:/work/a.md");
    assert_unchanged(r"\\?\UNC/server/share/a.md");
}

/// The plain form of several separators is one.
#[test]
fn an_empty_component_keeps_the_extended_form() {
    assert_unchanged(r"\\?\C:\work\\a.md");
    assert_unchanged(r"\\?\C:\\a.md");
    assert_unchanged(r"\\?\UNC\server\share\\a.md");
    assert_unchanged(r"\\?\UNC\\server\share");
}

/// `C:` and `C:a` are relative to the current directory of the drive.
#[test]
fn a_drive_without_a_backslash_keeps_the_extended_form() {
    assert_unchanged(r"\\?\C:");
    assert_unchanged(r"\\?\C:a.md");
}

/// `\\?\C:\a.md` and `\\.\C:\a.md` are no paths on a server.
#[test]
fn a_server_named_as_a_prefix_is_keeps_the_extended_form() {
    assert_unchanged(r"\\?\UNC\?\C:\a.md");
    assert_unchanged(r"\\?\UNC\.\C:\a.md");
}

#[test]
fn what_has_no_plain_form_is_unchanged() {
    for path in [
        r"\\?\Volume{b75e2c83-0000-0000-0000-602f00000000}\a.md",
        r"\\?\GLOBALROOT\Device\HarddiskVolume1\a.md",
        r"\\?\UNC",
        r"\\?\UNC\",
        r"\\?\",
        r"\\.\C:\work\a.md",
        r"\\.\COM1",
        r"\\.\pipe\pathlamp",
    ] {
        assert_unchanged(path);
    }
}

#[test]
fn a_path_without_the_prefix_is_unchanged() {
    for path in [
        r"C:\work\a.md",
        r"\\server\share\a.md",
        "C:/work/a.md",
        r"work\a.md",
        r"\work\a.md",
        "a.md",
        "-",
        "",
    ] {
        assert_unchanged(path);
    }
}

#[test]
fn off_windows_every_path_is_unchanged() {
    for path in [
        "/home/me/doc.md",
        r"\\?\C:\work\a.md",
        r"\\?\UNC\server\share\a.md",
        "",
    ] {
        for os in [Os::Unix, Os::MacOs] {
            assert_eq!(plain_on(os, path), path, "{os:?}");
        }
    }
}

// What the shell's `open` is given: `C:\work\LICENSE` would run a
// `LICENSE.exe` beside it, so a path that became plain gets the extended
// form back there.

#[test]
fn a_file_with_no_extension_is_opened_by_its_extended_form_again() {
    for path in [
        r"\\?\C:\work\LICENSE",
        r"\\?\C:\work\report v1.0 final",
        r"\\?\UNC\server\share\LICENSE",
        r"\\?\C:\work\aux",
        r"\\?\C:\work\a.",
    ] {
        assert_eq!(shell_path(&plain_on(Os::Windows, path), false), path);
    }
}

/// Text made of the parts the rule looks at.
fn path_like() -> impl Strategy<Value = String> {
    let part = prop::sample::select(vec![
        r"\\?\", r"\\.\", r"UNC\", r"C:\", "C:", r"\", "/", ".", " ", "?", ":", "a", "å", "aux",
        "nul.txt", "server", r"share\", "🙂",
    ]);
    let long = (0usize..270).prop_map(|n| "x".repeat(n));
    let parts = prop::collection::vec(
        prop_oneof![12 => part.prop_map(str::to_owned), 1 => long],
        0..9,
    );
    let start = prop::sample::select(vec!["", r"\\?\", r"\\?\C:\", r"\\?\UNC\"]);
    (start, parts).prop_map(|(start, parts)| format!("{start}{}", parts.concat()))
}

fn any_path() -> impl Strategy<Value = String> {
    prop_oneof![4 => path_like(), 1 => any::<String>()]
}

/// A name with nothing odd in it: no device begins with `x`.
fn ordinary_name() -> impl Strategy<Value = String> {
    "x[a-zåäö0-9_-]{0,8}( [a-z]{1,4})?(\\.[a-z]{1,4})?"
}

proptest! {
    #[test]
    fn the_plain_form_of_a_plain_form_is_itself(path in any_path()) {
        for os in [Os::Unix, Os::MacOs, Os::Windows] {
            let once = plain_on(os, &path);
            prop_assert_eq!(plain_on(os, &once), once);
        }
    }

    #[test]
    fn a_path_is_unchanged_or_has_lost_only_its_prefix(path in any_path()) {
        let plain = plain_on(Os::Windows, &path);
        let on_a_drive = format!(r"\\?\{plain}") == path
            && plain.starts_with(|c: char| c.is_ascii_alphabetic())
            && plain[1..].starts_with(r":\");
        let on_a_server = plain
            .strip_prefix(r"\\")
            .is_some_and(|rest| format!(r"\\?\UNC\{rest}") == path);
        prop_assert!(plain == path || on_a_drive || on_a_server, "{path:?}: {plain:?}");
    }

    #[test]
    fn off_windows_any_path_is_unchanged(path in any_path()) {
        prop_assert_eq!(plain_on(Os::Unix, &path), path.as_str());
        prop_assert_eq!(plain_on(Os::MacOs, &path), path.as_str());
    }

    /// And the shell's `open` runs nothing beside such a file: it gets
    /// the extended form, or a name with an extension.
    #[test]
    fn ordinary_names_make_a_plain_path(
        names in prop::collection::vec(ordinary_name(), 1..8),
        server in any::<bool>(),
    ) {
        let rest = names.join(r"\");
        let (extended, plain) = if server {
            (format!(r"\\?\UNC\server\share\{rest}"), format!(r"\\server\share\{rest}"))
        } else {
            (format!(r"\\?\C:\{rest}"), format!(r"C:\{rest}"))
        };
        let found = plain_on(Os::Windows, &extended);
        prop_assert_eq!(&found, &plain);
        let has_extension = names.last().unwrap().contains('.');
        prop_assert_eq!(shell_path(&found, false), if has_extension { plain } else { extended });
    }
}
