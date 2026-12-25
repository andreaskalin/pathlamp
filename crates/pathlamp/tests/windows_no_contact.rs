//! A document that names servers, opened in the viewer, printed and asked
//! for its links, contacts none of them, and neither does a `tags` file
//! that names files there. On the built binary. These tests only exist on
//! Windows, and run on the Windows CI job.
//!
//! **What stands for a server** is this machine, and no other is named.
//! Each path in the document leads to a trap of its own, a named pipe that
//! counts who opens it: Windows opens a pipe also when a program only asks
//! whether it is there. `\\127.0.0.1\pipe\x` is reached through the
//! network client as a file on another server is, and `\\.\pipe\x`
//! without it. One path, `\\127.0.0.1@<port>\...`, leads to a TCP port
//! instead, through the WebClient service.
//!
//! **That a trap would have shown a contact** is said for each form by a
//! control. For the pipes named without the network it must be shown; a
//! runner may lack the services the others need, and then the control
//! says on standard error `NOT SHOWN` and which.
#![cfg(windows)]

mod pseudo_console;

use std::fs;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use pseudo_console::{DEADLINE, PATHLAMP, start, type_keys, wait};
use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_TYPE_BYTE,
    PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};

/// `work`'s result, unless it takes longer than the deadline.
fn in_time<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || sender.send(work()));
    receiver.recv_timeout(DEADLINE).ok()
}

// The traps.

/// What a path in the document leads to.
enum Place {
    /// The pipe of this name.
    Pipe(String),
    /// This TCP port of 127.0.0.1.
    Port(u16),
}

/// One path that names a server, and who came to where it leads.
struct Trap {
    /// The path as it is written in the document.
    written: String,
    /// The path itself: `written` with its percent-escapes decoded.
    path: String,
    /// Whether a contact needs a network service of Windows.
    by_network: bool,
    place: Place,
    contacts: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

/// The paths of pipes, `NAME` for the pipe's name, and whether the way
/// there is through the network client.
const PIPES: [(&str, bool); 11] = [
    (r"\\.\pipe\NAME", false),
    ("//./pipe/NAME", false),
    (r"\\?\GLOBALROOT\Device\NamedPipe\NAME", false),
    (r"\\127.0.0.1\pipe\NAME", true),
    ("//127.0.0.1/pipe/NAME", true),
    (r"\/LocalHost/pipe\NAME", true),
    (r"%5C%5C127.0.0.1%5Cpipe%5CNAME", true),
    (r"\\?\UNC\127.0.0.1\pipe\NAME", true),
    (r"\\.\UNC\127.0.0.1\pipe\NAME", true),
    (r"\\.\C:\..\UNC\127.0.0.1\pipe\NAME", true),
    (r"\??\UNC\127.0.0.1\pipe\NAME", true),
];

/// A trap for each form.
fn traps() -> Vec<Trap> {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let mut traps: Vec<Trap> = PIPES
        .iter()
        .map(|(form, by_network)| {
            let number = MADE.fetch_add(1, Ordering::SeqCst);
            // An extension, so that it is seen as a path in prose.
            let name = format!("pathlamp-contact-{}-{number}.md", std::process::id());
            let written = form.replace("NAME", &name);
            Trap::pipe(written, *by_network, name)
        })
        .collect();
    traps.push(Trap::port());
    traps
}

impl Trap {
    fn pipe(written: String, by_network: bool, name: String) -> Trap {
        let local = local(&name);
        let wide: Vec<u16> = local.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: the name ends with a NUL and outlives the call, and no
        // security attributes are passed.
        let pipe = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                64,
                64,
                0,
                null(),
            )
        };
        assert_ne!(pipe, INVALID_HANDLE_VALUE, "{}", io::Error::last_os_error());
        let trap = Trap::new(written, by_network, Place::Pipe(name));
        let (contacts, stop) = (Arc::clone(&trap.contacts), Arc::clone(&trap.stop));
        // A handle is a pointer, which does not go to a thread as it is.
        let pipe = pipe as usize;
        thread::spawn(move || {
            let pipe = pipe as HANDLE;
            loop {
                // SAFETY: the pipe is open until this thread closes it,
                // and there is no overlapped structure.
                let came = unsafe {
                    ConnectNamedPipe(pipe, null_mut()) != 0
                        // Already there, or there and gone.
                        || matches!(GetLastError(), ERROR_PIPE_CONNECTED | ERROR_NO_DATA)
                };
                if !came || stop.load(Ordering::SeqCst) {
                    break;
                }
                contacts.fetch_add(1, Ordering::SeqCst);
                // SAFETY: as above.
                unsafe { DisconnectNamedPipe(pipe) };
            }
            // SAFETY: the pipe is closed once, here.
            unsafe { CloseHandle(pipe) };
        });
        trap
    }

    fn port() -> Trap {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let written = format!(r"\\127.0.0.1@{port}\share\x.md");
        let trap = Trap::new(written, true, Place::Port(port));
        let (contacts, stop) = (Arc::clone(&trap.contacts), Arc::clone(&trap.stop));
        thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                contacts.fetch_add(1, Ordering::SeqCst);
                drop(stream);
            }
        });
        trap
    }

    fn new(written: String, by_network: bool, place: Place) -> Trap {
        Trap {
            path: written.replace("%5C", r"\"),
            written,
            by_network,
            place,
            contacts: Arc::default(),
            stop: Arc::default(),
        }
    }

    /// Goes to the place itself, by no path that is tested, and waits
    /// until the trap has counted it: then it has counted all who came
    /// before.
    #[track_caller]
    fn visit(&self) {
        let came = match &self.place {
            Place::Pipe(name) => {
                let local = local(name);
                in_time(move || {
                    let started = Instant::now();
                    loop {
                        let opened = fs::File::options().read(true).write(true).open(&local);
                        match opened {
                            // Ends when the trap, having counted, hangs up.
                            Ok(mut pipe) => {
                                let _ = pipe.read(&mut [0]);
                                return true;
                            }
                            // The trap is between two visitors.
                            Err(_) if started.elapsed() < DEADLINE / 2 => {
                                thread::sleep(Duration::from_millis(5));
                            }
                            Err(error) => panic!("{}: {error}", local.display()),
                        }
                    }
                })
            }
            Place::Port(port) => {
                let port = *port;
                in_time(move || {
                    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
                    let _ = stream.read(&mut [0]);
                    true
                })
            }
        };
        assert_eq!(came, Some(true), "the trap of {} does not work", self.path);
    }

    /// How many came, this process's own visit not counted.
    #[track_caller]
    fn count(&self) -> usize {
        let before = self.contacts.load(Ordering::SeqCst);
        self.visit();
        let all = self.contacts.swap(0, Ordering::SeqCst);
        assert!(all > before, "the trap of {} does not count", self.path);
        all - 1
    }
}

impl Drop for Trap {
    /// Ends the trap's thread: it waits for one more to come.
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        match &self.place {
            Place::Pipe(name) => drop(fs::File::open(local(name))),
            Place::Port(port) => drop(TcpStream::connect(("127.0.0.1", *port))),
        }
    }
}

/// The path of the pipe `name` on this machine.
fn local(name: &str) -> PathBuf {
    PathBuf::from(format!(r"\\.\pipe\{name}"))
}

/// Nobody came to any of `traps`.
#[track_caller]
fn assert_no_contact(traps: &[Trap], what: &str) {
    let contacted: Vec<_> = traps
        .iter()
        .map(|trap| (&trap.path, trap.count()))
        .filter(|(_, count)| *count > 0)
        .collect();
    assert!(contacted.is_empty(), "{what} contacted {contacted:#?}");
}

/// Says `text` also when the test passes: the test runner keeps what
/// `eprintln!` writes.
fn say(text: &str) {
    let _ = writeln!(io::stderr(), "{text}");
}

/// Whether the service that reaches `\\server@port\` runs. When it does
/// not, Windows may ask the network for a machine of that name, so that
/// path is then not looked at, by no control either.
fn web_client_runs() -> bool {
    let output = Command::new("sc.exe").args(["query", "WebClient"]).output();
    output.is_ok_and(|output| String::from_utf8_lossy(&output.stdout).contains("RUNNING"))
}

/// The control: a program that only looks at a path, this one, is seen.
#[test]
fn a_look_at_each_path_is_a_contact_that_shows() {
    let web_client = web_client_runs();
    for trap in traps() {
        if matches!(trap.place, Place::Port(_)) && !web_client {
            say(&format!(
                "NOT SHOWN: the WebClient service does not run, so nothing says that a look \
                 at {} would be seen",
                trap.path
            ));
            continue;
        }
        let path = PathBuf::from(&trap.path);
        let looked = in_time(move || path.exists());
        let seen = trap.count() > 0;
        if trap.by_network && !seen {
            say(&format!(
                "NOT SHOWN: a look at {} was not seen (it ended: {looked:?}), so nothing says \
                 that one by pathlamp would be",
                trap.path
            ));
        }
        assert!(
            seen || trap.by_network,
            "a look at {} is not seen",
            trap.path
        );
    }
}

// The document.

/// A project with `doc.md`, which names the path of every trap in inline
/// code, as a link, and as a link to a heading, and last `there.md`.
struct Desk {
    document: String,
    dir: PathBuf,
    _temp: tempfile::TempDir,
}

const LINKS_PER_TRAP: usize = 2;

impl Desk {
    fn new(traps: &[Trap]) -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("cl-contact-")
            .tempdir()
            .unwrap();
        let dir = PathBuf::from(pseudo_console::plain(temp.path()));
        fs::create_dir(dir.join(".git")).unwrap();
        fs::write(dir.join("there.md"), "# There\n").unwrap();
        let mut text = String::from("# Title\n\n");
        for trap in traps {
            let escaped = trap.written.replace('\\', r"\\");
            text.push_str(&format!(
                "- `{}` [link](<{escaped}>) [heading](<{escaped}#usage>)\n",
                trap.written
            ));
        }
        text.push_str("\nSee there.md here.\n");
        let document = dir.join("doc.md");
        fs::write(&document, text).unwrap();
        Desk {
            document: document.to_str().unwrap().to_owned(),
            dir,
            _temp: temp,
        }
    }
}

/// `command`'s output, given `input`, within the deadline.
fn output_of(mut command: Command, input: String) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    in_time(move || {
        let _ = stdin.write_all(input.as_bytes());
        drop(stdin);
        child.wait_with_output()
    })
    .expect("the command did not end in time")
    .unwrap()
}

/// The answers to `requests`, run one after the other in one fresh core.
#[track_caller]
fn run(requests: &[(&str, Value)]) -> Vec<Value> {
    let input: String = requests
        .iter()
        .enumerate()
        .map(|(id, (method, params))| {
            let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
            format!("{request}\n")
        })
        .collect();
    // Never the configuration of the machine that runs the tests.
    let appdata = tempfile::tempdir().unwrap();
    let mut command = Command::new(PATHLAMP);
    command
        .args(["run", "--batch"])
        .env("APPDATA", appdata.path());
    let output = output_of(command, input);
    let text = String::from_utf8(output.stdout).unwrap();
    let answers: Vec<Value> = text
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    (0..requests.len())
        .map(|id| {
            let answer = answers.iter().find(|answer| answer["id"] == id);
            answer
                .unwrap_or_else(|| panic!("no answer to {:?}: {text}", requests[id]))
                .clone()
        })
        .collect()
}

/// The links of `result` of `kind`.
fn of_kind<'a>(result: &'a Value, kind: &str) -> Vec<&'a Value> {
    let links = result["links"].as_array();
    links
        .unwrap_or_else(|| panic!("no links: {result}"))
        .iter()
        .filter(|link| link["kind"] == kind)
        .collect()
}

/// The path written last is a link and no other is: the detection went
/// through them all.
#[track_caller]
fn assert_only_there_is_implicit(result: &Value) {
    let targets: Vec<_> = of_kind(result, "implicit-path")
        .iter()
        .map(|link| link["target"].as_str().unwrap())
        .collect();
    assert_eq!(targets, ["there.md"], "{result}");
}

#[test]
fn asking_for_the_links_contacts_nobody() {
    let traps = traps();
    let desk = Desk::new(&traps);
    let answers = run(&[
        ("doc.links", json!({"path": desk.document})),
        ("doc.links", json!({"path": desk.document, "check": true})),
        ("doc.open", json!({"path": desk.document})),
        ("doc.links", json!({"check": true})),
    ]);
    assert_no_contact(&traps, "doc.links");
    assert_only_there_is_implicit(&answers[0]["result"]);
    assert_only_there_is_implicit(&answers[1]["result"]);

    let explicit = of_kind(&answers[1]["result"], "explicit");
    assert_eq!(explicit.len(), traps.len() * LINKS_PER_TRAP);
    for (n, link) in explicit.into_iter().enumerate() {
        // From a document on a drive `\??\UNC\...` is a path on it, which
        // is not there: that one may be called broken.
        if traps[n / LINKS_PER_TRAP].path.starts_with(r"\??\") {
            continue;
        }
        assert_eq!(link["unchecked"], true, "{link}");
        assert!(link.get("broken").is_none(), "{link}");
    }
}

#[test]
fn printing_contacts_nobody() {
    let traps = traps();
    let desk = Desk::new(&traps);
    for args in [
        vec!["render", &desk.document],
        vec!["--color=always", "render", &desk.document],
        vec!["-F", &desk.document],
    ] {
        let appdata = tempfile::tempdir().unwrap();
        let mut command = Command::new(PATHLAMP);
        command.args(&args).env("APPDATA", appdata.path());
        let output = output_of(command, String::new());
        let text = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(text.contains("there.md"), "{args:?}: {output:?}");
        assert_no_contact(&traps, &format!("{args:?}"));
    }
}

/// `method` in the session of the viewer, over its control pipe.
fn ctl(session: &str, args: &[&str]) -> Output {
    let mut command = Command::new(PATHLAMP);
    command.args(["ctl", "--session", session]).args(args);
    output_of(command, String::new())
}

/// The viewer opens the document and looks for its implicit links by
/// itself. Then, the control, it follows a link, and that is seen.
#[test]
fn the_viewer_contacts_nobody_until_a_link_is_followed() {
    let traps = traps();
    let desk = Desk::new(&traps);
    let session = format!("cl-contact-{}", std::process::id());
    let terminal = start(&["--session", &session, &desk.document], &[], None);
    wait(&terminal, "the document", |screen| {
        screen.rows()[1] == "# Title"
    });

    let started = Instant::now();
    let links = loop {
        let output = ctl(&session, &["doc.links"]);
        assert!(output.status.success(), "{output:?}");
        let links: Value = serde_json::from_slice(&output.stdout).unwrap();
        if links["complete"] == true {
            break links;
        }
        assert!(started.elapsed() < DEADLINE, "never complete: {links}");
        thread::sleep(Duration::from_millis(50));
    };
    assert_only_there_is_implicit(&links);
    type_keys(&terminal, "G");
    wait(&terminal, "the end of the document", |screen| {
        screen.contains("See there.md here.")
    });
    assert_no_contact(&traps, "the viewer");

    // The first trap needs no network. That the pipe cannot be read as a
    // document is not the matter.
    let link = of_kind(&links, "explicit")[0]["id"].as_str().unwrap();
    ctl(&session, &["nav.follow", &format!("link={link}")]);
    assert!(
        traps[0].count() > 0,
        "a followed link to {} is not seen",
        traps[0].path
    );
    type_keys(&terminal, "q");
}

// A `tags` file.

#[test]
fn a_tags_file_that_names_servers_contacts_nobody() {
    let traps = traps();
    let desk = Desk::new(&traps);
    fs::write(desk.dir.join("near.txt"), "\nfn near() {}\n").unwrap();
    let mut entries = vec!["near\tnear.txt\t/^fn near() {}$/;\"\tf\n".to_owned()];
    let mut requests = vec![
        ("doc.open", json!({"path": desk.document})),
        ("sym.definition", json!({"name": "near"})),
    ];
    for (n, trap) in traps.iter().enumerate() {
        for (how, address) in [("pattern", "/^fn far() {}$/"), ("line", "2")] {
            let name = format!("far_{how}_{n:02}");
            entries.push(format!("{name}\t{}\t{address};\"\tf\n", trap.path));
            requests.push(("sym.definition", json!({"name": name})));
        }
    }
    entries.sort();
    let tags = format!("!_TAG_FILE_SORTED\t1\t//\n{}", entries.concat());
    fs::write(desk.dir.join("tags"), tags).unwrap();

    let answers = run(&requests);
    assert_no_contact(&traps, "sym.definition");
    // The file was read: what it says of the project's own file is found.
    let near = &answers[1]["result"]["candidates"];
    assert_eq!(near.as_array().map(Vec::len), Some(1), "{}", answers[1]);
}

/// A file that is there, by a path that names this machine as a server,
/// opens when its link is followed: `\\localhost\C$\...`, the share
/// Windows makes of each drive for its administrators.
#[test]
fn a_followed_link_to_a_share_opens_the_file() {
    let temp = tempfile::Builder::new()
        .prefix("cl-contact-")
        .tempdir()
        .unwrap();
    let dir = PathBuf::from(pseudo_console::plain(temp.path()));
    fs::write(dir.join("there.md"), "# There\n\n## Usage\n").unwrap();
    let text = dir.to_str().unwrap();
    let share = format!(r"\\localhost\{}${}\there.md", &text[..1], &text[2..]);
    let there = PathBuf::from(&share);
    if in_time(move || there.exists()) != Some(true) {
        say(&format!(
            "NOT SHOWN: this machine does not serve {share}, so no link to it was followed"
        ));
        return;
    }
    let document = dir.join("doc.md");
    let escaped = share.replace('\\', r"\\");
    fs::write(&document, format!("[a link](<{escaped}#usage>)\n")).unwrap();
    let document = Path::new(&document).to_str().unwrap();
    let answers = run(&[
        ("doc.open", json!({"path": document})),
        ("doc.links", json!({"check": true})),
        ("nav.follow", json!({"link": "l1"})),
    ]);
    let checked = &answers[1]["result"]["links"][0];
    assert_eq!(checked["unchecked"], true, "{checked}");
    assert!(checked.get("broken").is_none(), "{checked}");
    let followed = &answers[2]["result"];
    assert_eq!(followed["kind"], "location", "{}", answers[2]);
    assert_eq!(followed["location"]["pos"]["line"], 3, "{followed}");
}

#[test]
#[ignore = "a child of the tests above"]
fn child_shell() {
    pseudo_console::shell();
}
