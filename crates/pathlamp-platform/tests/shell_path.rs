//! The form in which a path is given to the shell's `open` on Windows.
//! Given `thing`, the shell also looks for `thing.exe`, `thing.cmd` and
//! others beside it, and runs the one it finds. It does not for a folder
//! that ends in `\`, a name with an extension, or the extended form
//! (`\\?\`). The form is text, so it is tested on every system; that
//! Windows then runs nothing is tested in `shell_open_neighbour`.

use pathlamp_platform::spawn::shell_path;

#[track_caller]
fn assert_file(path: &str, given: &str) {
    assert_eq!(shell_path(path, false), given, "the file {path}");
}

#[track_caller]
fn assert_folder(path: &str, given: &str) {
    assert_eq!(shell_path(path, true), given, "the folder {path}");
}

#[test]
fn a_folder_ends_in_a_backslash() {
    assert_folder(r"C:\work\build", r"C:\work\build\");
    assert_folder(r"C:\work\conf.d", r"C:\work\conf.d\");
    assert_folder(r"C:\work\v1.0 final", r"C:\work\v1.0 final\");
}

#[test]
fn a_folder_that_ends_in_a_backslash_is_given_as_it_is() {
    assert_folder(r"C:\work\build\", r"C:\work\build\");
}

#[test]
fn the_root_of_a_drive_is_given_as_it_is() {
    assert_folder(r"C:\", r"C:\");
}

#[test]
fn a_file_with_no_extension_gets_the_extended_form() {
    assert_file(r"C:\work\LICENSE", r"\\?\C:\work\LICENSE");
    assert_file(r"C:\LICENSE", r"\\?\C:\LICENSE");
    assert_file(r"C:\work\två ord", r"\\?\C:\work\två ord");
}

#[test]
fn a_dot_in_a_folder_s_name_is_no_extension_of_the_file() {
    assert_file(r"C:\conf.d\LICENSE", r"\\?\C:\conf.d\LICENSE");
}

#[test]
fn a_name_with_a_space_after_its_last_dot_has_no_extension() {
    assert_file(
        r"C:\work\report v1.0 final",
        r"\\?\C:\work\report v1.0 final",
    );
    assert_file(r"C:\work\a. b", r"\\?\C:\work\a. b");
    assert_file(r"C:\work\setup.exe old", r"\\?\C:\work\setup.exe old");
}

#[test]
fn a_file_with_an_extension_is_given_as_it_is() {
    for path in [
        r"C:\work\notes.txt",
        r"C:\work\a.tar.gz",
        r"C:\work\report v1.0 final.pdf",
        r"C:\my work\notes.txt",
    ] {
        assert_file(path, path);
    }
}

/// Windows takes the whole name for the extension, unlike
/// `Path::extension`, and so completes nothing.
#[test]
fn a_dotfile_is_an_extension_to_windows_and_given_as_it_is() {
    assert_file(r"C:\work\.gitignore", r"C:\work\.gitignore");
}

#[test]
fn a_network_path_follows_the_same_rules_with_its_own_extended_form() {
    assert_file(r"\\server\share\LICENSE", r"\\?\UNC\server\share\LICENSE");
    assert_file(
        r"\\server\share\docs\report v1.0 final",
        r"\\?\UNC\server\share\docs\report v1.0 final",
    );
    assert_file(r"\\server\share\notes.txt", r"\\server\share\notes.txt");
    assert_folder(r"\\server\share\build", r"\\server\share\build\");
    assert_folder(r"\\server\share\", r"\\server\share\");
}

#[test]
fn a_file_in_the_extended_form_is_given_as_it_is() {
    for path in [
        r"\\?\C:\work\LICENSE",
        r"\\?\C:\work\report v1.0 final",
        r"\\?\C:\work\notes.txt",
        r"\\?\UNC\server\share\LICENSE",
        r"\\?\UNC\server\share\notes.txt",
    ] {
        assert_file(path, path);
    }
}

#[test]
fn a_folder_in_the_extended_form_ends_in_a_backslash_too() {
    assert_folder(r"\\?\C:\work\build", r"\\?\C:\work\build\");
    assert_folder(r"\\?\C:\work\build\", r"\\?\C:\work\build\");
    assert_folder(
        r"\\?\UNC\server\share\build",
        r"\\?\UNC\server\share\build\",
    );
}
