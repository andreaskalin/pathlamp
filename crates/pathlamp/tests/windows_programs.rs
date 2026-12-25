//! The programs that pathlamp starts by name on Windows, on the built
//! binary. These tests only exist on Windows, and run on the Windows CI
//! job. An editor needs a terminal, so those tests run the viewer in a
//! pseudo-console; the real Notepad is never on their `PATH`, since it
//! would wait for its reader for ever.
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::thread;

use pathlamp_ptytest::{Harness, Screen};
use pseudo_console::{
    DEADLINE, PATHLAMP, after, plain, start, type_keys, wait, wait_shell_end, wait_text,
};

/// A variable whose value, put into a command line, ends the quotes
/// around it and runs `clmark`.
const EVIL: (&str, &str) = ("CL_EVIL", "\"&clmark&\"");

/// A document, a configuration that binds `E` to `user.open_editor`,
/// and the directory `bin`, the only one on the viewer's `PATH`.
struct Desk {
    dir: PathBuf,
    document: PathBuf,
    _temp: tempfile::TempDir,
}

impl Desk {
    /// With the document's file name `name`.
    fn new(name: &str) -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-prog-")
            .tempdir()
            .unwrap();
        let dir = temp.path().to_owned();
        for sub in ["bin", "docs"] {
            fs::create_dir(dir.join(sub)).unwrap();
        }
        let document = dir.join("docs").join(name);
        fs::write(&document, "# Title\n\nthe text\n").unwrap();
        fs::write(
            dir.join("config.toml"),
            "[keys.document]\n\"E\" = \"user.open_editor\"\n",
        )
        .unwrap();
        // What no test means to run.
        fs::write(
            dir.join("bin").join("clmark.cmd"),
            "@echo off\r\n>\"%~dp0marker\" echo ran\r\n",
        )
        .unwrap();
        Desk {
            dir,
            document,
            _temp: temp,
        }
    }

    fn bin(&self, name: &str) -> PathBuf {
        self.dir.join("bin").join(name)
    }

    /// An editor `bin\<name>.cmd` that writes its first two arguments,
    /// each between quotes on a line of its own, to `bin\args`, and then
    /// waits for Enter.
    fn editor(&self, name: &str) {
        fs::write(
            self.bin(&format!("{name}.cmd")),
            "@echo off\r\n\
             >\"%~dp0args\" echo \"%~1\"\r\n\
             >>\"%~dp0args\" echo \"%~2\"\r\n\
             set /p \"key=editor-ready\"\r\n",
        )
        .unwrap();
    }

    /// The viewer on the document, with `env` added.
    #[track_caller]
    fn view(&self, env: &[(&str, &str)]) -> Harness {
        let bin = self.dir.join("bin");
        let system = std::env::var("SystemRoot").unwrap();
        let mut all = vec![
            ("PATH", bin.to_str().unwrap()),
            ("SystemRoot", system.as_str()),
            EVIL,
        ];
        all.extend(env);
        let config = self.dir.join("config.toml");
        let args = [
            "--config",
            config.to_str().unwrap(),
            self.document.to_str().unwrap(),
        ];
        let terminal = start(&args, &all, None);
        wait(&terminal, "the document", opened);
        terminal
    }

    /// Types `E`; the arguments the editor got, without their quotes,
    /// once it has ended and the viewer is drawn again. Nothing else has
    /// run.
    #[track_caller]
    fn edit(&self, terminal: &Harness) -> [String; 2] {
        type_keys(terminal, "E");
        wait_text(terminal, "editor-ready");
        type_keys(terminal, "\r");
        wait(terminal, "the viewer drawn again", |screen| {
            !screen.contains("editor-ready") && opened(screen)
        });
        type_keys(terminal, "q");
        let screen = wait_shell_end(terminal);
        assert_eq!(after(&screen, "status:"), "0", "{screen}");
        assert!(!self.bin("marker").exists(), "`clmark` ran");
        let text = fs::read_to_string(self.bin("args")).unwrap();
        let args: Vec<String> = text
            .lines()
            .map(|line| {
                let inner = line.strip_prefix('"').and_then(|l| l.strip_suffix('"'));
                inner.unwrap_or_else(|| panic!("{text}")).to_owned()
            })
            .collect();
        args.try_into().unwrap_or_else(|_| panic!("{text}"))
    }
}

/// The document is on the screen.
fn opened(screen: &Screen) -> bool {
    screen.contains("# Title") && screen.contains("the text")
}

/// `given` names the file `expected`, whole, as people write a path:
/// not every program takes the extended form (`\\?\C:\...`).
#[track_caller]
fn assert_plain_path(given: &str, expected: &Path) {
    assert_eq!(given, plain(expected));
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

// An editor that is a `.cmd`.

#[test]
fn a_cmd_editor_named_without_its_extension_gets_the_document_s_name_whole() {
    use std::os::windows::process::CommandExt;

    let desk = Desk::new("a &clmark& %CL_EVIL% ^ !PATH! b.md");
    desk.editor("cl-editor");
    let terminal = desk.view(&[("VISUAL", "cl-editor")]);
    let [line, file] = desk.edit(&terminal);
    assert_eq!(line, "+1");
    assert_plain_path(&file, &desk.document);

    // The control: unquoted, such a name does run `clmark`.
    let mut command = Command::new("cmd.exe");
    command
        .raw_arg("/d /c cl-editor.cmd a&clmark&b.md")
        .env("PATH", desk.dir.join("bin"));
    let output = output_of(&mut command);
    assert!(desk.bin("marker").exists(), "{output:?}");
}

// The default editor.

#[test]
fn with_neither_visual_nor_editor_set_the_notepad_on_path_opens_the_document() {
    let desk = Desk::new("doc.md");
    desk.editor("notepad");
    // The harness gives the viewer no variable but its own and these.
    let terminal = desk.view(&[]);
    let [file, more] = desk.edit(&terminal);
    assert_plain_path(&file, &desk.document);
    assert_eq!(more, "", "Notepad takes a file and no position");
}

// Git.

/// Git's own variables: the repository and the configuration are the
/// test's.
fn with_own_git(command: &mut Command, home: &Path) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_uppercase().starts_with("GIT_") {
            command.env_remove(name);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env_remove("XDG_CONFIG_HOME");
}

#[test]
fn git_blame_answers_in_a_repository() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().join("home");
    let repo = temp.path().join("repo");
    for dir in [&home, &repo] {
        fs::create_dir(dir).unwrap();
    }
    let file = repo.join("notes.txt");
    fs::write(&file, "one\ntwo\nthree\n").unwrap();
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        with_own_git(&mut command, &home);
        command
            .args([
                "-c",
                "user.name=Alice",
                "-c",
                "user.email=alice@example.com",
            ])
            .args(args)
            .current_dir(&repo);
        let output = output_of(&mut command);
        assert!(output.status.success(), "git {args:?}: {output:?}");
    };
    git(&["init", "-q"]);
    git(&["add", "notes.txt"]);
    git(&["commit", "-q", "-m", "Add notes"]);

    let mut command = Command::new(PATHLAMP);
    with_own_git(&mut command, &home);
    // Never the configuration of the machine that runs the tests.
    command.env("APPDATA", home.join("appdata"));
    // Not in the repository: the file's directory is what counts.
    command.current_dir(&home).args([
        "run",
        "git.blame",
        &format!("path={}", file.display()),
        "--wait",
    ]);
    let output = output_of(&mut command);
    assert!(output.status.success(), "{output:?}");
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["kind"], "blame", "{result}");
    assert_eq!(result["blocks"], 3, "{result}");
    let blamed = result["path"].as_str().unwrap();
    assert_plain_path(blamed.strip_prefix("git:blame:").unwrap(), &file);
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
