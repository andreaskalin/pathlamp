//! What the tests of git-waits-on-a-pipe share: a `git` first on `PATH`
//! that writes down its process and then becomes the real one, or what
//! the test wants of it; and the look at whether those processes are
//! still there.
//!
//! **A process** is known by its id and the time it started, which stay
//! those of the `git` when it becomes another program by `exec`: from
//! `/proc` where there is one, else from `ps`. One that has ended and is
//! only waited for by nobody yet is not there.
//!
//! [`Gits`] is the directory `gits` in a base directory of the test's own;
//! the `git` finds it by going up from the directory it is told to run in
//! (`-C`). Dropping it ends every process written down there and has a
//! `git` that starts later end by itself, so that a test that fails leaves
//! none behind.
//!
//! Only the standard library and `pathlamp-platform`: the binary's tests
//! include this file too (`#[path]`).

#![allow(dead_code)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use pathlamp_platform::signals::{Signal, send};

/// How long a process may take to appear or to be gone.
pub const SOON: Duration = Duration::from_secs(10);

/// Makes a named pipe at `path`, in the place of a file that is there.
pub fn pipe(path: &Path) {
    let _ = fs::remove_file(path);
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success(), "mkfifo {}", path.display());
}

/// Has every `git status` in `work_tree` wait at a pipe in the place of
/// `.gitattributes`. git asks for the attributes of a file only when it reads
/// that again, which it does when the file seems to be newer than the index:
/// so the committed `file` is written once more, with what it has.
pub fn status_waits(work_tree: &Path, file: &str) {
    let file = work_tree.join(file);
    let content = fs::read(&file).unwrap();
    fs::write(file, content).unwrap();
    pipe(&work_tree.join(".gitattributes"));
}

/// Has the configuration of the repository in `work_tree` include a pipe.
pub fn include_a_pipe(work_tree: &Path) {
    let git = work_tree.join(".git");
    pipe(&git.join("more"));
    let config = git.join("config");
    let mut text = fs::read_to_string(&config).unwrap();
    text.push_str("[include]\n\tpath = more\n");
    fs::write(config, text).unwrap();
}

/// A process: what `gits/<pid>.git` says of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    pub pid: u32,
    /// When it started, as [`started`] gives it.
    started: String,
    /// Its arguments, joined by spaces.
    pub call: String,
}

impl Process {
    pub fn is_there(&self) -> bool {
        started(self.pid).is_some_and(|now| now == self.started)
    }
}

/// When the process `pid` started, in the system's own words; `None` when
/// there is none, or only its exit status is left.
fn started(pid: u32) -> Option<String> {
    if Path::new("/proc/self/stat").exists() {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        return started_in(&stat);
    }
    let ask = |what: &str| {
        let output = Command::new("ps")
            .env("LC_ALL", "C")
            .args(["-o", what, "-p", &pid.to_string()])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        (!text.is_empty()).then_some(text)
    };
    let state = ask("stat=")?;
    (!state.starts_with('Z')).then(|| ask("lstart="))?
}

/// The start time in a line of `/proc/<pid>/stat`, its 22nd field.
fn started_in(stat: &str) -> Option<String> {
    // The name of the program, the second field, may have spaces.
    let (_, rest) = stat.rsplit_once(") ")?;
    let mut fields = rest.split(' ');
    let state = fields.next()?;
    let started = fields.nth(18)?;
    (!["Z", "X"].contains(&state)).then(|| started.to_owned())
}

/// The lines of `sh` that write the process and its arguments down in the
/// directory `$at`, and end it when the test is over.
const WRITE_DOWN: &str = "\
if [ -r /proc/$$/stat ]; then read -r since < /proc/$$/stat
else since=$(LC_ALL=C ps -o lstart= -p $$); fi
printf '%s\\n%s\\nend\\n' \"$since\" \"$*\" > \"$at/$$.git\"
[ -e \"$at/stop\" ] && exit 1
";

fn executable(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

/// Puts the `git` that writes itself down in `bin`, which must exist and
/// may have one from another run, still used. Call this while the real one
/// is still found on `PATH`.
pub fn put_git_in(bin: &Path) {
    let path = std::env::var_os("PATH").expect("PATH is set");
    let real = std::env::split_paths(&path)
        .map(|dir| dir.join("git"))
        .find(|git| git.is_absolute() && git.is_file())
        .expect("git on PATH");
    let new = bin.join(format!("git.{}", std::process::id()));
    executable(
        &new,
        &format!(
            "#!/bin/sh\n\
             at= last=\n\
             for word in \"$@\"; do\n\
             [ \"$last\" = -C ] && [ -z \"$at\" ] && at=$word\n\
             last=$word\n\
             done\n\
             while [ -n \"$at\" ] && [ ! -d \"$at/gits\" ]; do at=${{at%/*}}; done\n\
             [ -n \"$at\" ] || exec '{real}' \"$@\"\n\
             at=$at/gits\n\
             {WRITE_DOWN}\
             [ -f \"$at/act\" ] && . \"$at/act\"\n\
             exec '{real}' \"$@\"\n",
            real = real.display()
        ),
    );
    fs::rename(new, bin.join("git")).unwrap();
}

pub struct Gits {
    dir: PathBuf,
}

impl Gits {
    /// For the repositories below `base`, a directory of the test's own.
    pub fn new(base: &Path) -> Gits {
        let dir = base.join("gits");
        fs::create_dir(&dir).unwrap();
        Gits { dir }
    }

    /// From now on the calls of git with the argument `word` run `script`,
    /// in `sh`; when that ends without `exit` or `exec`, the real git.
    pub fn act(&self, word: &str, script: &str) {
        let text = format!("case \" $* \" in *' {word} '*)\n{script}\n;; esac\n");
        fs::write(self.dir.join("act"), text).unwrap();
    }

    /// The program `name` in `bin`, which is written down too and then
    /// waits for a minute.
    pub fn waiting_program(&self, bin: &Path, name: &str) -> PathBuf {
        self.program(bin, name, "exec sleep 60")
    }

    /// The program `name` in `bin`, which is written down too and then
    /// runs `script`, in `sh`.
    pub fn program(&self, bin: &Path, name: &str, script: &str) -> PathBuf {
        let program = bin.join(name);
        let at = self.dir.display();
        executable(
            &program,
            &format!("#!/bin/sh\nat='{at}'\nset -- {name}\n{WRITE_DOWN}{script}\n"),
        );
        program
    }

    /// The processes that are written down and still there.
    pub fn there(&self) -> Vec<Process> {
        let entries = fs::read_dir(&self.dir).unwrap();
        entries
            .filter_map(|entry| {
                let path = entry.unwrap().path();
                let pid = path.file_name()?.to_str()?.strip_suffix(".git")?;
                let text = fs::read_to_string(&path).ok()?;
                let (since, call) = text.strip_suffix("\nend\n")?.split_once('\n')?;
                let started = match since.rsplit_once(") ") {
                    Some(_) => started_in(since)?,
                    None => since.trim().to_owned(),
                };
                let process = Process {
                    pid: pid.parse().ok()?,
                    started,
                    call: call.to_owned(),
                };
                process.is_there().then_some(process)
            })
            .collect()
    }

    /// Waits until a process with the argument `word` is there.
    #[track_caller]
    pub fn wait_for(&self, word: &str) -> Process {
        let give_up = Instant::now() + SOON;
        loop {
            let found = self
                .there()
                .into_iter()
                .find(|process| process.call.split(' ').any(|argument| argument == word));
            if let Some(process) = found {
                return process;
            }
            assert!(Instant::now() < give_up, "no `{word}` was started");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Panics unless soon none of the processes is there any more.
    #[track_caller]
    pub fn assert_none_left(&self, after: &str) {
        let give_up = Instant::now() + SOON;
        loop {
            let left = self.there();
            if left.is_empty() {
                return;
            }
            assert!(
                Instant::now() < give_up,
                "{after}: still there after {SOON:?}: {left:#?}"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl Drop for Gits {
    fn drop(&mut self) {
        let _ = fs::write(self.dir.join("stop"), "");
        for process in self.there() {
            let _ = send(process.pid, Signal::Kill);
        }
    }
}
