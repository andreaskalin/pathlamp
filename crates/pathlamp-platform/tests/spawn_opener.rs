//! The program that opens a file with the system's association, and on
//! Windows the shell's `open` that takes its place.

use pathlamp_platform::clipboard::{Os, current_os};
use pathlamp_platform::spawn::{
    RUN_BY_OPEN, opener, opener_for, runs_as_program, runs_as_program_on, shell_execute_result,
};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

#[test]
fn each_platform_has_its_opener() {
    assert_eq!(opener_for(Os::Unix), words(&["xdg-open"]));
    assert_eq!(opener_for(Os::MacOs), words(&["open"]));
}

#[test]
fn windows_has_no_opener_program_and_no_path_reaches_cmd() {
    assert!(
        opener_for(Os::Windows).is_empty(),
        "the shell's open (ShellExecuteW) opens the file: {:?}",
        opener_for(Os::Windows)
    );
}

#[test]
fn the_opener_is_the_one_of_this_build() {
    assert_eq!(opener(), opener_for(current_os()));
}

#[test]
fn a_return_value_above_32_is_success() {
    for returned in [33, 42, 1000, isize::MAX] {
        assert_eq!(shell_execute_result(returned), Ok(()), "{returned}");
    }
}

#[test]
fn a_return_value_of_32_or_less_names_the_reason_and_the_value() {
    let cases: &[(isize, &str)] = &[
        (0, "the system is out of memory or resources"),
        (2, "the file was not found"),
        (3, "the path was not found"),
        (5, "access to the file was denied"),
        (8, "there is not enough memory to open the file"),
        (
            11,
            "the program associated with this file is not a valid program",
        ),
        (
            26,
            "the file is in use by another program (a sharing violation)",
        ),
        (
            27,
            "the program association of this file is incomplete or invalid",
        ),
        (
            28,
            "the program associated with this file did not answer in time",
        ),
        (
            29,
            "the program associated with this file failed to open it",
        ),
        (30, "the program associated with this file is busy"),
        (31, "no program is associated with this file"),
        (32, "a library the associated program needs was not found"),
    ];
    for (returned, reason) in cases {
        assert_eq!(
            shell_execute_result(*returned),
            Err(format!("{reason} (ShellExecuteW returned {returned})")),
        );
    }
}

#[test]
fn an_undocumented_return_value_of_32_or_less_is_still_a_failure() {
    for returned in [1, 4, 7, 25, -1, isize::MIN] {
        assert_eq!(
            shell_execute_result(returned),
            Err(format!(
                "the shell could not open the file (ShellExecuteW returned {returned})"
            )),
        );
    }
}

// The types the shell's `open` runs (P85).

/// `PATHEXT` as Windows sets it out of the box.
const PATHEXT: &str = ".COM;.EXE;.BAT;.CMD;.VBS;.VBE;.JS;.JSE;.WSF;.WSH;.MSC";

/// The types the stories name, which are refused whatever `PATHEXT` says.
const NAMED: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "js",
    "jse",
    "vbs",
    "vbe",
    "wsf",
    "wsh",
    "hta",
    "msi",
    "msc",
    "cpl",
    "scr",
    "lnk",
    "url",
    "scf",
    "pif",
    "reg",
    "application",
    "appref-ms",
    "py",
    "pyw",
    "pyz",
    "pyc",
    "sh",
    "rb",
    "pl",
    "chm",
    "appinstaller",
    "msix",
    "diagcab",
    // They contact a server, run code or are mounted.
    "library-ms",
    "searchconnector-ms",
    "search-ms",
    "website",
    "theme",
    "rdp",
    "pyzw",
    "rbw",
    "appx",
    "appxbundle",
    "msixbundle",
    "jnlp",
    "xll",
    "iso",
    "img",
    "vhd",
    "vhdx",
    "wsb",
    "vsto",
    "ppkg",
    "msu",
    "themepack",
    "deskthemepack",
    "diagcfg",
];

fn windows(name: &str, pathext: Option<&str>) -> Option<String> {
    runs_as_program_on(Os::Windows, name, pathext)
}

#[test]
fn every_named_type_runs_on_windows_whatever_pathext_says() {
    for ext in NAMED {
        assert!(RUN_BY_OPEN.contains(ext), "`.{ext}` is in the fixed list");
        for pathext in [Some(PATHEXT), Some(""), None] {
            assert_eq!(
                windows(&format!("build.{ext}"), pathext),
                Some((*ext).to_owned()),
                "`.{ext}` with PATHEXT {pathext:?}"
            );
        }
    }
}

#[test]
fn the_fixed_list_is_lower_case_without_dots() {
    for ext in RUN_BY_OPEN {
        assert_eq!(*ext, ext.to_lowercase());
        assert!(!ext.starts_with('.') && !ext.is_empty(), "{ext:?}");
    }
}

#[test]
fn case_does_not_matter_and_the_extension_comes_back_lower_case() {
    for name in ["build.JS", "build.Js", "SETUP.EXE", "run.Bat"] {
        let ext = name.rsplit('.').next().unwrap().to_lowercase();
        assert_eq!(windows(name, Some(PATHEXT)), Some(ext), "{name}");
    }
    assert_eq!(
        windows("tool.TCL", Some(".com;.exe;.tcl")),
        Some("tcl".to_owned())
    );
}

#[test]
fn an_extra_pathext_entry_runs_and_a_missing_one_is_still_in_the_fixed_list() {
    let pathext = ".COM;.EXE;.TCL;;  .Lua ;.PHP";
    assert_eq!(windows("script.tcl", Some(pathext)), Some("tcl".to_owned()));
    assert_eq!(windows("script.lua", Some(pathext)), Some("lua".to_owned()));
    assert_eq!(windows("script.php", Some(pathext)), Some("php".to_owned()));
    // `.js` is not in this PATHEXT, but Windows Script Host runs it.
    assert_eq!(windows("build.js", Some(pathext)), Some("js".to_owned()));
    // Without the extra entry the type is a document.
    assert_eq!(windows("script.tcl", Some(PATHEXT)), None);
    // An empty entry names no type: a file with no extension opens.
    assert_eq!(windows("Makefile", Some(pathext)), None);
}

#[test]
fn a_document_type_or_no_extension_opens_on_windows() {
    for name in [
        "README.md",
        "photo.png",
        "paper.pdf",
        "main.rs",
        "Makefile",
        ".gitignore",
        "",
        "js",
        "exe",
        "build.json",
        "notes.txt",
    ] {
        assert_eq!(windows(name, Some(PATHEXT)), None, "{name:?}");
    }
}

#[test]
fn a_name_windows_shortens_to_a_program_type_runs() {
    // Windows drops trailing dots and spaces from a name, and what
    // follows a `:` names a stream of the file.
    for name in [
        "build.js.",
        "build.js ",
        "build.js. .",
        "build.js::$DATA",
        "build.js:x",
        ".js",
    ] {
        assert_eq!(
            windows(name, Some(PATHEXT)),
            Some("js".to_owned()),
            "{name:?}"
        );
    }
}

#[test]
fn a_type_that_runs_on_either_side_of_a_colon_runs() {
    // A name with a stream is judged part by part: the file's own type
    // may hide the stream's, and the stream's the file's.
    for (name, ext) in [
        ("notes:evil.js", "js"),
        ("notes.txt:x.exe", "exe"),
        ("x.js:y.txt", "js"),
        ("x.js::$DATA", "js"),
        ("notes:evil.JS. .", "js"),
        ("x.js. :y.txt", "js"),
        ("notes.txt:y.txt:z.bat", "bat"),
    ] {
        assert_eq!(
            windows(name, Some(PATHEXT)),
            Some(ext.to_owned()),
            "{name:?}"
        );
    }
}

#[test]
fn a_stream_with_no_type_that_runs_on_either_side_opens() {
    for name in [
        "notes.txt:y.txt",
        "notes:stream",
        "notes.txt::$DATA",
        "a:js",
    ] {
        assert_eq!(windows(name, Some(PATHEXT)), None, "{name:?}");
    }
}

#[test]
fn nothing_runs_as_a_program_on_linux_or_macos() {
    for os in [Os::Unix, Os::MacOs] {
        for ext in NAMED.iter().chain(&["tcl", "JS", "EXE"]) {
            let name = format!("build.{ext}");
            assert_eq!(
                runs_as_program_on(os, &name, Some(".TCL;.EXE")),
                None,
                "{name} on {os:?}"
            );
            assert_eq!(
                runs_as_program_on(os, &name, None),
                None,
                "{name} on {os:?}"
            );
        }
    }
}

#[test]
fn this_build_decides_for_its_own_platform() {
    let path = std::path::Path::new("dir/build.js");
    match current_os() {
        Os::Windows => assert_eq!(runs_as_program(path), Some("js".to_owned())),
        Os::Unix | Os::MacOs => assert_eq!(runs_as_program(path), None),
    }
}
