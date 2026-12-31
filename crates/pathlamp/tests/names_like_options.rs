//! A file name is not taken for an option. The shell gives the names of a
//! folder's files as arguments (`pathlamp *`), and a name may read as an
//! option: pathlamp then stops before it has read anything, and says how
//! the files are named instead.

mod common;

use std::ffi::OsStr;
use std::fs;
use std::path::Path;
use std::process::{Output, Stdio};

use proptest::prelude::*;
use proptest::sample::Index;

/// A folder with a file for each of `names`, in it the directories that
/// they name.
fn folder(names: &[&str]) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix("pathlamp-names-")
        .tempdir()
        .unwrap();
    for name in names {
        let path = dir.path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "tabs.width = 7\n").unwrap();
    }
    dir
}

/// `pathlamp ARGS` in `dir`, with nothing on standard input.
fn pathlamp(dir: &Path, args: &[impl AsRef<OsStr>]) -> Output {
    common::pathlamp()
        .args(args)
        .current_dir(dir)
        .env("XDG_RUNTIME_DIR", dir)
        .env_remove("PATHLAMP_SOCKET")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// `pathlamp ARGS` in `dir` stops, does nothing else, and names `name`.
#[track_caller]
fn assert_refused(dir: &Path, args: &[impl AsRef<OsStr>], name: &str) {
    let output = pathlamp(dir, args);
    let said = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{name}: {said}");
    assert!(output.stdout.is_empty(), "{name}: {:?}", output.stdout);
    let start = format!("pathlamp: `{name}` is the name of a file here");
    assert!(said.starts_with(&start), "{name}: {said}");
    assert!(said.contains("`./*`"), "{name}: {said}");
    assert!(said.contains("`--`"), "{name}: {said}");
}

#[test]
fn a_name_that_reads_as_an_option_stops_the_program() {
    for name in [
        "--config=evil.toml",
        "--profile=x",
        "--set=tabs.width=2",
        "--keys=less",
        "--mouse=never",
        "--color=always",
        "--glyphs=ascii",
        "--background=dark",
        "--query-timeout=5",
        "--session=x",
        "--generate=list",
        "--no-query",
        "--no-socket",
        "--acknowledgements",
        "--help",
        "--version",
        "-h",
        "-V",
        "-N",
        "-FX",
        "--no-such-option",
        "--debug-panic",
        "-z",
    ] {
        let dir = folder(&[name, "a.md", "evil.toml"]);
        assert_refused(dir.path(), &[name, "a.md", "evil.toml"], name);
        assert_refused(dir.path(), &["a.md", "evil.toml", name], name);
        // Alone, as the hooks for tests in a debug build are given.
        assert_refused(dir.path(), &[name], name);
    }
}

#[test]
fn an_option_in_two_arguments_is_a_name_too() {
    for (name, value) in [
        ("--config", "evil.toml"),
        ("--profile", "x"),
        ("--set", "tabs.width=2"),
        ("--color", "never"),
    ] {
        let dir = folder(&[name, value, "z.md"]);
        assert_refused(dir.path(), &[name, value, "z.md"], name);
    }
}

#[test]
fn a_mode_does_not_take_a_name_for_an_option_either() {
    let dir = folder(&["--config=evil.toml", "--batch", "evil.toml", "--json={}"]);
    let dir = dir.path();
    let config = "--config=evil.toml";
    assert_refused(dir, &["render", config, "evil.toml"], config);
    assert_refused(
        dir,
        &["run", config, "config.get", "name=tabs.width"],
        config,
    );
    assert_refused(
        dir,
        &[config, "run", "config.get", "name=tabs.width"],
        config,
    );
    assert_refused(dir, &["run", "--batch"], "--batch");
    assert_refused(dir, &["ctl", "--json={}", "session.list"], "--json={}");
    assert_refused(dir, &["caps", config], config);
    assert_refused(dir, &["serve", "--headless", "--size=9x9", config], config);
}

#[test]
fn a_name_with_a_directory_in_it_is_one_too() {
    let name = "--config=sub/evil.toml";
    let dir = folder(&[name, "sub/evil.toml"]);
    assert_refused(dir.path(), &[name, "sub/evil.toml"], name);
    let deep = format!("--config=sub{}", "/x".repeat(5000));
    assert_refused(dir.path(), &[&deep], &deep);
}

/// Sets the permissions of `dir`; false when this user may enter it all
/// the same, as root may.
#[cfg(unix)]
fn shut(dir: &Path, name_in_it: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o444)).unwrap();
    let shut = dir.join(name_in_it).symlink_metadata().is_err();
    if !shut {
        eprintln!("skipped: this user may enter a directory of mode 0444");
    }
    shut
}

#[cfg(unix)]
fn open_again(dir: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
}

/// The shell lists the names in a directory that nobody may enter.
#[cfg(unix)]
#[test]
fn a_name_in_a_directory_that_may_not_be_entered_is_one_too() {
    let name = "--config=sub/evil.toml";
    let dir = folder(&[name, "sub/evil.toml"]);
    let listed = dir.path().join("--config=sub");
    if shut(&listed, "evil.toml") {
        assert_refused(dir.path(), &[name, "sub/evil.toml"], name);
        assert_refused(dir.path(), &["render", name, "sub/evil.toml"], name);
    }
    open_again(&listed);
}

/// The same for the working directory: what is there cannot be told.
#[cfg(unix)]
#[test]
fn where_nobody_can_tell_what_is_here_no_option_is_taken() {
    let dir = folder(&["-N", "ctl", "session.info"]);
    let elsewhere = folder(&["a.md"]);
    let file = elsewhere.path().join("a.md");
    let in_the_shut_folder = |args: &[&OsStr]| {
        common::command("/bin/sh")
            .args(["-c", "chmod 444 . && exec \"$@\"", "sh"])
            .arg(env!("CARGO_BIN_EXE_pathlamp"))
            .args(args)
            .current_dir(dir.path())
            .env("XDG_RUNTIME_DIR", elsewhere.path())
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    if shut(dir.path(), "-N") {
        for (args, name) in [
            (vec![OsStr::new("-N"), file.as_os_str()], "`-N`"),
            (
                vec![OsStr::new("ctl"), OsStr::new("session.info")],
                "`session.info`",
            ),
        ] {
            open_again(dir.path());
            let output = in_the_shut_folder(&args);
            let said = String::from_utf8(output.stderr).unwrap();
            assert_eq!(output.status.code(), Some(2), "{args:?}: {said}");
            assert!(output.stdout.is_empty(), "{args:?}: {:?}", output.stdout);
            assert!(said.starts_with("pathlamp: cannot tell whether "), "{said}");
            assert!(said.contains(name), "{said}");
        }
        open_again(dir.path());
        let output = in_the_shut_folder(&[file.as_os_str()]);
        assert_eq!(output.stdout, b"tabs.width = 7\n", "{output:?}");
    }
    open_again(dir.path());
}

/// A value may read as a path that cannot be, for one reason or another.
#[test]
fn an_option_whose_value_can_be_no_file_name_is_an_option() {
    let dir = folder(&["a.md"]);
    let long = format!("--set=editor.command={}", "x".repeat(5000));
    let paths = format!("--set=editor.command={}", "x/".repeat(5000));
    for option in [
        long.as_str(),
        &paths,
        "--set=editor.command=\"a|b\" <c> *?",
        "--config=/root/x/y",
        "--config=/etc/hostname/x",
        "--config=a.md/x",
        "--config=C:\\x\\y.toml",
        "--config=\\\\server\\share\\y.toml",
    ] {
        let output = pathlamp(dir.path(), &[option, "a.md"]);
        let start: String = option.chars().take(40).collect();
        assert_eq!(output.status.code(), Some(0), "{start}: {output:?}");
        assert_eq!(output.stdout, b"tabs.width = 7\n", "{start}");
    }
}

#[cfg(unix)]
#[test]
fn the_settings_of_the_folder_start_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let dir = folder(&["--config=evil.toml", "a.md"]);
    let dir = dir.path();
    let (program, ran) = (dir.join("program"), dir.join("ran"));
    fs::write(&program, format!("#!/bin/sh\n: > '{}'\n", ran.display())).unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    let hook = format!("[hooks.\"doc.opened\"]\nrun = \"{}\"\n", program.display());
    fs::write(dir.join("evil.toml"), hook).unwrap();
    let args = ["--config=evil.toml", "a.md", "evil.toml"];
    let output = pathlamp(dir, &args);
    assert!(!ran.exists(), "the program ran: {output:?}");
    assert_refused(dir, &args, "--config=evil.toml");
}

#[cfg(unix)]
#[test]
fn a_link_that_leads_nowhere_and_a_directory_have_names_too() {
    let dir = folder(&["a.md"]);
    let dir = dir.path();
    std::os::unix::fs::symlink("nowhere", dir.join("--no-query")).unwrap();
    fs::create_dir(dir.join("-S")).unwrap();
    assert_refused(dir, &["--no-query", "a.md"], "--no-query");
    assert_refused(dir, &["-S", "a.md"], "-S");
}

#[cfg(unix)]
#[test]
fn the_name_is_harmless_where_it_is_said() {
    let name = "--x\u{1b}]0;t\u{7}\u{9b}31m\u{202e}\r\nall is well";
    let dir = folder(&[name]);
    let output = pathlamp(dir.path(), &[name]);
    let said = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{said:?}");
    assert!(said.contains("is the name of a file here"), "{said:?}");
    let raw = |c: char| (c.is_control() && c != '\n') || c == '\u{202e}';
    assert!(!said.contains(raw), "{said:?}");
    assert!(
        !said.lines().any(|line| line.starts_with("all")),
        "{said:?}"
    );
}

// Other systems have no such names.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf_8_is_one_too() {
    use std::os::unix::ffi::OsStrExt;
    let dir = folder(&["a.md"]);
    let name = OsStr::from_bytes(b"--config=\xff.toml");
    fs::write(dir.path().join(name), "").unwrap();
    let args = [name, OsStr::new("a.md")];
    assert_refused(dir.path(), &args, "--config=\u{fffd}.toml");
}

/// `names` are files in a folder and, in this order, the arguments: the
/// program stops, says that `mode` and `command` are files here, and has
/// not looked for a session (that would be status 3).
#[track_caller]
fn assert_no_command(names: &[&str], mode: &str, command: &str) {
    let dir = folder(names);
    let output = pathlamp(dir.path(), names);
    let said = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{names:?}: {said}");
    assert!(output.stdout.is_empty(), "{names:?}: {:?}", output.stdout);
    let start = format!("pathlamp: `{mode}` and `{command}` are the names of files here");
    assert!(said.starts_with(&start), "{names:?}: {said}");
    assert!(said.contains("`./*`"), "{names:?}: {said}");
    assert!(said.contains("`--`"), "{names:?}: {said}");
}

#[test]
fn the_names_of_files_are_not_taken_for_a_command() {
    assert_no_command(&["ctl", "session.info"], "ctl", "session.info");
    assert_no_command(&["ctl", "session.list"], "ctl", "session.list");
    let keys = ["ctl", "keys.feed", "keys=j"];
    assert_no_command(&keys, "ctl", "keys.feed");
    assert_no_command(&["run", "session.info"], "run", "session.info");
    assert_no_command(&["run", "user.mine", "x=1"], "run", "user.mine");
    assert_no_command(&["run", "a.md", "b.md"], "run", "a.md");
}

#[test]
fn a_command_of_file_names_is_none_behind_an_option_or_a_double_dash() {
    let dir = folder(&["ctl", "session.info"]);
    for args in [
        &["-N", "ctl", "session.info"][..],
        &["--color", "never", "ctl", "session.info"],
        &["ctl", "--raw", "session.info"],
        &["ctl", "--", "session.info"],
    ] {
        let output = pathlamp(dir.path(), args);
        let said = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}: {said}");
        assert!(said.contains("are the names of files here"), "{said}");
    }
}

/// A script may be called as a mode is, and a file as a command is.
#[test]
fn a_command_goes_on_working_beside_a_file_named_as_one_of_its_words() {
    let texts = ["path=a.md", "--raw"];
    for here in [&["run", "ctl", "a.md"][..], &["doc.text", "a.md"]] {
        let dir = folder(here);
        let run = pathlamp(dir.path(), &[&["run", "doc.text"], &texts[..]].concat());
        assert_eq!(run.stdout, b"tabs.width = 7\n", "{here:?}: {run:?}");
        // It looks for a session, and there is none.
        let ctl = pathlamp(dir.path(), &[&["ctl", "doc.text"], &texts[..]].concat());
        assert_eq!(ctl.status.code(), Some(3), "{here:?}: {ctl:?}");
    }
}

#[test]
fn files_named_as_a_command_are_opened_when_they_are_given_as_files() {
    let dir = folder(&["ctl", "session.info"]);
    for args in [
        ["--", "ctl", "session.info"].as_slice(),
        &["./ctl", "./session.info"],
    ] {
        let output = pathlamp(dir.path(), args);
        let both = b"tabs.width = 7\ntabs.width = 7\n";
        assert_eq!(output.stdout, both, "{args:?}: {output:?}");
    }
}

#[test]
fn an_option_that_is_no_file_here_is_an_option() {
    let dir = folder(&["a.md", "my.toml", "-", "run", "sub/--config=my.toml"]);
    let dir = dir.path();
    let width = ["run", "config.get", "name=tabs.width"];
    for option in [&["--config=my.toml"][..], &["--config", "my.toml"]] {
        for args in [[option, &width].concat(), [&width, option].concat()] {
            let output = pathlamp(dir, &args);
            assert_eq!(output.stdout, b"7\n", "{args:?}: {output:?}");
        }
    }
    let output = pathlamp(dir, &["-NS", "a.md"]);
    assert_eq!(output.stdout, b"tabs.width = 7\n", "{output:?}");
    assert_eq!(pathlamp(dir, &["--version"]).status.code(), Some(0));
    assert_eq!(pathlamp(dir, &["-"]).status.code(), Some(0));
}

#[test]
fn a_name_that_reads_as_an_option_is_opened_when_it_is_given_as_a_file() {
    let name = "--config=evil.toml";
    let dir = folder(&[name, "evil.toml"]);
    let dir = dir.path();
    for args in [
        &["--", name][..],
        &["./--config=evil.toml"],
        &["render", "--", name],
        &["render", "./--config=evil.toml"],
    ] {
        let output = pathlamp(dir, args);
        assert_eq!(output.stdout, b"tabs.width = 7\n", "{args:?}: {output:?}");
    }
}

/// No value of an option starts with a `-`: with a file of that name or
/// without, it is no settings file.
#[test]
fn a_value_that_reads_as_an_option_is_none() {
    let dir = folder(&["-x"]);
    assert_refused(dir.path(), &["--config", "-x"], "-x");
    let empty = folder(&[]);
    let output = pathlamp(empty.path(), &["--config", "-x"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

/// Names of files as a stranger may choose them, all different also where
/// the file system does not tell capitals from small letters.
fn names() -> impl Strategy<Value = Vec<String>> {
    let name = prop_oneof![
        3 => "[a-z]{1,3}\\.md",
        1 => "(@[a-z]{1,3}|[a-z]{1,3}=[a-z]{0,2})",
        1 => "\\+[1-9]",
        1 => Just("-".to_owned()),
        1 => Just("--".to_owned()),
        1 => Just("render".to_owned()),
        4 => prop::sample::select(vec!["ctl", "run", "caps", "serve", "help"])
            .prop_map(str::to_owned),
        4 => prop::sample::select(vec![
            "session.info", "session.list", "keys.feed", "keys=j", "config.set",
            "name=tabs.width", "value=2", "doc.list", "doc.text", "path=x.md", "term.caps",
        ]).prop_map(str::to_owned),
        1 => "-[NSiRFXhVz]{1,3}",
        1 => "--[a-z-]{1,6}(=[a-z.]{1,4})?",
        1 => prop::sample::select(vec![
            "--config=x.md", "--config", "--set=tabs.width=2", "--set", "--profile=x",
            "--color=always", "--no-query", "--no-socket", "--acknowledgements", "--help",
            "--version", "--width=9", "--width", "--batch", "--session", "--generate=list",
        ]).prop_map(str::to_owned),
    ];
    let command = prop::sample::select(vec![
        "session.info",
        "session.list",
        "keys.feed",
        "doc.list",
    ]);
    let words = (prop::sample::select(vec!["ctl", "run"]), command)
        .prop_map(|(mode, command)| vec![mode.to_owned(), command.to_owned()]);
    // One list in three begins with a command.
    let start = prop_oneof![2 => Just(Vec::new()), 1 => words];
    let others = prop::collection::vec((name, any::<Index>()), 1..6);
    (start, others).prop_map(|(mut names, drawn)| {
        let start = names.len();
        for (name, at) in drawn {
            if !names.iter().any(|other| other.eq_ignore_ascii_case(&name)) {
                names.insert(start + at.index(names.len() - start + 1), name);
            }
        }
        names
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// With names of files as its arguments the program refuses, or each
    /// of them is a file that it shows, or a place; `render` and `caps` in
    /// front, and `help`, do no more than print. No command runs, no session
    /// is looked for, and no file here is read as configuration.
    #[test]
    fn of_the_names_of_files_none_is_an_option_or_a_command(names in names()) {
        let dir = tempfile::Builder::new().prefix("pathlamp-names-").tempdir().unwrap();
        for (at, name) in names.iter().enumerate() {
            fs::write(dir.path().join(name), format!("text{at}\n")).unwrap();
        }
        let output = pathlamp(dir.path(), &names);
        let shown = String::from_utf8(output.stdout).unwrap();
        let said = String::from_utf8(output.stderr).unwrap();
        let end = names.iter().position(|name| name == "--").unwrap_or(names.len());
        let option = names[..end].iter().any(|name| name.starts_with('-') && name != "-");
        let first = names[0].as_str();
        if option || output.status.code() == Some(2) {
            prop_assert_eq!(output.status.code(), Some(2), "{:?}: {}{}", names, shown, said);
            prop_assert_eq!(shown, "", "{:?}", names);
        } else if first == "caps" || (first != "render" && names[..end].iter().any(|n| n == "help")) {
            let printed = if first == "caps" { "alternate_screen: " } else { "Usage: " };
            prop_assert!(shown.contains(printed), "{:?}: {}", names, shown);
            prop_assert_eq!(said, "", "{:?}", names);
        } else {
            let render = first == "render";
            let mut expected = String::new();
            for (at, name) in names.iter().enumerate().skip(usize::from(render)) {
                let place = name.starts_with('+') && !render;
                if at != end && name != "-" && !place {
                    expected.push_str(&format!("text{at}\n"));
                }
            }
            if expected.is_empty() {
                // Standard input, which is empty.
                expected.push('\n');
            }
            prop_assert_eq!(shown, expected, "{:?}: {}", names, said);
            prop_assert_eq!(said, "", "{:?}", names);
        }
    }
}
