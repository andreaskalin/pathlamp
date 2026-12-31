//! What the tests of a project's own settings files share (story
//! project-files-looked-at-first): a project under a directory of its
//! own, what may be behind the name of such a file, and the program run
//! so that a read without end cannot hurt the machine.
//!
//! Every program is a child with a time limit, killed by its process id
//! and reaped, and on Linux with a limit on its address space, so that a
//! read of `/dev/zero` ends in an abort of the child. Nothing here reads
//! such a file in the test process. Every named pipe has a writer
//! waiting, a shell blocked in its open until somebody opens the pipe
//! for reading, which then leaves a marker: so an open shows.
#![allow(dead_code)]

use std::fs::{self, File};
use std::io::Write;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use pathlamp_ptytest::{Harness, Options, Size};
use serde_json::{Value, json};

use crate::common;

/// A program that has not ended by now is taken never to.
pub const LIMIT: Duration = Duration::from_secs(20);

/// How long the waiting writer of a pipe that was opened has to say so.
const NOTICE: Duration = Duration::from_millis(300);

/// The address space of a child on Linux, in KiB. An ordinary run needs
/// less than half.
const ADDRESS_SPACE: u32 = 600_000;

/// The size of a file that is far too large, in bytes. It is sparse.
pub const HUGE: u64 = 100_000_000;

pub struct Killed(pub Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What is behind the name of a settings file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Behind {
    /// A link to `/dev/zero`, which has no end. Linux only: elsewhere
    /// the child's address space has no limit.
    #[cfg(target_os = "linux")]
    Zero,
    /// A link to `/dev/tty`.
    Terminal,
    Pipe,
    LinkToPipe,
    /// An ordinary file of [`HUGE`] bytes that begins with the settings
    /// that were there.
    Huge,
    Directory,
    DanglingLink,
    LinkLoop,
}

impl Behind {
    /// What is there and is no file to read: it is left out with a
    /// message.
    pub const REFUSED: &[Behind] = &[
        #[cfg(target_os = "linux")]
        Behind::Zero,
        Behind::Terminal,
        Behind::Pipe,
        Behind::LinkToPipe,
        Behind::Huge,
    ];

    /// What cannot be opened as a file anyway.
    pub const NOTHING: &[Behind] = &[Behind::Directory, Behind::DanglingLink, Behind::LinkLoop];
}

/// How a program ended.
pub struct Ended {
    pub code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
}

impl Ended {
    /// The result, one JSON value, of a `pathlamp run` that succeeded.
    #[track_caller]
    pub fn result(&self) -> Value {
        assert_eq!(self.code, Some(0), "stderr: {}", self.stderr);
        serde_json::from_str(&self.stdout).unwrap_or_else(|e| panic!("{e}: {}", self.stdout))
    }

    /// Standard error has one line that names `path`, and only that one.
    #[track_caller]
    pub fn assert_names_once(&self, path: &Path) {
        let named = path.to_str().unwrap();
        let lines = self.stderr.lines().filter(|l| l.contains(named)).count();
        assert_eq!(
            lines, 1,
            "messages that name {named}, in stderr: {:?}",
            self.stderr
        );
    }
}

/// A directory `up` with the project `up/project`, which has `.git`.
pub struct Project {
    pub up: PathBuf,
    pub root: PathBuf,
    /// The waiting writers: the pipe, the marker and the shell.
    writers: Vec<(PathBuf, PathBuf, Killed)>,
    _temp: tempfile::TempDir,
    /// Outside the project: markers, targets of links, the output.
    beside: tempfile::TempDir,
}

impl Project {
    pub fn new() -> Project {
        let make = |prefix| tempfile::Builder::new().prefix(prefix).tempdir().unwrap();
        let (temp, beside) = (make("pl-pf-"), make("pl-pf-b-"));
        let up = fs::canonicalize(temp.path()).unwrap().join("up");
        let root = up.join("project");
        fs::create_dir_all(root.join(".git/info")).unwrap();
        Project {
            up,
            root,
            writers: Vec::new(),
            _temp: temp,
            beside,
        }
    }

    /// A path outside the project, for what a link leads to.
    pub fn beside(&self, name: &str) -> PathBuf {
        self.beside.path().join(name)
    }

    /// Writes `text` to `name`, relative to `up`.
    pub fn write(&self, name: &str, text: &str) {
        let path = self.up.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn pipe_at(&mut self, pipe: PathBuf) {
        let made = Command::new("mkfifo").arg(&pipe).status().unwrap();
        assert!(made.success());
        let marker = self.beside(&format!("marker-{}", self.writers.len()));
        let shell = common::command("/bin/sh")
            .args(["-c", ": > \"$1\"; : > \"$2\"", "sh"])
            .arg(&pipe)
            .arg(&marker)
            .stdin(Stdio::null())
            .spawn()
            .unwrap();
        self.writers.push((pipe, marker, Killed(shell)));
    }

    /// Puts `behind` in place of the file `name`, relative to `up`, if
    /// there is one. Gives its path.
    pub fn put(&mut self, name: &str, behind: Behind) -> PathBuf {
        let path = self.up.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        if behind == Behind::Huge {
            let file = File::options()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap();
            file.set_len(HUGE).unwrap();
            return path;
        }
        if path.exists() {
            fs::remove_file(&path).unwrap();
        }
        match behind {
            #[cfg(target_os = "linux")]
            Behind::Zero => symlink("/dev/zero", &path).unwrap(),
            Behind::Terminal => symlink("/dev/tty", &path).unwrap(),
            Behind::Pipe => self.pipe_at(path.clone()),
            Behind::LinkToPipe => {
                let pipe = self.beside(&format!("pipe-{}", self.writers.len()));
                self.pipe_at(pipe.clone());
                symlink(pipe, &path).unwrap();
            }
            Behind::Huge => unreachable!("written above"),
            Behind::Directory => fs::create_dir(&path).unwrap(),
            Behind::DanglingLink => symlink("nowhere", &path).unwrap(),
            Behind::LinkLoop => symlink(path.file_name().unwrap(), &path).unwrap(),
        }
        path
    }

    #[track_caller]
    pub fn assert_no_pipe_was_opened(&self) {
        if self.writers.is_empty() {
            return;
        }
        std::thread::sleep(NOTICE);
        let opened: Vec<_> = self
            .writers
            .iter()
            .filter(|(_, marker, _)| marker.exists())
            .map(|(pipe, ..)| pipe)
            .collect();
        assert!(opened.is_empty(), "opened: {opened:?}");
    }

    /// `pathlamp ARGS` in the project, with `input` on standard input.
    /// Panics when it has not ended within [`LIMIT`]. Its state and its
    /// cache are beside the project.
    #[track_caller]
    pub fn pathlamp(&self, args: &[&str], input: &str) -> Ended {
        self.pathlamp_at_home(args, input, None)
    }

    /// [`Project::pathlamp`] with the home directory `home`.
    #[track_caller]
    pub fn pathlamp_at_home(&self, args: &[&str], input: &str, home: Option<&Path>) -> Ended {
        self.pathlamp_within(LIMIT, args, input, home)
    }

    /// [`Project::pathlamp_at_home`] with a time limit of its own.
    #[track_caller]
    pub fn pathlamp_within(
        &self,
        most: Duration,
        args: &[&str],
        input: &str,
        home: Option<&Path>,
    ) -> Ended {
        let mut child = self.spawn(args, home);
        // A child that was ended by its limit has closed its input.
        let _ = child.0.stdin.take().unwrap().write_all(input.as_bytes());
        self.ended(child, args, Instant::now() + most)
    }

    /// `pathlamp ARGS` in the project, with a limit on its memory, whose
    /// output goes to the files `stdout` and `stderr` beside it.
    fn spawn(&self, args: &[&str], home: Option<&Path>) -> Killed {
        let limit = if cfg!(target_os = "linux") {
            format!("ulimit -c 0 && ulimit -v {ADDRESS_SPACE} && ")
        } else {
            String::new()
        };
        let (out, err) = (self.beside("stdout"), self.beside("stderr"));
        let mut command = common::command("/bin/sh");
        command
            .arg("-c")
            .arg(format!("{limit}exec \"$@\""))
            .args(["sh", env!("CARGO_BIN_EXE_pathlamp")])
            .args(args)
            .current_dir(&self.root)
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            // Never the reader's own, whatever the home directory is.
            .env("XDG_STATE_HOME", self.beside("state"))
            .env("XDG_CACHE_HOME", self.beside("cache"))
            .stdin(Stdio::piped())
            .stdout(File::create(&out).unwrap())
            .stderr(File::create(&err).unwrap());
        if let Some(home) = home {
            command.env("HOME", home);
        }
        Killed(command.spawn().unwrap())
    }

    /// How `child` ended. Panics when it has not by `give_up`.
    #[track_caller]
    fn ended(&self, mut child: Killed, args: &[&str], give_up: Instant) -> Ended {
        let status = loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                break status;
            }
            assert!(
                Instant::now() < give_up,
                "`pathlamp {}` did not end in time",
                args.join(" ")
            );
            std::thread::sleep(Duration::from_millis(5));
        };
        let text =
            |name| String::from_utf8_lossy(&fs::read(self.beside(name)).unwrap()).into_owned();
        Ended {
            code: status.code(),
            stdout: text("stdout"),
            stderr: text("stderr"),
        }
    }

    /// The results of `requests`, all from one session, and its standard
    /// error.
    #[track_caller]
    pub fn batch(&self, requests: &[(&str, Value)]) -> (Vec<Value>, Ended) {
        let input: String = (0..)
            .zip(requests)
            .map(|(id, (method, params)): (u32, _)| {
                let request =
                    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
                format!("{request}\n")
            })
            .collect();
        let ended = self.pathlamp(&["run", "--batch"], &input);
        assert_eq!(ended.code, Some(0), "stderr: {}", ended.stderr);
        let answers: Vec<Value> = ended
            .stdout
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(answers.len(), requests.len(), "{answers:?}");
        (answers, ended)
    }

    /// The result of the job that the last of `requests` starts, all from
    /// one session, which ends when the job has, and its standard error.
    #[track_caller]
    pub fn batch_with_job(&self, requests: &[(&str, Value)]) -> (Value, Ended) {
        let (mut results, ended) = self.batch_with_jobs(requests);
        (results.pop().unwrap(), ended)
    }

    /// The results of `requests`, one after the other from one session; of
    /// one that starts a job, that of the job.
    /// `job.wait` is an error in a batch while the job is running, so its
    /// state is asked for until it is another.
    #[track_caller]
    pub fn batch_with_jobs(&self, requests: &[(&str, Value)]) -> (Vec<Value>, Ended) {
        let args = ["run", "--batch"];
        let give_up = Instant::now() + LIMIT;
        let mut child = self.spawn(&args, None);
        let mut input = child.0.stdin.take().unwrap();
        let mut asked = 0;
        let mut ask = |method: &str, params: &Value| -> Value {
            let request =
                json!({"jsonrpc": "2.0", "id": asked, "method": method, "params": params});
            let sent = writeln!(input, "{request}");
            let answer = loop {
                let said = fs::read(self.beside("stdout")).unwrap();
                let said = String::from_utf8_lossy(&said);
                // The last line is whole when its ending is there.
                if let Some(line) = said.split_inclusive('\n').nth(asked)
                    && line.ends_with('\n')
                {
                    break serde_json::from_str::<Value>(line).unwrap();
                }
                assert!(
                    sent.is_ok() && Instant::now() < give_up,
                    "no answer to {request}: {}",
                    fs::read_to_string(self.beside("stderr")).unwrap()
                );
                std::thread::sleep(Duration::from_millis(5));
            };
            asked += 1;
            assert!(answer["error"].is_null(), "{answer}");
            answer["result"].clone()
        };
        let mut results = Vec::new();
        for (method, params) in requests {
            let mut result = ask(method, params);
            if result["state"] == "running" {
                let job = json!({ "job": result["job"] });
                while ask("job.status", &job)["state"] == "running" {
                    std::thread::sleep(Duration::from_millis(5));
                }
                result = ask("job.wait", &job);
            }
            results.push(result);
        }
        drop(input);
        let ended = self.ended(child, &args, give_up);
        assert_eq!(ended.code, Some(0), "stderr: {}", ended.stderr);
        (results, ended)
    }

    /// The viewer on `file`, relative to `up`, on a terminal of its own,
    /// which is what `/dev/tty` is to it.
    pub fn viewer(&self, file: &str) -> Harness {
        Harness::spawn(
            Path::new(env!("CARGO_BIN_EXE_pathlamp")),
            &["--no-socket", self.up.join(file).to_str().unwrap()],
            Size {
                cols: 200,
                rows: 12,
            },
            Options::default(),
        )
        .unwrap()
    }
}
