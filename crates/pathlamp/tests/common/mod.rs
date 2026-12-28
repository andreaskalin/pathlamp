//! What every test that starts the `pathlamp` binary shares: a
//! [`Command`] whose environment is isolated from the reader's own, so
//! that a `~/.config/pathlamp/config.toml`, the state or the cache of
//! the person running the tests can neither make a test pass nor fail.
//!
//! `HOME` is a fresh directory of its own (nothing in it until the
//! binary writes there); `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and
//! `XDG_CACHE_HOME` are removed, so that every directory follows from
//! `HOME`; `PATHLAMP_CONFIG`, `PATHLAMP`, `VISUAL` and `EDITOR` are
//! removed, and so is every `ZELLIJ*`, `TMUX*` and `KITTY_*`, so that no
//! test reaches a pane that person works in. A test that wants one of
//! them sets it afterwards with `.env(..)`, which wins.
//!
//! On Linux the program is also killed when the test thread that
//! started it ends, even when the test process is killed with SIGKILL,
//! so that a killed test leaves no server behind
//! (`pathlamp_platform::spawn::die_with_parent`).
#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Once;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime};

/// The directories [`sweep`] removes in the target directory's scratch
/// area: what [`fresh_home`] makes, `pathlamp-test-home-<pid>`.
const HOME_PREFIX: &str = "pathlamp-test-home-";

/// How old a directory must be before the sweep removes it. No test run
/// lasts a day, so an older one is never another process's, still running.
const STALE: Duration = Duration::from_secs(24 * 60 * 60);

/// Removes the directories in `base` that are named `prefix` and then
/// digits and dashes, and were last modified more than a day before
/// `now`. Only real directories go: a symlink, a file or a directory
/// with another name stays. Errors are ignored, since another process may
/// sweep the same directory.
pub fn sweep(base: &Path, prefix: &str, now: SystemTime) {
    let Ok(entries) = std::fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(rest) = name.to_str().and_then(|n| n.strip_prefix(prefix)) else {
            continue;
        };
        if rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit() || c == '-') {
            continue;
        }
        let Ok(meta) = std::fs::symlink_metadata(entry.path()) else {
            continue;
        };
        let stale = meta
            .modified()
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age > STALE);
        if meta.is_dir() && stale {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// The variables of the reader's environment that the binary reads and
/// that [`isolate`] removes.
const REMOVED: [&str; 7] = [
    "XDG_CONFIG_HOME",
    "XDG_STATE_HOME",
    "XDG_CACHE_HOME",
    "PATHLAMP_CONFIG",
    "PATHLAMP",
    "VISUAL",
    "VTE_VERSION",
];

/// What the names of the variables of zellij's, tmux's and kitty's panes
/// and sockets begin with; [`isolate`] removes them all.
const PANES: [&str; 3] = ["ZELLIJ", "TMUX", "KITTY_"];

/// A path for a `HOME` that no other call in this process has, and
/// that does not exist until something writes there.
///
/// The homes are shared by the processes the tests start, which may
/// outlive the test that made the command, so no handle could remove
/// them: they go under `CARGO_TARGET_TMPDIR`, as a process-wide fixture
/// does, and nothing is left in the temp directory. The first call in a
/// process sweeps the old homes of earlier runs.
pub fn fresh_home() -> PathBuf {
    static SWEPT: Once = Once::new();
    let base = Path::new(env!("CARGO_TARGET_TMPDIR"));
    SWEPT.call_once(|| sweep(base, HOME_PREFIX, SystemTime::now()));
    static NEXT: AtomicU32 = AtomicU32::new(0);
    base.join(format!("pathlamp-test-home-{}", std::process::id()))
        .join(NEXT.fetch_add(1, Ordering::Relaxed).to_string())
}

/// Gives `command` the isolated environment, and on Linux ends the
/// program when the thread that starts it ends.
pub fn isolate(command: &mut Command) -> &mut Command {
    for name in REMOVED {
        command.env_remove(name);
    }
    for (name, _) in std::env::vars_os() {
        let text = name.to_string_lossy();
        if PANES.iter().any(|family| text.starts_with(family)) {
            command.env_remove(&name);
        }
    }
    pathlamp_platform::spawn::die_with_parent(command)
        .env_remove("EDITOR")
        .env("HOME", fresh_home())
}

/// The `pathlamp` binary, in an isolated environment.
pub fn pathlamp() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_pathlamp"));
    isolate(&mut command);
    command
}

/// `program` (a path), in an isolated environment.
pub fn command(program: impl AsRef<Path>) -> Command {
    let mut command = Command::new(program.as_ref());
    isolate(&mut command);
    command
}

/// What `command` starts, with its environment, its directory and the
/// isolation of [`isolate`], and with no core dump whatever ends it. The
/// streams are to be set on the result. For a Unix.
pub fn without_core(command: &Command) -> Command {
    let mut limited = self::command("/bin/sh");
    limited
        .args(["-c", "ulimit -c 0; exec \"$0\" \"$@\""])
        .arg(command.get_program())
        .args(command.get_args());
    for (name, value) in command.get_envs() {
        match value {
            Some(value) => limited.env(name, value),
            None => limited.env_remove(name),
        };
    }
    if let Some(directory) = command.get_current_dir() {
        limited.current_dir(directory);
    }
    limited
}

/// The temp directory of a macOS runner: `/private/var/folders/xx/` and
/// 30 characters, then `/T`. 56 bytes.
pub const MACOS_TEMP: &str = "/private/var/folders/xx/012345678901234567890123456789/T";

/// The directory `cargo xtask ci` points `TMPDIR` at, below the temp
/// directory: `xt-` and 8 characters. 11 bytes.
pub const XTASK_TEMP: &str = "xt-12345678";

/// The longest path of a socket that macOS accepts: `sun_path` is 104
/// bytes with its NUL. The program refuses a longer one with
/// `Error::PathTooLong`; a test that starts a server must stay under it.
pub const SOCKET_LIMIT: usize = 103;

/// The random characters [`scratch`] puts after the prefix.
const RANDOM: usize = 4;

/// The length of a socket path on a macOS runner, for a scratch directory
/// whose name is `dir_name_len` bytes and a socket `below` it, written as
/// `/run/pathlamp/t1.sock`.
pub fn macos_socket_len(dir_name_len: usize, below: &str) -> usize {
    MACOS_TEMP.len() + 1 + XTASK_TEMP.len() + 1 + dir_name_len + below.len()
}

/// Panics unless a socket `below` the directory `dir` (the longest the
/// test makes, such as `/run/pathlamp/t1.sock`) would be shorter than
/// [`SOCKET_LIMIT`] on a macOS runner. It judges by the name of `dir`
/// alone, so it fails on Linux, where the paths are short, as well.
pub fn assert_fits(dir: &Path, below: &str) {
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    let len = macos_socket_len(name.len(), below);
    assert!(
        len < SOCKET_LIMIT,
        "on a macOS runner the socket {MACOS_TEMP}/{XTASK_TEMP}/{name}{below} would be {len} \
         bytes, not under {SOCKET_LIMIT}: use a shorter prefix"
    );
}

/// A scratch directory named `prefix` and four random characters, in
/// which a server's socket `below` it (such as `/run/pathlamp/t1.sock`)
/// stays under [`SOCKET_LIMIT`] on a macOS runner.
pub fn scratch(prefix: &str, below: &str) -> tempfile::TempDir {
    let dir = tempfile::Builder::new()
        .prefix(prefix)
        .rand_bytes(RANDOM)
        .tempdir()
        .unwrap();
    assert_fits(dir.path(), below);
    dir
}

/// Creates `path`, a file for a server's standard error, and gives its
/// writing end as the `Stdio` for `Command::stderr`. Pass the same path
/// to [`assert_running`].
pub fn stderr_to(path: &Path) -> std::process::Stdio {
    std::fs::File::create(path).unwrap().into()
}

/// Panics, with the exit status, the socket path with its length and what
/// the server wrote to `stderr` (the file given to [`stderr_to`]), if
/// `child` has exited. A server that cannot make its socket exits at once,
/// and the reason is on its standard error.
pub fn assert_running(child: &mut std::process::Child, socket: &Path, stderr: &Path) {
    let status = child.try_wait().unwrap();
    assert!(
        status.is_none(),
        "the server exited early ({status:?}); socket {} ({} bytes); stderr: {}",
        socket.display(),
        socket.as_os_str().len(),
        std::fs::read_to_string(stderr).unwrap_or_default()
    );
}

/// [`assert_running`] for a server whose standard error is a pipe
/// (`Stdio::piped()`): the message holds what it wrote before it exited.
pub fn assert_running_piped(child: &mut std::process::Child, socket: &Path) {
    use std::io::Read;
    let status = child.try_wait().unwrap();
    if status.is_some() {
        let mut stderr = String::new();
        if let Some(mut pipe) = child.stderr.take() {
            let _ = pipe.read_to_string(&mut stderr);
        }
        panic!(
            "the server exited early ({status:?}); socket {} ({} bytes); stderr: {stderr}",
            socket.display(),
            socket.as_os_str().len(),
        );
    }
}

/// The line a stub `zellij` runs before anything else it does: called
/// as `zellij action list-panes ...`, it prints `file` and exits 0.
/// Since send-panes-zellij a pairing and every send to zellij list the
/// panes first; a test that is not about the list answers with
/// [`zellij_ten_panes`].
pub fn zellij_list_answer(file: &Path) -> String {
    format!(
        "if [ \"$1\" = action ] && [ \"$2\" = list-panes ]; then cat '{}'; exit 0; fi",
        file.display()
    )
}

/// Whether `argv` (the program first) is a call of zellij's pane list.
pub fn is_zellij_list(argv: &[String]) -> bool {
    argv.len() >= 3 && argv[0] == "zellij" && argv[1] == "action" && argv[2] == "list-panes"
}

/// A `zellij action list-panes --json --all` of ten terminal panes,
/// `terminal_0` to `terminal_9`, each a shell in `/` that has not
/// exited: what a stub answers when the test is not about the list.
pub fn zellij_ten_panes() -> String {
    let panes: Vec<serde_json::Value> = (0..10)
        .map(|id| {
            serde_json::json!({
                "id": id,
                "is_plugin": false,
                "exited": false,
                "title": format!("Pane #{id}"),
                "pane_command": "/bin/sh",
                "pane_cwd": "/",
                "tab_name": "Tab #1",
            })
        })
        .collect();
    serde_json::Value::Array(panes).to_string()
}

/// One pane of a stub `tmux`'s list: the value of each format field
/// [`tmux_list_answer`] fills in.
#[derive(Debug, Clone)]
pub struct TmuxPane {
    /// `#{pane_id}`, `%N` as tmux prints it.
    pub id: String,
    /// `#{pane_dead}`: tmux prints `1` for a pane whose program ended.
    pub dead: bool,
    /// `#{pane_current_command}`.
    pub command: String,
    /// `#{pane_current_path}`.
    pub path: String,
    /// `#{pane_title}`.
    pub title: String,
    /// `#{window_name}`.
    pub window: String,
}

impl TmuxPane {
    /// A live pane `id` running `command` in `path`, titled `title`, in
    /// the window `window`.
    pub fn new(id: &str, command: &str, path: &str, title: &str, window: &str) -> TmuxPane {
        TmuxPane {
            id: id.to_owned(),
            dead: false,
            command: command.to_owned(),
            path: path.to_owned(),
            title: title.to_owned(),
            window: window.to_owned(),
        }
    }
}

/// Makes `panes`, in their order, what a stub `tmux` given
/// [`tmux_list_answer`]`(dir)` lists: one directory per pane, one file
/// per field.
pub fn write_tmux_panes(dir: &Path, panes: &[TmuxPane]) {
    if dir.exists() {
        std::fs::remove_dir_all(dir).unwrap();
    }
    for (n, pane) in panes.iter().enumerate() {
        let at = dir.join(format!("{n:03}"));
        std::fs::create_dir_all(&at).unwrap();
        let dead = if pane.dead { "1" } else { "0" };
        for (field, value) in [
            ("pane_id", pane.id.as_str()),
            ("pane_dead", dead),
            ("pane_current_command", pane.command.as_str()),
            ("pane_current_path", pane.path.as_str()),
            ("pane_title", pane.title.as_str()),
            ("window_name", pane.window.as_str()),
        ] {
            std::fs::write(at.join(field), value).unwrap();
        }
    }
}

/// The lines a stub `tmux` runs before anything else it does: called as
/// `tmux list-panes ... -F FORMAT`, it prints, for each pane written to
/// `dir` by [`write_tmux_panes`], `FORMAT` with each `#{name}` replaced
/// by that pane's field `name` (empty for a field it does not have),
/// then a line feed, as tmux does; then it exits 0. It knows `#{name}`
/// only, none of tmux's other format syntax. Since send-panes-tmux a
/// pairing and every send to tmux list the panes first; a test that is
/// not about the list answers with [`tmux_ten_panes`].
pub fn tmux_list_answer(dir: &Path) -> String {
    format!(
        "if [ \"$1\" = list-panes ]; then\n\
         f=; prev=\n\
         for a in \"$@\"; do if [ \"$prev\" = -F ]; then f=$a; fi; prev=$a; done\n\
         for p in '{dir}'/*; do\n\
         [ -d \"$p\" ] || continue\n\
         rest=$f; out=\n\
         while :; do\n\
         case $rest in *'#{{'*'}}'*) ;; *) break ;; esac\n\
         out=$out${{rest%%'#{{'*}}\n\
         rest=${{rest#*'#{{'}}\n\
         name=${{rest%%'}}'*}}\n\
         rest=${{rest#*'}}'}}\n\
         v=\n\
         if [ -f \"$p/$name\" ]; then v=$(cat \"$p/$name\"; printf x); v=${{v%x}}; fi\n\
         out=$out$v\n\
         done\n\
         printf '%s\\n' \"$out$rest\"\n\
         done\n\
         exit 0\n\
         fi",
        dir = dir.display()
    )
}

/// Whether `argv` (the program first) is a call of tmux's pane list.
pub fn is_tmux_list(argv: &[String]) -> bool {
    argv.len() >= 2 && argv[0] == "tmux" && argv[1] == "list-panes"
}

/// Ten live panes, `%0` to `%9`, each a shell in `/`: what a stub `tmux`
/// lists when the test is not about the list.
pub fn tmux_ten_panes() -> Vec<TmuxPane> {
    (0..10)
        .map(|n| TmuxPane::new(&format!("%{n}"), "sh", "/", &format!("pane {n}"), "0"))
        .collect()
}

/// The native clipboard program `auto` looks for first on this platform
/// on a local session with a display: `pbcopy` on macOS, `xclip` on a
/// Unix with an X display. Asked of the platform crate, so a test that
/// fakes it follows the platform.
pub fn native_backend() -> pathlamp_platform::clipboard::Backend {
    use pathlamp_platform::clipboard::{candidates, current_os, signals_with};
    let signals = signals_with(current_os(), &|name| {
        (name == "DISPLAY").then(|| ":0".to_string())
    });
    candidates(&signals)[0]
}

/// Every program the native mechanism looks for on a local session with
/// a display, best first.
pub fn native_programs() -> Vec<&'static str> {
    use pathlamp_platform::clipboard::{candidates, current_os, signals_with};
    let signals = signals_with(current_os(), &|name| {
        (name == "DISPLAY").then(|| ":0".to_string())
    });
    candidates(&signals).iter().map(|b| b.program).collect()
}
