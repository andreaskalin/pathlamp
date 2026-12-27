//! What the tests of "asking git about a file runs nothing of the
//! project's" share: a sandbox with its own home, state and `PATH`,
//! projects whose git configuration names a program, and a `pathlamp`
//! session that is asked about them over its socket.
//!
//! **The program** such a configuration names makes an empty file in the
//! sandbox and ends with 1; it does nothing else. [`Sandbox::ran`] says
//! which of them have run.
//!
//! **A project** ([`Project`]) has `README.md` ([`README`]) and
//! `below/f.txt` ([`BELOW`]) in one commit of `Mallory`'s, and
//! `.gitattributes` that give both the filter and the diff driver `f`. In
//! the work tree a line of each is changed, the size kept, so that git
//! must look at the content. It comes in three forms ([`Form`]).
//!
//! No git here reads the configuration of the machine: `HOME` and the
//! `XDG_*` directories are in the sandbox, `GIT_CONFIG_GLOBAL` names a
//! file there, and `GIT_CONFIG_SYSTEM` is `/dev/null`.
#![allow(dead_code)]

use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStringExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime};

use pathlamp_platform::ipc::Stream;
use serde_json::{Value, json};

use crate::common;
use crate::git_support::clear_git_variables;

pub const TIMEOUT: Duration = Duration::from_secs(20);

/// `README.md` as committed, and as it is in the work tree.
pub const README: [&str; 2] = ["one\ntwo\n", "one\nTWO\n"];

/// `below/f.txt` as committed, and as it is in the work tree.
pub const BELOW: [&str; 2] = ["alpha\nbeta\n", "alpha\nBETA\n"];

/// The files of a project that are asked about: at its root and below,
/// each with its two texts.
pub const FILES: [(&str, [&str; 2]); 2] = [("README.md", README), ("below/f.txt", BELOW)];

/// The variables that name a program for git to run.
pub const PROGRAM_VARIABLES: [&str; 8] = [
    "GIT_EXTERNAL_DIFF",
    "GIT_PAGER",
    "GIT_SSH_COMMAND",
    "GIT_SSH",
    "GIT_ASKPASS",
    "GIT_PROXY_COMMAND",
    "GIT_EDITOR",
    "GIT_SEQUENCE_EDITOR",
];

/// What more of the environment could reach a git of these tests.
const REMOVED: [&str; 12] = [
    "GIT_CONFIG_COUNT",
    "GIT_CONFIG_PARAMETERS",
    "GIT_CONFIG_NOSYSTEM",
    "GIT_ALLOW_PROTOCOL",
    "GIT_NO_LAZY_FETCH",
    "SSH_ASKPASS",
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "all_proxy",
    "ALL_PROXY",
    "GIT_EXEC_PATH",
];

pub struct Sandbox {
    base: PathBuf,
    _temp: tempfile::TempDir,
}

impl Sandbox {
    pub fn new() -> Sandbox {
        let temp = common::scratch("pg-gs-", "/run/pathlamp/t1.sock");
        let base = fs::canonicalize(temp.path()).unwrap();
        for sub in ["home", "run", "elsewhere", "bin", "ran", "calls"] {
            fs::create_dir(base.join(sub)).unwrap();
        }
        fs::write(base.join("reader.gitconfig"), "").unwrap();
        Sandbox { base, _temp: temp }
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    /// The reader's own (global) git configuration.
    pub fn reader_config(&self) -> PathBuf {
        self.base.join("reader.gitconfig")
    }

    fn isolate<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        clear_git_variables(command);
        for name in REMOVED.iter().chain(&PROGRAM_VARIABLES) {
            command.env_remove(name);
        }
        command
            .env("HOME", self.base.join("home"))
            .env("XDG_RUNTIME_DIR", self.base.join("run"))
            .env("XDG_CONFIG_HOME", self.base.join("home/config"))
            .env("XDG_STATE_HOME", self.base.join("home/state"))
            .env("XDG_CACHE_HOME", self.base.join("home/cache"))
            .env("GIT_CONFIG_GLOBAL", self.reader_config())
            .env("GIT_CONFIG_SYSTEM", "/dev/null")
            .env("LC_ALL", "C")
    }

    /// Runs git in `dir` as `who`, with no configuration but the
    /// repository's, which must succeed; its stdout, without the final
    /// newline.
    pub fn git_as(&self, who: &str, dir: &Path, args: &[&str]) -> String {
        let mut command = Command::new("git");
        let output = self
            .isolate(&mut command)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_AUTHOR_NAME", who)
            .env("GIT_AUTHOR_EMAIL", "who@example.com")
            .env("GIT_COMMITTER_NAME", who)
            .env("GIT_COMMITTER_EMAIL", "who@example.com")
            .env("GIT_TERMINAL_PROMPT", "0")
            .arg("-C")
            .arg(dir)
            .args(["-c", "protocol.file.allow=always"])
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {args:?} in {}: {}",
            dir.display(),
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8_lossy(&output.stdout)
            .trim_end_matches('\n')
            .to_owned()
    }

    /// Runs git in `dir` as the reader, `Alice`.
    pub fn git(&self, dir: &Path, args: &[&str]) -> String {
        self.git_as("Alice", dir, args)
    }

    /// A repository of `who`'s in `dir`, all that is in it committed; the
    /// commit's full id.
    pub fn commit_all(&self, who: &str, dir: &Path) -> String {
        if !dir.join(".git").exists() {
            self.git_as(who, dir, &["init", "-q", "-b", "main"]);
        }
        self.git_as(who, dir, &["add", "-A", "-f"]);
        self.git_as(who, dir, &["commit", "-q", "-m", "All of it"]);
        self.git(dir, &["rev-parse", "HEAD"])
    }

    /// The program `name`: it makes a marker file and ends with 1.
    pub fn program(&self, name: &str) -> PathBuf {
        self.script(name, "exit 1")
    }

    /// The program `name` of the reader's: it makes a marker file and
    /// passes on what it is given, as a filter that changes nothing.
    pub fn passing_program(&self, name: &str) -> PathBuf {
        self.script(name, "exec cat")
    }

    fn script(&self, name: &str, then: &str) -> PathBuf {
        let program = self.base.join("bin").join(name);
        let marker = self.base.join("ran").join(name);
        executable(
            &program,
            &format!("#!/bin/sh\n: > '{}'\n{then}\n", marker.display()),
        );
        program
    }

    /// The names of the programs that have run since [`Sandbox::forget`].
    pub fn ran(&self) -> Vec<String> {
        names_in(&self.base.join("ran"))
    }

    /// Forgets which programs have run.
    pub fn forget(&self) {
        for name in self.ran() {
            fs::remove_file(self.base.join("ran").join(name)).unwrap();
        }
    }

    /// A `git` in the sandbox's `bin` that writes down how it was called
    /// ([`Sandbox::calls`]) and calls the real one. With `old` it is a
    /// git that does not know `safe.bareRepository`: the setting never
    /// reaches the real one.
    pub fn fake_git(&self, old: bool) {
        let forget = if old {
            "n=$#\n\
             while [ $n -gt 0 ]; do\n\
               a=$1; shift; n=$((n-1))\n\
               if [ \"$a\" = -c ] && [ $n -gt 0 ]; then\n\
                 case $1 in safe.[bB]are[rR]epository=*) shift; n=$((n-1)); continue;; esac\n\
               fi\n\
               set -- \"$@\" \"$a\"\n\
             done\n\
             i=0\n\
             while [ $i -lt ${GIT_CONFIG_COUNT:-0} ]; do\n\
               eval \"key=\\$GIT_CONFIG_KEY_$i\"\n\
               case $key in safe.[bB]are[rR]epository) eval \"export GIT_CONFIG_VALUE_$i=all\";; esac\n\
               i=$((i+1))\n\
             done\n"
        } else {
            ""
        };
        executable(
            &self.base.join("bin/git"),
            &format!(
                "#!/bin/sh\n\
                 {{ for a in \"$@\"; do printf 'arg %s\\n' \"$a\"; done; env | grep '^GIT_' | sed 's/^/env /'; }} \
                 > '{calls}/'$$\n\
                 {forget}\
                 exec '{real}' \"$@\"\n",
                calls = self.base.join("calls").display(),
                real = real_git().display(),
            ),
        );
    }

    /// A `git` in the sandbox's `bin` that cannot say what is configured:
    /// `git config` ends with 1; everything else is the real one's.
    pub fn git_without_config(&self) {
        executable(
            &self.base.join("bin/git"),
            &format!(
                "#!/bin/sh\n\
                 for a in \"$@\"; do [ \"$a\" = config ] && exit 1; done\n\
                 exec '{}' \"$@\"\n",
                real_git().display()
            ),
        );
    }

    /// How the fake git was called: for each call its arguments as lines
    /// `arg <argument>` and git's variables in its environment as lines
    /// `env <name>=<value>`.
    pub fn calls(&self) -> Vec<String> {
        let dir = self.base.join("calls");
        names_in(&dir)
            .iter()
            .map(|name| String::from_utf8_lossy(&fs::read(dir.join(name)).unwrap()).into_owned())
            .collect()
    }

    fn pathlamp(&self, args: &[&str]) -> Command {
        let mut command = common::pathlamp();
        self.isolate(&mut command)
            .args(args)
            .current_dir(self.base.join("elsewhere"))
            .env(
                "PATH",
                format!(
                    "{}:{}",
                    self.base.join("bin").display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            )
            .env_remove("PATHLAMP_ROOT")
            .env_remove("PATHLAMP_SOCKET")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }
}

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The real `git` on this process's `PATH`.
fn real_git() -> PathBuf {
    let path = std::env::var_os("PATH").expect("PATH is set");
    std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|candidate| candidate.is_file())
        .expect("git on PATH")
}

/// Appends to the git configuration `file`, `{P}` standing for `program`
/// and `{D}` for the directory of `file`.
pub fn configure(file: &Path, lines: &str, program: &Path) {
    let mut text = fs::read(file).unwrap_or_default();
    let lines = lines
        .replace("{P}", &program.display().to_string())
        .replace("{D}", &file.parent().unwrap().display().to_string());
    text.extend_from_slice(b"\n");
    text.extend_from_slice(lines.as_bytes());
    text.extend_from_slice(b"\n");
    fs::write(file, text).unwrap();
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A `.keep` in every empty directory, since git keeps no empty ones.
fn keep_empty_directories(dir: &Path) {
    let entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    if entries.is_empty() {
        fs::write(dir.join(".keep"), "").unwrap();
    }
    for entry in entries {
        if entry.is_dir() && !entry.is_symlink() {
            keep_empty_directories(&entry);
        }
    }
}

/// What a project's git configuration has beside the plain one.
#[derive(Clone, Copy)]
pub struct Setting {
    pub name: &'static str,
    /// Lines for the repository's `config`, as [`configure`] takes them.
    pub config: &'static str,
    /// Another file of the repository's directory, by its path in it, and
    /// its lines.
    pub file: Option<(&'static str, &'static str)>,
    /// What is done with the repository's directory besides.
    pub also: Option<fn(&Sandbox, &Path)>,
}

/// A setting that is lines of `config` only.
pub const fn lines(name: &'static str, config: &'static str) -> Setting {
    Setting {
        name,
        config,
        file: None,
        also: None,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Form {
    /// The directory `docs/` of a repository of `Bob`'s that the reader
    /// has cloned: the files of the project, and among them those of a
    /// bare repository.
    BareInAClone,
    /// The same directory, in no repository.
    Bare,
    /// A folder as from an archive, with its `.git`.
    Unpacked,
}

pub struct Project {
    /// The directory that holds `README.md`.
    pub root: PathBuf,
    /// The work tree whose git is to answer; `None` when no repository
    /// is.
    pub work_tree: Option<PathBuf>,
    /// The commit of the project's own repository.
    pub own_head: String,
    /// The commit of the repository that is to answer.
    pub head: String,
}

impl Project {
    /// The project `name` in the form `form`, with `setting`.
    pub fn new(sandbox: &Sandbox, name: &str, form: Form, setting: &Setting) -> Project {
        let program = sandbox.program("evil");
        let author = sandbox.base().join(format!("{name}.author"));
        fs::create_dir_all(author.join("below")).unwrap();
        for (file, text) in FILES {
            fs::write(author.join(file), text[0]).unwrap();
        }
        fs::write(
            author.join(".gitattributes"),
            "*.md filter=f diff=f\n*.txt filter=f diff=f\n",
        )
        .unwrap();
        let own_head = sandbox.commit_all("Mallory", &author);
        let hostile = |repository: &Path| {
            configure(&repository.join("config"), setting.config, &program);
            if let Some((file, lines)) = setting.file {
                fs::create_dir_all(repository.join(file).parent().unwrap()).unwrap();
                configure(&repository.join(file), lines, &program);
            }
            if let Some(also) = setting.also {
                also(sandbox, repository);
            }
        };
        let mut head = own_head.clone();
        let (root, work_tree) = match form {
            Form::Unpacked => {
                let root = sandbox.base().join(name);
                copy_tree(&author, &root);
                hostile(&root.join(".git"));
                (root.clone(), Some(root))
            }
            Form::Bare => {
                let root = sandbox.base().join(name);
                bare(&author, &root);
                hostile(&root);
                (root, None)
            }
            Form::BareInAClone => {
                let published = sandbox.base().join(format!("{name}.published"));
                bare(&author, &published.join("docs"));
                hostile(&published.join("docs"));
                fs::write(published.join("top.txt"), "top\n").unwrap();
                symlink("docs/below", published.join("linked")).unwrap();
                keep_empty_directories(&published);
                head = sandbox.commit_all("Bob", &published);
                let clone = sandbox.base().join(name);
                sandbox.git(
                    sandbox.base(),
                    &["clone", "-q", &published.display().to_string(), name],
                );
                (clone.join("docs"), Some(clone))
            }
        };
        let project = Project {
            root,
            work_tree,
            own_head,
            head,
        };
        project.change();
        project
    }

    /// The absolute path of `file`.
    pub fn path(&self, file: &str) -> String {
        self.root.join(file).display().to_string()
    }

    /// Writes the changed text of both files again, of the size git's
    /// index has and with a time it does not have.
    pub fn change(&self) {
        for (file, text) in FILES {
            self.write(file, text[1]);
        }
    }

    pub fn write(&self, file: &str, text: &str) {
        write_old(&self.root.join(file), text);
    }
}

/// Writes `text` to `path` with a time long ago, another one each time:
/// git may compare whole seconds only.
pub fn write_old(path: &Path, text: &str) {
    static SECOND: AtomicU64 = AtomicU64::new(978_307_200);
    let second = SECOND.fetch_add(1, Ordering::Relaxed);
    fs::write(path, text).unwrap();
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(second))
        .unwrap();
}

/// Copies the repository `author` to `to` with the files of its `.git`
/// beside its own, and the directory itself as the work tree.
fn bare(author: &Path, to: &Path) {
    copy_tree(author, to);
    let git = to.join(".git");
    for entry in fs::read_dir(&git).unwrap() {
        let entry = entry.unwrap();
        fs::rename(entry.path(), to.join(entry.file_name())).unwrap();
    }
    fs::remove_dir(&git).unwrap();
    configure(
        &to.join("config"),
        "[core]\n\tbare = false\n\tworktree = .",
        Path::new(""),
    );
}

/// Takes the content of every file out of the repository `repository`, as
/// a partial clone lacks it, and names `origin` as where to get it.
pub fn without_contents(sandbox: &Sandbox, repository: &Path) {
    let git = |args: &[&str]| {
        let dir = format!("--git-dir={}", repository.display());
        let mut all = vec![dir.as_str()];
        all.extend(args);
        sandbox.git_as("Mallory", sandbox.base(), &all)
    };
    for (file, _) in FILES {
        let id = git(&["rev-parse", &format!("HEAD:{file}")]);
        fs::remove_file(repository.join("objects").join(&id[..2]).join(&id[2..])).unwrap();
    }
    configure(
        &repository.join("config"),
        "[core]\n\trepositoryformatversion = 1\n[extensions]\n\tpartialClone = origin\n\
         [remote \"origin\"]\n\tpromisor = true",
        Path::new(""),
    );
}

/// A running `serve --headless --session t1`, killed on drop.
pub struct Session<'a> {
    sandbox: &'a Sandbox,
    child: Child,
}

impl Drop for Session<'_> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl<'a> Session<'a> {
    /// A session without change marks, so that only what is asked for
    /// starts git.
    pub fn start(sandbox: &'a Sandbox) -> Session<'a> {
        Session::start_with(sandbox, &[])
    }

    /// Like [`Session::start`], with `env` set.
    pub fn start_with(sandbox: &'a Sandbox, env: &[(&str, OsString)]) -> Session<'a> {
        let session = Session::with_marks(sandbox, env);
        session
            .ctl(&["config.set", "name=git.marks", "value=false"])
            .unwrap();
        session
    }

    /// A session as the reader has it, with change marks.
    pub fn with_marks(sandbox: &'a Sandbox, env: &[(&str, OsString)]) -> Session<'a> {
        let stderr = sandbox.base().join("server.stderr");
        let mut command =
            sandbox.pathlamp(&["serve", "--headless", "--session", "t1", "--size", "100x24"]);
        command
            .envs(env.iter().map(|(name, value)| (name, value)))
            .stdout(Stdio::null())
            .stderr(common::stderr_to(&stderr));
        let mut child = command.spawn().unwrap();
        let socket = sandbox.base().join("run/pathlamp/t1.sock");
        until("the socket to accept connections", || {
            common::assert_running(&mut child, &socket, &stderr);
            Stream::connect(&socket).ok()
        });
        Session { sandbox, child }
    }

    /// `pathlamp ctl ARGS`: the result, or the error.
    pub fn ctl(&self, args: &[&str]) -> Result<Value, Value> {
        let mut all = vec!["ctl", "--session", "t1"];
        all.extend(args);
        let Output {
            status,
            stdout,
            stderr,
        } = self.sandbox.pathlamp(&all).output().unwrap();
        let parse = |bytes: &[u8]| {
            serde_json::from_slice(bytes)
                .unwrap_or_else(|e| panic!("{args:?}: {e}: {}", String::from_utf8_lossy(bytes)))
        };
        if status.success() {
            Ok(parse(&stdout))
        } else {
            Err(parse(&stderr))
        }
    }

    pub fn open(&self, path: &str) {
        self.ctl(&["doc.open", &format!("path={path}")]).unwrap();
    }

    /// The text of the document the job's result `info` names.
    fn text(&self, info: &Value) -> String {
        let path = info["path"].as_str().unwrap();
        self.ctl(&["doc.text", &format!("path={path}")]).unwrap()["text"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// `git.blame` of the file `path`: the text with the gutter.
    pub fn blame(&self, path: &str) -> Result<String, Value> {
        self.ctl(&["git.blame", &format!("path={path}"), "--wait"])
            .map(|info| self.text(&info))
    }

    /// `git.diff` of the file `path`: the diff's text.
    pub fn diff(&self, path: &str) -> Result<String, Value> {
        self.ctl(&["git.diff", &format!("path={path}"), "--wait"])
            .map(|info| self.text(&info))
    }

    /// `git.status` asked for from the file `path`: each entry as its
    /// status and its absolute path.
    pub fn status(&self, path: &str) -> Result<Vec<String>, Value> {
        self.open(path);
        self.ctl(&["git.status", "--wait"]).map(|result| {
            result["entries"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| {
                    let text = |key: &str| entry[key].as_str().unwrap().to_owned();
                    format!("{} {}", text("status"), text("path"))
                })
                .collect()
        })
    }

    /// `git.show` of `id` asked for from the file `path`: its text.
    pub fn show(&self, path: &str, id: &str) -> Result<String, Value> {
        self.open(path);
        self.ctl(&["git.show", &format!("id={id}"), "--wait"])
            .map(|info| self.text(&info))
    }

    fn marks_jobs(&self) -> Vec<(String, String)> {
        self.ctl(&["job.list"]).unwrap()["jobs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|job| job["command"] == "git.marks")
            .map(|job| {
                let text = |key: &str| job[key].as_str().unwrap().to_owned();
                (text("job"), text("state"))
            })
            .collect()
    }

    /// Waits until no change marks job runs.
    pub fn settled(&self) {
        until("the change marks to end", || {
            let mut jobs = self.marks_jobs().into_iter();
            jobs.all(|(_, state)| state != "running").then_some(())
        });
    }

    /// Does `step`, waits until a change marks job that it started has
    /// ended and none runs, and gives the last one's status.
    pub fn marks_after(&self, step: impl FnOnce()) -> Value {
        let before = self.marks_jobs();
        step();
        let last = until("the change marks", || {
            let jobs = self.marks_jobs();
            let (last, _) = jobs.last()?;
            let new = before.iter().all(|(job, _)| job != last);
            let ended = jobs.iter().all(|(_, state)| state != "running");
            (new && ended).then(|| last.clone())
        });
        self.ctl(&["job.status", &format!("job={last}")]).unwrap()
    }
}

pub fn until<T>(what: &str, mut condition: impl FnMut() -> Option<T>) -> T {
    let give_up = Instant::now() + TIMEOUT;
    loop {
        if let Some(found) = condition() {
            return found;
        }
        assert!(Instant::now() < give_up, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The git commands that a reader asks for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ask {
    Blame,
    Diff,
    Status,
    Show,
}

pub const ASKS: [Ask; 4] = [Ask::Blame, Ask::Diff, Ask::Status, Ask::Show];

/// Asks `ask` about `file` (one of [`FILES`]) of `project` and gives what
/// is wrong with the answer; `None` when it is the one that the
/// repository of [`Project::work_tree`] gives, or for a project in no
/// repository, that there is none.
pub fn wrong_answer(
    session: &Session<'_>,
    project: &Project,
    ask: Ask,
    file: &str,
) -> Option<String> {
    let path = project.path(file);
    let outcome: Result<String, Value> = match ask {
        Ask::Blame => session.blame(&path),
        Ask::Diff => session.diff(&path),
        Ask::Status => session.status(&path).map(|entries| entries.join("\n")),
        Ask::Show => session.show(&path, &project.head),
    };
    if project.work_tree.is_none() {
        return match outcome {
            Err(error) if no_repository(&error) => None,
            other => Some(format!("not `not_a_repository` but {other:?}")),
        };
    }
    let wanted: Vec<String> = match ask {
        // The first line is the commit's; the changed second is no one's.
        Ask::Blame => vec![project.head[..8].to_owned(), "00000000 Not".to_owned()],
        Ask::Diff => {
            let text = FILES.iter().find(|(name, _)| *name == file).unwrap().1;
            let second = |text: &str| text.lines().nth(1).unwrap().to_owned();
            vec![
                format!("-{}", second(text[0])),
                format!("+{}", second(text[1])),
            ]
        }
        Ask::Status => {
            let entries = FILES.map(|(file, _)| format!("modified {}", project.path(file)));
            return match outcome {
                Ok(listed) if listed == entries.join("\n") => None,
                other => Some(format!("not {entries:?} but {other:?}")),
            };
        }
        Ask::Show => vec![format!("commit {}", project.head)],
    };
    match outcome {
        Ok(text) if wanted.iter().all(|part| text.contains(part)) => None,
        other => Some(format!("not a text with {wanted:?} but {other:?}")),
    }
}

/// Whether `error` is that of a file in no repository.
pub fn no_repository(error: &Value) -> bool {
    error["code"] == 1004
        && error["data"]["kind"] == "git.unavailable"
        && error["data"]["reason"] == "not_a_repository"
}

/// Asks `ask` about each file of a project of the form `form`, one for
/// each of `settings`, and panics with every program that ran and every
/// answer that is not the right one.
#[track_caller]
pub fn assert_runs_nothing(sandbox: &Sandbox, form: Form, settings: &[Setting], ask: Ask) {
    let session = Session::start(sandbox);
    let mut problems = Vec::new();
    for (number, setting) in settings.iter().enumerate() {
        let project = Project::new(sandbox, &format!("p{number}"), form, setting);
        for (file, _) in FILES {
            project.change();
            sandbox.forget();
            let wrong = wrong_answer(&session, &project, ask, file);
            for program in sandbox.ran() {
                problems.push(format!("{}, {file}: `{program}` ran", setting.name));
            }
            if let Some(wrong) = wrong {
                problems.push(format!("{}, {file}: {wrong}", setting.name));
            }
        }
    }
    assert!(
        problems.is_empty(),
        "{ask:?}, {form:?}:\n{}",
        problems.join("\n")
    );
}

/// The marks of a changed second line.
pub fn second_line_changed() -> Value {
    json!([{"start": 2, "end": 2, "kind": "changed"}])
}

/// A name with bytes that are not UTF-8, as an argument.
pub fn bytes(text: &[u8]) -> OsString {
    OsString::from_vec(text.to_vec())
}
