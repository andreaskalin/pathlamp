//! The file names a program is looked for under are a pure function of
//! the operating system, the name and `PATHEXT`
//! (`spawn::program_names_on`).
//!
//! Windows does not tell the case of a file name, so the names are
//! compared in lower case.

use pathlamp_platform::clipboard::Os;
use pathlamp_platform::editor::default_editors_for;
use pathlamp_platform::spawn::program_names_on;

/// `PATHEXT` as Windows sets it.
const USUAL: &str = ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";

/// The names on Windows, in lower case.
fn on_windows(program: &str, pathext: Option<&str>) -> Vec<String> {
    program_names_on(Os::Windows, program, pathext)
        .iter()
        .map(|name| name.to_ascii_lowercase())
        .collect()
}

#[test]
fn off_windows_the_name_is_looked_for_as_it_is() {
    for os in [Os::Unix, Os::MacOs] {
        for name in ["git", "tool.exe", "python3.12", "/usr/bin/git"] {
            for pathext in [None, Some(""), Some(USUAL)] {
                assert_eq!(program_names_on(os, name, pathext), [name], "{os:?}");
            }
        }
    }
}

#[test]
fn a_name_gets_the_extensions_of_pathext_in_its_order_and_is_not_looked_for_without_one() {
    assert_eq!(
        on_windows("nvim", Some(".COM;.EXE;.BAT;.CMD")),
        ["nvim.com", "nvim.exe", "nvim.bat", "nvim.cmd"]
    );
    assert_eq!(
        on_windows("nvim", Some(".CMD;.EXE")),
        ["nvim.cmd", "nvim.exe"]
    );
}

#[test]
fn without_pathext_the_extensions_are_the_four_windows_can_start() {
    for pathext in [None, Some("")] {
        assert_eq!(
            on_windows("nvim", pathext),
            ["nvim.com", "nvim.exe", "nvim.bat", "nvim.cmd"],
            "{pathext:?}"
        );
    }
}

#[test]
fn a_type_that_needs_another_program_to_run_it_is_left_out() {
    assert_eq!(
        on_windows("nvim", Some(USUAL)),
        ["nvim.com", "nvim.exe", "nvim.bat", "nvim.cmd"]
    );
    assert_eq!(on_windows("nvim", Some(".JS;.EXE;.VBS")), ["nvim.exe"]);
}

#[test]
fn a_name_with_such_an_extension_is_itself_only_in_any_case() {
    for name in ["git.exe", "GIT.EXE", "code.cmd", "Old.Bat", "more.com"] {
        assert_eq!(
            program_names_on(Os::Windows, name, Some(USUAL)),
            [name],
            "PATHEXT set"
        );
        assert_eq!(program_names_on(Os::Windows, name, None), [name], "unset");
    }
}

#[test]
fn another_dot_in_the_name_is_no_extension() {
    assert_eq!(
        on_windows("python3.12", Some(".EXE;.CMD")),
        ["python3.12.exe", "python3.12.cmd"]
    );
    // A script's type is none either: Windows cannot start the file.
    assert_eq!(on_windows("tool.js", Some(".EXE;.JS")), ["tool.js.exe"]);
}

#[test]
fn a_program_given_with_its_directory_gets_the_extensions_too() {
    assert_eq!(
        on_windows(r"c:\tools.exe\nvim", Some(".EXE;.CMD")),
        [r"c:\tools.exe\nvim.exe", r"c:\tools.exe\nvim.cmd"]
    );
    assert_eq!(
        on_windows(r"c:\tools\nvim.exe", Some(".EXE;.CMD")),
        [r"c:\tools\nvim.exe"]
    );
}

/// VS Code has a shell script `code` beside `code.cmd`: Windows cannot
/// start the script, so it is never the one.
#[test]
fn an_editor_that_is_a_cmd_is_looked_for_as_one_and_never_as_the_script_beside_it() {
    let names = on_windows("code", Some(USUAL));
    assert!(names.contains(&"code.cmd".to_owned()), "{names:?}");
    assert!(!names.contains(&"code".to_owned()), "{names:?}");
}

/// What pathlamp starts by itself: the default editor, git and the
/// clipboard's program.
#[test]
fn the_programs_pathlamp_names_itself_are_looked_for_as_the_files_windows_has() {
    let mut names = default_editors_for(Os::Windows);
    names.push("git");
    for name in names {
        for pathext in [None, Some(USUAL)] {
            let files = on_windows(name, pathext);
            assert!(files.contains(&format!("{name}.exe")), "{files:?}");
        }
    }
    assert_eq!(on_windows("clip.exe", Some(USUAL)), ["clip.exe"]);
}
