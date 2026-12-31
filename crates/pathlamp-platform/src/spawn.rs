//! Starting a program the reader configured: without waiting for it
//! ([`start`]), or owning its standard streams ([`run`]); and opening a
//! file in the program the system associates with it ([`opener`], or on
//! Windows [`shell_open`]).

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::listed::Listed;
pub use crate::which::program_names_on;
use crate::which::{find_in_dirs, first_executable, program_names};

/// How often [`Running::wait_timeout`] looks.
const POLL: Duration = Duration::from_millis(5);

/// How long [`Running::wait`] waits at a time for a program on the list.
const LISTED_SLICE: Duration = Duration::from_secs(1);

/// Why [`start`], [`run`] or [`run_listed`] did not start the program.
#[derive(Debug)]
pub enum StartError {
    /// There is no program to start.
    Empty,
    /// pathlamp is ending ([`end_listed`]).
    Ending,
    /// The program could not be started.
    Spawn {
        program: String,
        source: std::io::Error,
    },
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Empty => f.write_str("there is no program to start"),
            StartError::Ending => f.write_str("pathlamp is ending"),
            StartError::Spawn { program, source } => {
                write!(f, "cannot start `{program}`: {source}")
            }
        }
    }
}

impl std::error::Error for StartError {}

/// The variable that keeps Windows' `cmd` from looking in the working
/// directory for a program called by its bare name. It counts as set
/// whatever its value.
const PATH_ONLY: &str = "NoDefaultCurrentDirectoryInExePath";

/// The variables a program started on `os` gets beside those of `env`,
/// where `inherited` says whether pathlamp's own environment has a
/// variable.
///
/// On Windows it is the one that has a script find the programs it calls
/// on `PATH` only: the working directory may be a repository somebody
/// else wrote. It is left out when it is inherited, or when `env` sets
/// or removes it.
pub fn added_env_on(
    os: crate::os::Os,
    inherited: &dyn Fn(&str) -> bool,
    env: &[(OsString, Option<OsString>)],
) -> Vec<(OsString, OsString)> {
    let named = env
        .iter()
        .any(|(name, _)| name.eq_ignore_ascii_case(PATH_ONLY));
    if os != crate::os::Os::Windows || named || inherited(PATH_ONLY) {
        return Vec::new();
    }
    vec![(PATH_ONLY.into(), "1".into())]
}

/// Sets (`Some`) or removes (`None`) each variable of `env` in the
/// environment `command` inherits from pathlamp, and adds those of
/// [`added_env_on`]. Every program pathlamp starts goes through here.
pub(crate) fn apply_env(command: &mut std::process::Command, env: &[(OsString, Option<OsString>)]) {
    let inherited = |name: &str| std::env::var_os(name).is_some();
    command.envs(added_env_on(crate::os::current_os(), &inherited, env));
    for (name, value) in env {
        match value {
            Some(value) => command.env(name, value),
            None => command.env_remove(name),
        };
    }
}

/// Starts the program `argv[0]` with the arguments `argv[1..]`, and
/// returns without waiting for it.
///
/// There is no shell: every element of `argv` is one argument, exactly
/// as given, whatever it holds. The program reads nothing on its
/// standard input, and its standard output and error go nowhere, so it
/// cannot draw over the terminal. `env` is applied to the environment it
/// inherits: a variable set (`Some`) or removed (`None`). On a Unix it gets a process group of
/// its own: a hangup or an interrupt of the terminal is not sent to it,
/// and it outlives the caller.
///
/// A detached thread waits for the program, so that it is reaped when
/// it ends; nothing else waits. Only a failure to start is an error.
pub fn start(argv: &[String], env: &[(OsString, Option<OsString>)]) -> Result<(), StartError> {
    use std::process::{Command, Stdio};

    let (program, arguments) = argv.split_first().ok_or(StartError::Empty)?;
    let mut command = Command::new(program);
    command
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    apply_env(&mut command, env);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn().map_err(|source| StartError::Spawn {
        program: program.clone(),
        source,
    })?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

/// The program that opens a file in whatever the operating system
/// associates with it, and its fixed arguments; the file is added as
/// the last argument. Empty on Windows, where [`shell_open`] does.
pub fn opener() -> Vec<String> {
    opener_for(crate::os::current_os())
}

/// [`opener`] on `os`.
///
/// On Windows there is none: [`shell_open`] opens the file, so that no
/// path ever reaches `cmd.exe`, which would parse it again and run what
/// follows a `&` as a command of its own.
pub fn opener_for(os: crate::os::Os) -> Vec<String> {
    use crate::os::Os;
    let words: &[&str] = match os {
        Os::Unix => &["xdg-open"],
        Os::MacOs => &["open"],
        Os::Windows => &[],
    };
    words.iter().map(|word| (*word).to_owned()).collect()
}

/// The types that `user.open_with` does not give to the shell's `open`
/// on Windows without a rule, whatever `PATHEXT` says: lower case,
/// without the dot. Most are run as a program or a script; opening the
/// others contacts a server or mounts a disk image.
///
/// Programs and installers, Windows Script Host's scripts (run with the
/// reader's rights), PowerShell, HTML applications, control panel and
/// console files, screen savers, shortcuts, registry files, ClickOnce
/// applications, compiled help and troubleshooting packs; the scripts
/// that an installed Python, Git, Ruby or Perl runs (P85); app packages,
/// Java Web Start files, Excel and Office add-ins, Windows updates,
/// provisioning packages and Windows Sandbox configurations; libraries,
/// searches, pinned sites, themes, theme packs and remote desktop
/// connections, which may name a server; and disk images.
pub const RUN_BY_OPEN: &[&str] = &[
    "exe",
    "com",
    "bat",
    "cmd",
    "ps1",
    "js",
    "jse",
    "vbs",
    "vbe",
    "ws",
    "wsf",
    "wsh",
    "hta",
    "msi",
    "msp",
    "msc",
    "cpl",
    "scr",
    "jar",
    "lnk",
    "url",
    "scf",
    "pif",
    "reg",
    "application",
    "appref-ms",
    "settingcontent-ms",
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

/// The extension of the file `name` (lower case, without the dot) when
/// opening it with the shell's `open` on `os` would run it, or do what
/// else [`RUN_BY_OPEN`] is about, with `pathext` the value of
/// `PATHEXT`; `None` when it would not.
///
/// Only Windows runs a file it is asked to open. There, a `:` in the
/// name sets off a stream of the file, and each part between the `:` is
/// judged: one that would run is enough, and the first such is returned,
/// so that `build.js::$DATA` and `notes:build.js` are both `.js`. The
/// type of a part is its last extension as Windows sees it, trailing
/// dots and spaces dropped (`build.js.` is `.js`). It runs when it is in
/// [`RUN_BY_OPEN`] or in `pathext`, compared without regard to case. A
/// part with no extension never runs.
pub fn runs_as_program_on(os: crate::os::Os, name: &str, pathext: Option<&str>) -> Option<String> {
    if os != crate::os::Os::Windows {
        return None;
    }
    name.split(':').find_map(|part| {
        let part = part.trim_end_matches(['.', ' ']);
        let (_, ext) = part.rsplit_once('.')?;
        let ext = ext.to_lowercase();
        let in_pathext = pathext.unwrap_or_default().split(';').any(|entry| {
            let entry = entry.trim();
            entry.strip_prefix('.').unwrap_or(entry).to_lowercase() == ext
        });
        (in_pathext || RUN_BY_OPEN.contains(&ext.as_str())).then_some(ext)
    })
}

/// [`runs_as_program_on`] for the file `path` on this platform, with
/// this process's `PATHEXT`.
pub fn runs_as_program(path: &Path) -> Option<String> {
    let os = crate::os::current_os();
    let name = path.file_name()?.to_string_lossy();
    runs_as_program_on(os, &name, crate::which::pathext().as_deref())
}

/// What `ShellExecuteW` returning `returned` means: success for a
/// value above 32, else the reason in plain words, with the value.
pub fn shell_execute_result(returned: isize) -> Result<(), String> {
    if returned > 32 {
        return Ok(());
    }
    // The documented return values of `ShellExecuteW`: the `SE_ERR_*`
    // codes and the `ERROR_*` codes it shares with them.
    let reason = match returned {
        0 => "the system is out of memory or resources",
        2 => "the file was not found",
        3 => "the path was not found",
        5 => "access to the file was denied",
        8 => "there is not enough memory to open the file",
        11 => "the program associated with this file is not a valid program",
        26 => "the file is in use by another program (a sharing violation)",
        27 => "the program association of this file is incomplete or invalid",
        28 => "the program associated with this file did not answer in time",
        29 => "the program associated with this file failed to open it",
        30 => "the program associated with this file is busy",
        31 => "no program is associated with this file",
        32 => "a library the associated program needs was not found",
        _ => "the shell could not open the file",
    };
    Err(format!("{reason} (ShellExecuteW returned {returned})"))
}

/// The form in which the shell's `open` is given the absolute Windows
/// path `path`, so that it opens that and no program beside it.
///
/// Given `thing`, the shell's `open` completes the name: it runs
/// `thing.exe`, `thing.cmd` or another such file in the same directory,
/// even when a file or a folder `thing` is there. It does not for a
/// folder that ends in `\`, for the extended form (`\\?\C:\...`,
/// `\\?\UNC\server\share\...`) or for a name with an extension. So a
/// folder gets the `\` and a file with no extension the extended form;
/// any other file is given as it is, since some programs do not take
/// the extended form. A file's device path (`\\.\...`) is also given as
/// it is: it is no network path, and has no extended form.
pub fn shell_path(path: &str, is_dir: bool) -> String {
    const EXTENDED: &str = r"\\?\";
    const DEVICE: &str = r"\\.\";
    if is_dir {
        let end = if path.ends_with('\\') { "" } else { r"\" };
        return format!("{path}{end}");
    }
    if path.starts_with(EXTENDED) || path.starts_with(DEVICE) || has_windows_extension(path) {
        return path.to_owned();
    }
    match path.strip_prefix(r"\\") {
        Some(share) => format!(r"{EXTENDED}UNC\{share}"),
        None => format!("{EXTENDED}{path}"),
    }
}

/// Whether Windows sees an extension in the file name of `path`
/// (`PathFindExtension`): something after the last dot, with no space in
/// it. `.gitignore` is all extension, unlike to `Path::extension`, and
/// `report v1.0 final` has none.
fn has_windows_extension(path: &str) -> bool {
    let name = path.rsplit('\\').next().unwrap_or_default();
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| !ext.is_empty() && !ext.contains(' '))
}

/// Opens `path` in the program Windows associates with it: the shell's
/// `open` (`ShellExecuteW`), which starts that program itself. No
/// command line is built and no shell parses one, so nothing in the
/// path can run as a command. The shell is given the absolute path in
/// [`shell_path`]'s form, so a program beside the file is not run in its
/// place. Returns once the shell has handed the file on; the error is
/// [`shell_execute_result`]'s reason, or that the path cannot be made
/// absolute or is not valid Unicode: such a path is never opened as
/// typed. Elsewhere there is no shell's open: an [`opener`] program
/// opens a file.
pub fn shell_open(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        windows::shell_open(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("the shell's open (ShellExecuteW) exists on Windows only".to_owned())
    }
}

#[cfg(windows)]
mod windows {
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows_sys::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    /// UTF-16 ending in a NUL; `None` when `text` holds a NUL itself.
    fn wide(text: &std::ffi::OsStr) -> Option<Vec<u16>> {
        let mut wide: Vec<u16> = text.encode_wide().collect();
        if wide.contains(&0) {
            return None;
        }
        wide.push(0);
        Some(wide)
    }

    pub(super) fn shell_open(path: &Path) -> Result<(), String> {
        let path = std::path::absolute(path)
            .map_err(|error| format!("the path cannot be made absolute: {error}"))?;
        let text = path.to_str().ok_or("the path is not valid Unicode")?;
        let given = super::shell_path(text, path.is_dir());
        let file = wide(given.as_ref()).ok_or("the path holds a NUL character")?;
        let verb = wide("open".as_ref()).expect("no NUL in `open`");
        // The shell may hand the file to an extension that COM
        // activates: COM is initialised on this thread first, as
        // `ShellExecuteW`'s documentation asks. A thread that has it in
        // another mode already is left as it is.
        // SAFETY: the reserved argument is null, as required.
        let initialised = unsafe {
            CoInitializeEx(
                std::ptr::null(),
                (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
            )
        } >= 0;
        // SAFETY: `verb` and `file` are NUL-terminated UTF-16 that
        // outlive the call; no window, parameters or directory.
        let returned = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                file.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        } as isize;
        if initialised {
            // SAFETY: balances the successful `CoInitializeEx` above.
            unsafe { CoUninitialize() };
        }
        super::shell_execute_result(returned)
    }
}

/// What a program run with [`run`] reads on its standard input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// Nothing: its first read is the end.
    Closed,
    /// These bytes, then the end.
    Bytes(Vec<u8>),
    /// pathlamp's own standard input.
    Inherit,
    /// The controlling terminal ([`tty::input_device`](crate::tty::input_device)),
    /// opened for reading: the keys, for a program that holds the
    /// terminal while pathlamp's own standard input may be a pipe.
    Terminal,
}

/// Where a standard output stream of a program run with [`run`] goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Output {
    /// Into the [`Finished`] result, up to the limit.
    Capture,
    /// pathlamp's own stream.
    Inherit,
    /// Nowhere: no pipe is kept, so that the program can write also
    /// after pathlamp has ended.
    Nowhere,
}

/// A program to [`run`].
#[derive(Debug, Clone)]
pub struct RunSpec {
    /// The program, found already ([`resolve`]).
    pub program: PathBuf,
    /// Its arguments, one element each, as the system's own strings:
    /// an argument that is a path is given with its own bytes.
    pub args: Vec<OsString>,
    /// Variables to set (`Some`) or remove (`None`) in the environment
    /// it inherits from pathlamp.
    pub env: Vec<(OsString, Option<OsString>)>,
    pub stdin: Input,
    pub stdout: Output,
    pub stderr: Output,
    /// The most bytes kept of each captured stream; the rest is read
    /// and dropped.
    pub limit: usize,
    /// On a Unix, a process group of its own (`true`), or pathlamp's,
    /// which is the terminal's foreground group when pathlamp holds
    /// the terminal (`false`): a program that is to read the terminal
    /// and get its signals stays there.
    pub own_group: bool,
}

/// A captured stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Captured {
    /// At most the limit.
    pub bytes: Vec<u8>,
    /// The program wrote more than the limit.
    pub truncated: bool,
}

/// A program that has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finished {
    /// Its exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// The signal that ended it, on a Unix.
    pub signal: Option<i32>,
    pub stdout: Captured,
    pub stderr: Captured,
}

/// A program started by [`run`].
#[derive(Debug)]
pub struct Running {
    child: std::process::Child,
    group: Option<u32>,
    /// The list it is on ([`run_listed`]).
    list: Option<&'static Listed>,
    /// Whether it was seen to have ended.
    ended: bool,
    stdin: Option<JoinHandle<()>>,
    stdout: Option<Reader>,
    stderr: Option<Reader>,
}

/// The thread that reads a captured stream until it is closed, by the
/// program and by everything that has inherited it.
#[derive(Debug)]
struct Reader {
    thread: JoinHandle<()>,
    /// Nothing is sent: it is disconnected when the thread is through.
    through: Receiver<()>,
    /// What was read; `None` once it is taken, and no more is wanted.
    read: Arc<Mutex<Option<Captured>>>,
}

impl Reader {
    /// Reads `stream`, keeping at most `limit` bytes.
    fn start(stream: impl io::Read + Send + 'static, limit: usize) -> Reader {
        let (reads, through) = mpsc::channel::<()>();
        let read = Arc::new(Mutex::new(Some(Captured::default())));
        let kept = Arc::clone(&read);
        let thread = std::thread::spawn(move || {
            let _reads = reads;
            capture(stream, limit, &kept);
        });
        Reader {
            thread,
            through,
            read,
        }
    }

    /// Waits at most `limit` for the stream to be closed; `true` when it
    /// is, and all of it read.
    fn is_through(&self, limit: Duration) -> bool {
        self.through.recv_timeout(limit) == Err(RecvTimeoutError::Disconnected)
    }

    /// What it has read until now. The thread ends when the stream is
    /// closed or something more comes, which nobody waits for.
    fn take(self) -> Captured {
        let mut read = self.read.lock().unwrap_or_else(|e| e.into_inner());
        read.take().unwrap_or_default()
    }

    /// All that comes until the stream is closed.
    fn join(self) -> Captured {
        let Reader { thread, read, .. } = self;
        let _ = thread.join();
        let mut read = read.lock().unwrap_or_else(|e| e.into_inner());
        read.take().unwrap_or_default()
    }
}

impl Running {
    /// Its process id.
    pub fn pid(&self) -> u32 {
        self.child.id()
    }

    /// Its process group, on a Unix: its own, numbered as its pid.
    pub fn group(&self) -> Option<u32> {
        self.group
    }

    /// Whether it has ended; the result is kept for
    /// [`wait`](Running::wait).
    fn has_ended(&mut self) -> io::Result<bool> {
        if !self.ended {
            self.ended = match self.list {
                Some(list) => list.has_ended(&mut self.child)?,
                None => self.child.try_wait()?.is_some(),
            };
        }
        Ok(self.ended)
    }

    /// Waits for it to end, and takes it off the list. From then on the
    /// number of its group may be another's.
    fn status(&mut self) -> io::Result<ExitStatus> {
        while self.list.is_some() && !self.wait_timeout(LISTED_SLICE)? {}
        match self.list.take() {
            Some(list) => list.status(&mut self.child, self.group),
            None => self.child.wait(),
        }
    }

    /// Waits at most `limit` for it to end; `true` when it has. The
    /// result is kept for [`wait`](Running::wait).
    pub fn wait_timeout(&mut self, limit: Duration) -> io::Result<bool> {
        let deadline = Instant::now() + limit;
        loop {
            if self.has_ended()? {
                return Ok(true);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(false);
            }
            std::thread::sleep(left.min(POLL));
        }
    }

    /// Waits at most `limit` for its captured streams to be closed; `true`
    /// when they are. After its end that is not so while something that it
    /// started has one of them open.
    pub fn output_closed(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        [&self.stdout, &self.stderr]
            .into_iter()
            .flatten()
            .all(|reader| reader.is_through(deadline.saturating_duration_since(Instant::now())))
    }

    /// Ends what is left of the process group of a program that has ended
    /// ([`wait_timeout`](Running::wait_timeout)), when something still has
    /// a captured stream open: asks with a termination signal, and insists
    /// when a stream is still open after `grace`. What has left the group
    /// is not ended, nor is anything where there are no groups.
    ///
    /// Only for a program started by [`run_listed`]: the number of its
    /// group is no other's until [`finish`](Running::finish).
    pub fn end_left(&mut self, grace: Duration) {
        use crate::signals::{Signal, send_to_group};
        let Some(group) = self.group.filter(|_| self.list.is_some()) else {
            return;
        };
        if self.output_closed(Duration::ZERO) {
            return;
        }
        // There is nobody to tell of a failure: the program has ended.
        let _ = send_to_group(group, Signal::Term);
        if !self.output_closed(grace) {
            let _ = send_to_group(group, Signal::Kill);
        }
    }

    /// Ends it and everything it started in its process group: asks
    /// with a termination signal, and after `grace` insists. Returns
    /// once the program itself is gone, or, never later than a grace
    /// after insisting, with an error naming it when it could not be
    /// ended: a signal was refused, or it lives on after the insisting
    /// one.
    ///
    /// The group is the program's own (see [`run`]), never pathlamp's.
    pub fn kill_group(&mut self, grace: Duration) -> io::Result<()> {
        #[cfg(unix)]
        {
            self.kill_group_with(grace, crate::signals::send_to_group)
        }
        #[cfg(not(unix))]
        {
            let _ = grace;
            self.kill_and_wait()
        }
    }

    /// [`kill_group`](Running::kill_group) with the signal sender given,
    /// so that a refused signal can be tested.
    #[cfg(unix)]
    fn kill_group_with(
        &mut self,
        grace: Duration,
        send_to_group: impl Fn(u32, crate::signals::Signal) -> io::Result<()>,
    ) -> io::Result<()> {
        use crate::signals::Signal;
        let group = self.group.expect("a program run on a Unix leads a group");
        let pid = self.pid();
        // A group with no member left is not an error: the program
        // ended by itself first. A refusal asks whether the leader has
        // ended (and reaps it), which is what `EPERM` turns on.
        let send = |running: &mut Self, signal| match send_to_group(group, signal) {
            Err(error) if !group_already_gone(&error, running.has_ended()?) => Err(io::Error::new(
                error.kind(),
                format!("could not end the program (process {pid}): {error}"),
            )),
            _ => Ok(()),
        };
        send(self, Signal::Term)?;
        let ended = self.wait_timeout(grace)?;
        // What the program started may outlive it, or ignore the
        // request: the group is ended whether or not it is.
        send(self, Signal::Kill)?;
        if !ended && !self.wait_timeout(grace)? {
            return Err(io::Error::other(format!(
                "could not end the program (process {pid}): it still runs {grace:?} after it was killed"
            )));
        }
        self.status().map(drop)
    }

    /// Ends it, and only it, by its process id: asks with a termination
    /// signal, and after `grace` insists. Returns once it is gone. For a
    /// program in pathlamp's own process group, which
    /// [`kill_group`](Running::kill_group) must never signal.
    pub fn kill(&mut self, grace: Duration) -> io::Result<()> {
        #[cfg(unix)]
        {
            use crate::signals::{Signal, send};
            // Asked while it has not been reaped: the pid is still its own.
            if !self.has_ended()? {
                send(self.pid(), Signal::Term)?;
                if !self.wait_timeout(grace)? {
                    send(self.pid(), Signal::Kill)?;
                }
            }
            self.status().map(drop)
        }
        #[cfg(not(unix))]
        {
            let _ = grace;
            self.kill_and_wait()
        }
    }

    /// Ends the program, where there are no signals to ask with, and
    /// waits for it. One that has already ended is not an error.
    #[cfg(not(unix))]
    fn kill_and_wait(&mut self) -> io::Result<()> {
        match self.child.kill() {
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => Ok(()),
            other => other,
        }?;
        self.child.wait().map(drop)
    }

    /// Waits for it to end and for its streams to close.
    pub fn wait(mut self) -> io::Result<Finished> {
        let status = self.status()?;
        let joined = |reader: Option<Reader>| reader.map(Reader::join).unwrap_or_default();
        let stdout = joined(self.stdout.take());
        let stderr = joined(self.stderr.take());
        if let Some(stdin) = self.stdin.take() {
            let _ = stdin.join();
        }
        Ok(Running::finished(status, stdout, stderr))
    }

    /// Its result, with what it and all it started have written until now,
    /// for a program that has ended ([`wait_timeout`](Running::wait_timeout)):
    /// unlike [`wait`](Running::wait) this does not wait for its streams to
    /// close.
    pub fn finish(mut self) -> io::Result<Finished> {
        let status = self.status()?;
        let taken = |reader: Option<Reader>| reader.map(Reader::take).unwrap_or_default();
        let stdout = taken(self.stdout.take());
        let stderr = taken(self.stderr.take());
        Ok(Running::finished(status, stdout, stderr))
    }

    fn finished(status: ExitStatus, stdout: Captured, stderr: Captured) -> Finished {
        #[cfg(unix)]
        let signal = std::os::unix::process::ExitStatusExt::signal(&status);
        #[cfg(not(unix))]
        let signal = None;
        Finished {
            code: status.code(),
            signal,
            stdout,
            stderr,
        }
    }
}

/// How many times [`run`] tries again when the program is busy: a file
/// just written may still be open for writing in a child forked by
/// another thread, which has not yet run its program.
const BUSY_RETRIES: u32 = 20;

/// Starts `spec.program` with its standard streams as `spec` says, in a
/// process group of its own on a Unix, and returns without waiting. As
/// with [`start`] there is no shell. Its stdin is written, and its
/// captured streams read, each on a thread of its own, so a program
/// that fills a pipe never blocks the others.
pub fn run(spec: RunSpec) -> Result<Running, StartError> {
    use std::process::{Command, Stdio};

    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
    apply_env(&mut command, &spec.env);
    command.stdin(match spec.stdin {
        Input::Closed => Stdio::null(),
        Input::Bytes(_) => Stdio::piped(),
        Input::Inherit => Stdio::inherit(),
        Input::Terminal => {
            Stdio::from(
                crate::tty::open_device().map_err(|source| StartError::Spawn {
                    program: spec.program.display().to_string(),
                    source,
                })?,
            )
        }
    });
    let stdio = |output: Output| match output {
        Output::Capture => Stdio::piped(),
        Output::Inherit => Stdio::inherit(),
        Output::Nowhere => Stdio::null(),
    };
    command
        .stdout(stdio(spec.stdout))
        .stderr(stdio(spec.stderr));
    #[cfg(unix)]
    if spec.own_group {
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
    } else {
        // In pathlamp's group the program gets the terminal's interrupt
        // keys, which pathlamp may be ignoring meanwhile
        // ([`crate::signals::ignore_interrupts`]): an ignored signal
        // stays ignored across `exec`, so their default action is put
        // back in the child, as `system(3)` does.
        // SAFETY: the closure runs between fork and exec and only calls
        // `signal`, which is async-signal-safe.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut command, || {
                for signal in crate::signals::INTERRUPT_NUMBERS {
                    libc::signal(signal, libc::SIG_DFL);
                }
                Ok(())
            });
        }
    }
    let mut tries = 0;
    let mut child = loop {
        match command.spawn() {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy && tries < BUSY_RETRIES =>
            {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            other => {
                break other.map_err(|source| StartError::Spawn {
                    program: spec.program.display().to_string(),
                    source,
                })?;
            }
        }
    };
    let stdin = match (spec.stdin, child.stdin.take()) {
        (Input::Bytes(bytes), Some(mut pipe)) => Some(std::thread::spawn(move || {
            use std::io::Write;
            // A program that stops reading early closes the pipe; what it
            // did not read is not an error of the run.
            let _ = pipe.write_all(&bytes);
        })),
        _ => None,
    };
    let limit = spec.limit;
    let stdout = child.stdout.take().map(|pipe| Reader::start(pipe, limit));
    let stderr = child.stderr.take().map(|pipe| Reader::start(pipe, limit));
    let group = (cfg!(unix) && spec.own_group).then(|| child.id());
    Ok(Running {
        child,
        group,
        list: None,
        ended: false,
        stdin,
        stdout,
        stderr,
    })
}

/// The programs started by [`run_listed`].
static LISTED: Listed = Listed::new();

/// [`run`] for a program that only pathlamp has a use for, and that has
/// nothing to tidy up: it does not outlive pathlamp, which calls
/// [`end_listed`] when it ends. After that call none is started.
///
/// `spec` must ask for a process group of its own. Where there are no
/// process groups the program is not ended.
pub fn run_listed(spec: RunSpec) -> Result<Running, StartError> {
    run_listed_in(&LISTED, spec)
}

fn run_listed_in(list: &'static Listed, spec: RunSpec) -> Result<Running, StartError> {
    let mut running = list
        .start(|| run(spec), Running::group)
        .unwrap_or(Err(StartError::Ending))?;
    running.list = Some(list);
    Ok(running)
}

/// Ends the programs started by [`run_listed`] that still run, for the end
/// of pathlamp, and has no other one start. It does not wait for them: it
/// asks everything in their process groups with a termination signal, and
/// at once insists with the program itself, which may have inherited that
/// it ignores such a request. What the program started and does not heed
/// the request is left.
///
/// From then on each of them counts as running, whatever became of it:
/// nobody is to report an end that is only pathlamp's own. Calling it again
/// is harmless.
pub fn end_listed() {
    LISTED.end();
}

/// Reads `stream` into `captured` to its end, or until that is taken,
/// keeping at most `limit` bytes.
fn capture(mut stream: impl io::Read, limit: usize, captured: &Mutex<Option<Captured>>) {
    let mut buffer = [0u8; 64 * 1024];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => {
                let mut captured = captured.lock().unwrap_or_else(|e| e.into_inner());
                let Some(captured) = captured.as_mut() else {
                    break;
                };
                let room = limit.saturating_sub(captured.bytes.len());
                captured.bytes.extend_from_slice(&buffer[..n.min(room)]);
                captured.truncated |= n > room;
            }
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
}

/// Finds the program `run` names: `~/…` under `home`, an absolute path
/// as written, and a bare name in the absolute directories of `path` in
/// order. A relative path with a directory in it, and a relative or
/// empty entry of `path`, would be the working directory's: never
/// searched. On Windows each of these is looked for under the names of
/// [`program_names_on`], with this process's `PATHEXT`. `None` when no
/// executable file is found.
pub fn resolve(program: &str, home: Option<&Path>, path: Option<&OsStr>) -> Option<PathBuf> {
    if let Some(rest) = program.strip_prefix("~/") {
        let home = home.filter(|home| home.is_absolute())?;
        return first_executable(program_names(rest).iter().map(|name| home.join(name)));
    }
    let as_written = Path::new(program);
    if as_written.is_absolute() {
        return first_executable(program_names(program).into_iter().map(PathBuf::from));
    }
    let mut components = as_written.components();
    let bare = matches!(
        (components.next(), components.next()),
        (Some(std::path::Component::Normal(_)), None)
    );
    if !bare {
        return None;
    }
    find_in_dirs(program, path?)
}

/// Makes the program `command` starts end with SIGKILL when the thread
/// that started it ends, also when the whole process is killed and runs
/// no `Drop`; for the tests, so that a killed test leaves no server
/// behind. On Linux only (`PR_SET_PDEATHSIG`); elsewhere it does
/// nothing.
///
/// The kernel watches the starting *thread*, not the process: a program
/// started from a thread that ends before the program should is killed
/// then.
pub fn die_with_parent(command: &mut std::process::Command) -> &mut std::process::Command {
    #[cfg(target_os = "linux")]
    {
        // `pid_t` holds every process id the kernel gives out.
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: the closure runs between fork and exec and only calls
        // `prctl`, `getppid` and `_exit`, which are async-signal-safe.
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(command, move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                    return Err(io::Error::last_os_error());
                }
                // The parent may have died before the request was made.
                if libc::getppid() != parent {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
    }
    command
}

/// Whether an error from signalling the program's own group means that
/// no member is left to signal.
///
/// `ESRCH` is the answer where no process is in the group. macOS
/// answers `EPERM` instead when the group's remaining members are all
/// zombies (its leader was reaped, and the rest await launchd): killpg
/// is refused for such a group. So `EPERM` means gone only when
/// `leader_reaped`: with the leader still running it is the refusal it
/// says, as on Linux for members that changed their real user (`sudo`,
/// a setuid program).
#[cfg(unix)]
fn group_already_gone(error: &io::Error, leader_reaped: bool) -> bool {
    match error.raw_os_error() {
        Some(libc::ESRCH) => true,
        Some(libc::EPERM) => leader_reaped,
        _ => false,
    }
}

#[cfg(test)]
mod shell_path_tests {
    use super::shell_path;

    #[test]
    fn a_device_path_is_no_network_path() {
        for path in [r"\\.\NUL", r"\\.\C:\work\LICENSE", r"\\.\pipe\a"] {
            assert_eq!(shell_path(path, false), path);
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::in_turns::in_turns;

    #[test]
    fn a_group_with_nothing_left_to_signal_is_gone() {
        // macOS (BSD) answers EPERM, not ESRCH, when it signals a group
        // whose remaining members are all zombies (here: the shell was
        // reaped, and its `sleep` died and awaits launchd). The group is
        // pathlamp's own, under its own user, so EPERM with the leader
        // reaped means no member is left that the signal could change.
        let error = |code| io::Error::from_raw_os_error(code);
        assert!(group_already_gone(&error(libc::ESRCH), true));
        assert!(group_already_gone(&error(libc::ESRCH), false));
        assert!(group_already_gone(&error(libc::EPERM), true));
        assert!(!group_already_gone(&error(libc::EINVAL), true));
        assert!(!group_already_gone(&error(libc::EINTR), true));
    }

    #[test]
    fn a_refused_signal_with_the_leader_still_there_is_not_a_gone_group() {
        // On Linux EPERM also means members that changed their real uid
        // (sudo, a setuid program): the group is not gone.
        let error = |code| io::Error::from_raw_os_error(code);
        assert!(!group_already_gone(&error(libc::EPERM), false));
        assert!(!group_already_gone(&error(libc::EINVAL), false));
    }

    #[test]
    fn kill_group_returns_an_error_within_a_bound_when_the_signals_are_refused() {
        use std::os::unix::fs::PermissionsExt;
        use std::sync::mpsc;
        let grace = Duration::from_millis(200);
        // A busy machine can make the call longer: the fastest of some
        // counts.
        let attempt = || {
            let dir = std::env::temp_dir().join(format!("pathlamp-kge-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let script = dir.join("p");
            std::fs::write(&script, "#!/bin/sh\nexec sleep 60\n").unwrap();
            std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
            let running = run(RunSpec {
                program: script,
                args: Vec::new(),
                env: Vec::new(),
                stdin: Input::Closed,
                stdout: Output::Capture,
                stderr: Output::Capture,
                limit: 1024,
                own_group: true,
            })
            .unwrap();
            let pid = running.pid();
            let (done, result) = mpsc::channel();
            let worker = std::thread::spawn(move || {
                let mut running = running;
                let started = Instant::now();
                let outcome = running
                    .kill_group_with(grace, |_, _| Err(io::Error::from_raw_os_error(libc::EPERM)));
                let _ = done.send((outcome.is_err(), started.elapsed()));
                running
            });
            let answer = result.recv_timeout(grace * 10);
            // Whatever happened, end the real program so that the thread ends.
            let _ = crate::signals::send_to_group(pid, crate::signals::Signal::Kill);
            let running = worker.join().unwrap();
            let _ = running.wait();
            let _ = std::fs::remove_dir_all(&dir);
            let (is_err, took) =
                answer.expect("kill_group did not return: it waits without a bound");
            assert!(is_err, "refused signals must be an error, not Ok");
            [took]
        };
        in_turns(1, attempt, |&[took]| took <= grace * 3)
            .unwrap_or_else(|[took]| panic!("took {took:?}, more than 3 x the grace"));
    }

    #[test]
    fn kill_group_gives_up_a_grace_after_insisting_when_the_program_lives_on() {
        // Signals that are accepted but change nothing: the wait after
        // the insisting one is bounded too.
        use std::sync::mpsc;
        let grace = Duration::from_millis(200);
        // A busy machine can make the call longer: the fastest of some
        // counts.
        let attempt = || {
            let running = run(RunSpec {
                program: "sleep".into(),
                args: vec!["60".into()],
                env: Vec::new(),
                stdin: Input::Closed,
                stdout: Output::Capture,
                stderr: Output::Capture,
                limit: 1024,
                own_group: true,
            })
            .unwrap();
            let pid = running.pid();
            let (done, result) = mpsc::channel();
            let worker = std::thread::spawn(move || {
                let mut running = running;
                let started = Instant::now();
                let outcome = running.kill_group_with(grace, |_, _| Ok(()));
                let _ = done.send((
                    outcome.map_err(|error| error.to_string()),
                    started.elapsed(),
                ));
                running
            });
            let answer = result.recv_timeout(grace * 10);
            let _ = crate::signals::send_to_group(pid, crate::signals::Signal::Kill);
            let _ = worker.join().unwrap().wait();
            let (outcome, took) =
                answer.expect("kill_group did not return: it waits without a bound");
            let message = outcome.expect_err("a program that lives on must be an error, not Ok");
            assert!(message.contains(&pid.to_string()), "{message}");
            assert!(took >= grace * 2, "took {took:?}, less than 2 x the grace");
            [took]
        };
        in_turns(1, attempt, |&[took]| took <= grace * 3)
            .unwrap_or_else(|[took]| panic!("took {took:?}, more than 3 x the grace"));
    }

    /// A list of the test's own, and `sh` running `script` on it.
    fn listed(script: &str) -> (&'static Listed, Result<Running, StartError>) {
        let list: &'static Listed = Box::leak(Box::new(Listed::new()));
        (list, run_listed_in(list, sh(script)))
    }

    fn sh(script: &str) -> RunSpec {
        RunSpec {
            program: "/bin/sh".into(),
            args: vec!["-c".into(), script.into()],
            env: Vec::new(),
            stdin: Input::Closed,
            stdout: Output::Capture,
            stderr: Output::Capture,
            limit: 1024,
            own_group: true,
        }
    }

    /// Whether soon no process of the group `group` is left. The signal it
    /// asks with changes nothing.
    fn soon_gone(group: u32) -> bool {
        let give_up = Instant::now() + Duration::from_secs(10);
        while crate::signals::send_to_group(group, crate::signals::Signal::Cont).is_ok() {
            if Instant::now() > give_up {
                return false;
            }
            std::thread::sleep(POLL);
        }
        true
    }

    /// Waits for the end of a program whose [`Running`] no longer tells.
    fn exit_signal(running: &mut Running) -> Option<i32> {
        let give_up = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = running.child.try_wait().unwrap() {
                return std::os::unix::process::ExitStatusExt::signal(&status);
            }
            if Instant::now() > give_up {
                let _ = running.child.kill();
                panic!("not ended");
            }
            std::thread::sleep(POLL);
        }
    }

    #[test]
    fn the_programs_on_the_list_are_ended_with_what_they_started() {
        let (list, running) = listed("sleep 60 & exec sleep 60");
        let mut first = running.unwrap();
        let mut second = run_listed_in(list, sh("exec sleep 60")).unwrap();
        list.end();
        for running in [&mut first, &mut second] {
            assert!(exit_signal(running).is_some());
            assert!(soon_gone(running.pid()));
        }
    }

    #[test]
    fn a_program_on_the_list_that_does_not_heed_the_request_is_ended() {
        let (list, running) = listed("trap '' TERM; echo; exec sleep 60");
        let mut running = running.unwrap();
        // Time for it to say so; ended before that it is ended as well.
        std::thread::sleep(Duration::from_millis(300));
        list.end();
        assert_eq!(exit_signal(&mut running), Some(libc::SIGKILL));
    }

    #[test]
    fn after_the_end_no_program_of_the_list_starts() {
        let (list, running) = listed("exit 0");
        running.unwrap().wait().unwrap();
        list.end();
        let error = run_listed_in(list, sh("exit 0")).map(|r| r.pid());
        assert!(matches!(error, Err(StartError::Ending)), "{error:?}");
    }

    #[test]
    fn after_the_end_nobody_is_told_that_a_program_of_the_list_ended() {
        let (list, running) = listed("exec sleep 60");
        let mut running = running.unwrap();
        list.end();
        let told = running.wait_timeout(Duration::from_millis(300)).unwrap();
        assert!(!told);
        exit_signal(&mut running);
    }

    /// Its number may be another's by then.
    #[test]
    fn a_program_that_has_ended_is_no_longer_on_the_list() {
        let (list, running) = listed("exit 3");
        let finished = running.unwrap().wait().unwrap();
        assert_eq!(finished.code, Some(3));
        let mut cancelled = run_listed_in(list, sh("exec sleep 60")).unwrap();
        cancelled.kill_group(Duration::from_secs(10)).unwrap();
        assert_eq!(list.groups(), []);
        // One whose end was seen before pathlamp's tells it after that too.
        let mut seen = run_listed_in(list, sh("exit 4")).unwrap();
        while !seen.wait_timeout(POLL).unwrap() {}
        list.end();
        assert_eq!(seen.wait().unwrap().code, Some(4));
    }

    /// Lines of `sh` that start a process, which `$!` names then, that
    /// keeps the output open, outside the group.
    const LEAVES_THE_GROUP: &str = "perl -e 'use POSIX; POSIX::setsid(); exec \"sleep\", \"60\"' &";

    /// The process that a script names on a line of its output, ended when
    /// dropped.
    struct Left(u32);

    impl Left {
        fn named_in(output: &Captured) -> Left {
            let text = String::from_utf8_lossy(&output.bytes);
            Left(text.trim().parse().unwrap())
        }
    }

    impl Drop for Left {
        fn drop(&mut self) {
            let _ = crate::signals::send(self.0, crate::signals::Signal::Kill);
        }
    }

    #[track_caller]
    fn wait_for_the_end(running: &mut Running) {
        assert!(running.wait_timeout(Duration::from_secs(20)).unwrap());
    }

    #[test]
    fn a_program_that_has_ended_is_finished_with_what_was_read_while_another_has_its_output() {
        let (_, running) = listed(&format!("{LEAVES_THE_GROUP} echo $!; exit 3"));
        let mut running = running.unwrap();
        wait_for_the_end(&mut running);
        assert!(!running.output_closed(Duration::from_millis(300)));
        let finished = running.finish().unwrap();
        let left = Left::named_in(&finished.stdout);
        assert_eq!(finished.code, Some(3));
        assert!(crate::signals::send(left.0, crate::signals::Signal::Cont).is_ok());
    }

    #[test]
    fn what_is_left_and_has_the_output_open_is_ended_also_when_it_does_not_heed_the_request() {
        for script in ["sleep 60 &", "(trap '' TERM; echo; exec sleep 60) &"] {
            let (_, running) = listed(script);
            let mut running = running.unwrap();
            wait_for_the_end(&mut running);
            // Time for it to say so; ended before that it is ended as well.
            assert!(!running.output_closed(Duration::from_millis(300)));
            running.end_left(Duration::from_millis(100));
            assert!(running.output_closed(Duration::from_secs(10)), "{script}");
            assert_eq!(running.finish().unwrap().code, Some(0));
        }
    }

    /// Until then the number of its group is no other's.
    #[test]
    fn a_program_that_has_ended_stays_on_the_list_until_it_is_finished() {
        let (list, running) = listed("sleep 60 &");
        let mut running = running.unwrap();
        wait_for_the_end(&mut running);
        assert_eq!(list.groups(), [running.pid()]);
        list.end();
        assert!(running.output_closed(Duration::from_secs(10)));
        assert_eq!(running.finish().unwrap().code, Some(0));
        assert_eq!(list.groups(), []);
    }

    /// However it ends: a status that nobody asks for leaves a zombie.
    #[test]
    fn a_program_that_is_killed_alone_is_off_the_list() {
        for script in ["exit 0", "exec sleep 60", "trap '' TERM; exec sleep 60"] {
            let (list, running) = listed(script);
            let mut running = running.unwrap();
            // Time to end, or to say that it does not heed the request.
            let _ = running.wait_timeout(Duration::from_millis(300)).unwrap();
            running.kill(Duration::from_millis(200)).unwrap();
            assert_eq!(list.groups(), [], "{script}");
        }
    }
}
