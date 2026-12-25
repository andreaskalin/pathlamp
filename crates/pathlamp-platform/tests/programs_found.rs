//! Programs are found on Windows as a shell finds them: by a name
//! without its extension, but never in the working directory. These
//! tests only exist on Windows, and run on the Windows CI job. The names
//! that are looked for are tested on every system in `program_names`.
#![cfg(windows)]

use std::ffi::{OsStr, OsString};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use pathlamp_platform::clipboard::find_on_path;
use pathlamp_platform::spawn::{self, Finished, Input, RunSpec, resolve};

/// How long a program may take, a first start on a busy runner included.
const DEADLINE: Duration = Duration::from_secs(60);

/// Says to a `child_*` test that a test above started it.
const CHILD: &str = "PROGRAMS_FOUND_CHILD";

/// This process's `PATH`.
fn real_path() -> OsString {
    std::env::var_os("PATH").expect("PATH is set")
}

/// A new directory `name` in `root`, with an empty file for each of
/// `files`: enough to be found, and never started.
fn dir_with(root: &Path, name: &str, files: &[&str]) -> PathBuf {
    let dir = root.join(name);
    fs::create_dir(&dir).unwrap();
    for file in files {
        fs::write(dir.join(file), "").unwrap();
    }
    dir
}

/// `path` in lower case: Windows does not tell the case of a file name.
fn lower(path: impl AsRef<Path>) -> String {
    path.as_ref().display().to_string().to_lowercase()
}

/// `program` is found in the directories `dirs` as the file `expected`,
/// by both lookups.
#[track_caller]
fn assert_found(program: &str, dirs: &[&Path], expected: &Path) {
    let path = std::env::join_paths(dirs).unwrap();
    for found in [
        resolve(program, None, Some(&path)),
        find_on_path(program, &path),
    ] {
        assert_eq!(found.map(lower), Some(lower(expected)), "{program}");
    }
}

/// `command`'s output, within the deadline.
fn output_of(command: &mut Command) -> Output {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(child.wait_with_output()));
    receiver
        .recv_timeout(DEADLINE)
        .expect("the command did not end in time")
        .unwrap()
}

/// This test executable, to run the ignored test `role`.
fn child(role: &str) -> Command {
    let mut command = Command::new(std::env::current_exe().unwrap());
    command
        .args([role, "--exact", "--ignored", "--nocapture"])
        .env(CHILD, "1");
    command
}

/// What `program`, found already, ends with, within the deadline.
fn finish(program: PathBuf, args: &[&str], env: &[(&str, &OsStr)]) -> Result<Finished, String> {
    let mut running = spawn::run(RunSpec {
        program,
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
        env: env
            .iter()
            .map(|(name, value)| (name.into(), Some((*value).to_owned())))
            .collect(),
        stdin: Input::Closed,
        stdout: spawn::Output::Capture,
        stderr: spawn::Output::Capture,
        limit: 1 << 16,
        own_group: true,
    })
    .map_err(|error| error.to_string())?;
    if !running.wait_timeout(DEADLINE).unwrap() {
        let _ = running.kill(Duration::from_secs(1));
        panic!("the program did not end in time");
    }
    Ok(running.wait().unwrap())
}

// The real programs.

#[test]
fn notepad_and_git_are_found_on_the_real_path() {
    let path = real_path();
    for name in ["notepad", "git"] {
        let found = resolve(name, None, Some(&path))
            .unwrap_or_else(|| panic!("`{name}` is not found on {path:?}"));
        assert!(found.is_absolute() && found.is_file(), "{found:?}");
        assert_eq!(
            lower(found.with_extension("")),
            lower(found.with_file_name(name))
        );
        assert_eq!(find_on_path(name, &path), Some(found));
    }
    // A name with its extension, as the clipboard's.
    assert!(find_on_path("clip.exe", &path).is_some());
}

#[test]
fn the_git_that_is_found_is_one_that_runs() {
    let git = resolve("git", None, Some(&real_path())).expect("`git` is found");
    let finished = finish(git, &["--version"], &[]).unwrap();
    assert_eq!(finished.code, Some(0), "{finished:?}");
    let said = String::from_utf8_lossy(&finished.stdout.bytes);
    assert!(said.starts_with("git version"), "{said}");
}

// The order.

#[test]
fn a_directory_is_searched_for_every_name_before_the_next() {
    let temp = tempfile::tempdir().unwrap();
    let first = dir_with(temp.path(), "first", &["tool.cmd"]);
    let second = dir_with(temp.path(), "second", &["tool.com", "tool.exe"]);
    assert_found("tool", &[&first, &second], &first.join("tool.cmd"));
    assert_found("tool", &[&second, &first], &second.join("tool.com"));
    assert_found("tool.exe", &[&first, &second], &second.join("tool.exe"));
}

#[test]
fn a_file_without_an_extension_and_a_folder_are_passed_over() {
    let temp = tempfile::tempdir().unwrap();
    let dir = dir_with(temp.path(), "bin", &["code", "code.cmd", "script"]);
    fs::create_dir(dir.join("code.exe")).unwrap();
    assert_found("code", &[&dir], &dir.join("code.cmd"));
    assert_eq!(resolve("script", None, Some(dir.as_os_str())), None);
    assert_eq!(find_on_path("script", dir.as_os_str()), None);
}

#[test]
fn a_program_given_with_its_directory_is_found_without_its_extension() {
    let temp = tempfile::tempdir().unwrap();
    let dir = dir_with(temp.path(), "tools", &["nvim", "nvim.exe", "script"]);
    let given = |name: &str| dir.join(name).display().to_string();
    let expected = Some(lower(dir.join("nvim.exe")));
    for name in ["nvim", "nvim.exe"] {
        assert_eq!(resolve(&given(name), None, None).map(lower), expected);
    }
    // In the home directory as well.
    let found = resolve("~/nvim", Some(&dir), None).expect("`~/nvim` is found");
    assert_eq!(
        fs::canonicalize(found).unwrap(),
        fs::canonicalize(dir.join("nvim.exe")).unwrap()
    );
    assert_eq!(resolve(&given("script"), None, None), None);
}

// The environment's `PATHEXT`.

#[test]
fn pathext_is_the_environment_s() {
    let temp = tempfile::tempdir().unwrap();
    let dir = dir_with(temp.path(), "bin", &["cl-tool.exe", "cl-tool.cmd"]);
    for (pathext, expected) in [
        (Some(".CMD;.EXE"), "cl-tool.cmd"),
        (Some(".JS;.EXE"), "cl-tool.exe"),
        (None, "cl-tool.exe"),
    ] {
        let mut command = child("child_finds_cl_tool");
        command.env("PATH", &dir).env_remove("PATHEXT");
        if let Some(pathext) = pathext {
            command.env("PATHEXT", pathext);
        }
        let output = output_of(&mut command);
        let said = String::from_utf8_lossy(&output.stdout).to_lowercase();
        assert!(
            said.contains(&format!("found: {expected}")),
            "PATHEXT {pathext:?}: {said}"
        );
    }
}

#[test]
#[ignore = "a child of the tests above"]
fn child_finds_cl_tool() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let found = resolve("cl-tool", None, Some(&real_path()));
    let name = found.as_deref().and_then(Path::file_name);
    println!("\nfound: {}", name.unwrap_or_default().display());
}

// Never the working directory.

#[test]
fn a_program_in_the_working_directory_is_not_found() {
    let temp = tempfile::tempdir().unwrap();
    let dir = dir_with(temp.path(), "here", &["cl-here.cmd", "cl-here.exe"]);
    dir_with(&dir, "sub", &["cl-here.cmd", "cl-here.exe"]);
    let output = output_of(child("child_looks_in_its_working_directory").current_dir(&dir));
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
#[ignore = "a child of the test above"]
fn child_looks_in_its_working_directory() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let here = std::env::current_dir().unwrap();
    let text = here.to_str().unwrap();
    let (drive, rooted) = text.split_at(2);
    assert!(drive.ends_with(':') && rooted.starts_with('\\'), "{text}");
    let real = real_path();
    let relative = [
        OsString::new(),
        ".".into(),
        "sub".into(),
        // The drive's working directory, and a path on no drive.
        drive.into(),
        rooted.into(),
        // Entries that are empty among real ones.
        [OsStr::new(";;.;"), &real, OsStr::new(";")]
            .into_iter()
            .collect(),
    ];
    for path in &relative {
        for name in ["cl-here", "cl-here.cmd"] {
            assert_eq!(resolve(name, None, Some(path)), None, "{path:?}");
            assert_eq!(find_on_path(name, path), None, "{path:?}");
        }
    }
    for extension in ["", ".cmd"] {
        for given in [
            r".\cl-here".to_owned(),
            r"sub\cl-here".to_owned(),
            "sub/cl-here".to_owned(),
            format!("{drive}cl-here"),
            format!(r"{rooted}\cl-here"),
        ] {
            let given = format!("{given}{extension}");
            assert_eq!(resolve(&given, None, Some(&real)), None, "{given}");
        }
    }
    // The control: the same file by its directory's absolute path.
    assert_found("cl-here", &[&here], &here.join("cl-here.exe"));
}

// A `.cmd` and its arguments.

/// An editor `cl-editor.cmd` that writes its first two arguments, each
/// between quotes on a line of its own, to the file `args` beside it;
/// and `clmark.cmd`, which no test means to run: it leaves the file
/// `marker`.
struct CmdEditor {
    bin: PathBuf,
    /// `PATH` with `bin` first, and the system's programs.
    path: OsString,
    _temp: tempfile::TempDir,
}

/// A variable whose value, put into a command line, ends the quotes
/// around it and runs `clmark`.
const EVIL: (&str, &str) = ("CL_EVIL", "\"&clmark&\"");

impl CmdEditor {
    fn new() -> CmdEditor {
        let temp = tempfile::tempdir().unwrap();
        let bin = dir_with(temp.path(), "bin", &[]);
        fs::write(
            bin.join("cl-editor.cmd"),
            "@echo off\r\n\
             >\"%~dp0args\" echo \"%~1\"\r\n\
             >>\"%~dp0args\" echo \"%~2\"\r\n",
        )
        .unwrap();
        fs::write(
            bin.join("clmark.cmd"),
            "@echo off\r\n>\"%~dp0marker\" echo ran\r\n",
        )
        .unwrap();
        let path = [bin.as_os_str(), OsStr::new(";"), &real_path()]
            .into_iter()
            .collect();
        CmdEditor {
            bin,
            path,
            _temp: temp,
        }
    }

    /// Finds the editor by its name without the extension and runs it
    /// with the arguments `+1` and `arg`.
    fn run(&self, arg: &str) -> Result<Finished, String> {
        let program = resolve("cl-editor", None, Some(&self.path)).expect("`cl-editor` is found");
        let env = [("PATH", self.path.as_os_str()), (EVIL.0, EVIL.1.as_ref())];
        finish(program, &["+1", arg], &env)
    }

    /// Takes away what the last run left: the lines of `args`, and
    /// whether `clmark` ran.
    fn take(&self) -> (Vec<String>, bool) {
        let args = self.bin.join("args");
        let lines = fs::read_to_string(&args).unwrap_or_default();
        let _ = fs::remove_file(args);
        let ran = fs::remove_file(self.bin.join("marker")).is_ok();
        (lines.lines().map(str::to_owned).collect(), ran)
    }
}

#[test]
fn a_cmd_editor_gets_a_file_name_whole_and_nothing_else_runs() {
    let editor = CmdEditor::new();
    for name in [
        "plain.md",
        "with a space.md",
        "a&clmark&b.md",
        "a & clmark & b.md",
        "%PATH%.md",
        "%CL_EVIL%.md",
        "100% & %CL_EVIL% more%.md",
        "a^b ^&clmark^& ^^.md",
        "wow! !PATH! !CL_EVIL!.md",
        "(a) & (clmark).md",
        "a,b;c=d.md",
        "it's `clmark` $(clmark).md",
    ] {
        let file = format!(r"C:\work\{name}");
        let outcome = editor.run(&file);
        let (args, ran) = editor.take();
        assert!(!ran, "{name}: `clmark` ran");
        let finished = outcome.unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(finished.code, Some(0), "{name}: {finished:?}");
        assert_eq!(args, ["\"+1\"".to_owned(), format!("\"{file}\"")], "{name}");
    }
}

/// What no file name on Windows holds, but an argument may.
#[test]
fn quotes_and_line_ends_run_nothing_or_are_refused_with_a_reason() {
    let editor = CmdEditor::new();
    for arg in [
        "\"&clmark&\"",
        "a\" & clmark & \"b",
        "a\\\"&clmark&\\\"b",
        "\"%CL_EVIL%",
        "a\r\nclmark",
        "a\nclmark\n",
        "a&clmark&\\",
    ] {
        let outcome = editor.run(arg);
        println!("{arg:?}: {outcome:?}");
        let (_, ran) = editor.take();
        assert!(!ran, "{arg:?}: `clmark` ran");
        if let Err(reason) = outcome {
            assert!(
                reason.contains("cl-editor") && !reason.trim_end().ends_with(':'),
                "{arg:?} is refused without a reason: {reason}"
            );
        }
    }
}

/// The control of the two tests above: the same names on a command line
/// that nobody quoted do run `clmark`, and leave its marker.
#[test]
fn unquoted_the_same_names_do_run_the_marker_s_script() {
    use std::os::windows::process::CommandExt;

    let editor = CmdEditor::new();
    for line in [
        "/d /c cl-editor.cmd +1 a&clmark&b.md",
        "/d /c cl-editor.cmd +1 \"%CL_EVIL%.md\"",
    ] {
        let mut command = Command::new("cmd.exe");
        command
            .raw_arg(line)
            .env("PATH", &editor.path)
            .env(EVIL.0, EVIL.1);
        let output = output_of(&mut command);
        let (_, ran) = editor.take();
        assert!(ran, "{line}: `clmark` did not run: {output:?}");
    }
}
