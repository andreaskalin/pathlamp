//! Showing a document looks at nothing on a server that its text names:
//! the detection of implicit links, `doc.links` with and without `check`,
//! a heading in such a target, and the files of a project's `tags` file.
//! On Windows a look alone contacts the server, which then may get a hash
//! of the user's password. What the reader asks for is looked at.
//!
//! The session looks through a [`Noted`], which notes every path it is
//! asked for, and reads paths as Windows does, on every system. It never
//! asks the disk for a path that names the server `evil`.

mod sym_support;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pathlamp_core::Session;
use pathlamp_platform::os::Os;
use pathlamp_platform::paths;
use pathlamp_platform::sight::{Look, Sight};
use serde_json::{Value, json};

use sym_support::{Scratch, call, index_root, project, write};

/// How long a test waits for a worker before it calls the job lost.
const WAIT: Duration = Duration::from_secs(20);

const FORMS: [&str; 14] = [
    r"\\evil\share\x.md",
    "//evil/share/x.md",
    r"\/EVIL/share\x.md",
    "%5C%5Cevil%5Cshare%5Cx.md",
    "%2F%2Fevil%2Fshare%2Fx.md",
    r"\\evil@SSL@443\share\x.md",
    r"\\evil@8080\share\x.md",
    r"\\?\UNC\evil\share\x.md",
    "//?/UNC/evil/share/x.md",
    r"\\.\UNC\evil\share\x.md",
    r"\\.\C:\..\UNC\evil\share\x.md",
    r"\\?\GLOBALROOT\Device\Mup\evil\share\x.md",
    r"\\.\pipe\evil.md",
    r"\\evil\share\x.md:12",
];

/// The disk, with a note of each path it is asked for.
#[derive(Default)]
struct Noted(Mutex<Vec<String>>);

impl Noted {
    /// Notes `path`; whether the disk may be asked for it.
    fn note(&self, path: &Path) -> bool {
        let text = path.to_string_lossy().into_owned();
        let harmless = !names_evil(&text);
        self.0.lock().unwrap().push(text);
        harmless
    }

    /// The paths asked for since the last call.
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut self.0.lock().unwrap())
    }

    /// Fails when a path on another server was asked for since the last
    /// call: one that names `evil`, or, here, begins with two slashes.
    #[track_caller]
    fn assert_no_contact(&self, what: &str) {
        let asked = self.take();
        let contacts: Vec<_> = asked
            .iter()
            .filter(|path| names_evil(path) || cfg!(unix) && path.starts_with("//"))
            .collect();
        assert!(
            contacts.is_empty(),
            "{what} looked at another server {} times, first at {:?}",
            contacts.len(),
            contacts[0]
        );
    }
}

fn names_evil(path: &str) -> bool {
    path.to_ascii_lowercase().contains("evil")
}

impl Look for Noted {
    fn exists(&self, path: &Path) -> bool {
        self.note(path) && path.exists()
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        if self.note(path) {
            paths::canonicalize(path)
        } else {
            Err(io::ErrorKind::NotFound.into())
        }
    }
}

/// A project with `docs/there.md` and a document.
struct Desk {
    document: String,
    noted: Arc<Noted>,
    _temp: tempfile::TempDir,
}

impl Desk {
    fn new(text: impl FnOnce(&Path) -> String) -> Desk {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-no-contact-")
            .tempdir()
            .unwrap();
        let root = paths::canonicalize(temp.path()).unwrap();
        for dir in [".git", "docs"] {
            fs::create_dir(root.join(dir)).unwrap();
        }
        fs::write(root.join("docs/there.md"), "# There\n\n## Usage\n").unwrap();
        let document = root.join("notes.md");
        fs::write(&document, text(&root)).unwrap();
        Desk {
            document: document.to_str().unwrap().to_owned(),
            noted: Arc::default(),
            _temp: temp,
        }
    }

    #[cfg(unix)]
    fn root(&self) -> &Path {
        Path::new(&self.document).parent().unwrap()
    }

    /// A session that looks through the notes, by the rules of `os`, with
    /// the document open.
    fn session(&self, os: Os) -> Session {
        let mut session = Session::new();
        session.set_sight(Sight::new(os, self.noted.clone()));
        call(&mut session, "doc.open", json!({"path": self.document}));
        session
    }
}

/// `docs/there.md` of the project at `root` with two slashes before it:
/// that file here, and on the server `tmp` or `var` to Windows.
#[cfg(unix)]
fn with_two_slashes(root: &Path) -> String {
    format!("/{}/docs/there.md", root.display())
}

/// `target` as the destination of a markdown link.
fn destination(target: &str) -> String {
    format!("<{}>", target.replace('\\', r"\\"))
}

/// A document that names every form in inline code and, where that is
/// text as it is written, in prose; and last a file that is there.
fn mentions(_: &Path) -> String {
    let mut text = String::from("# Mentions\n\n");
    for form in FORMS {
        text.push_str(&format!("See `{form}` there.\n\n"));
        if !form.contains('\\') {
            text.push_str(&format!("See {form} there.\n\n"));
        }
    }
    text.push_str("See docs/there.md here.\n");
    text
}

/// A document with an explicit link to each of `targets`, in order.
fn links_to(targets: &[&str]) -> String {
    targets
        .iter()
        .map(|target| format!("[a link]({})\n\n", destination(target)))
        .collect()
}

fn implicit(result: &Value) -> Vec<&str> {
    result["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|link| link["kind"] == "implicit-path")
        .map(|link| link["target"].as_str().unwrap())
        .collect()
}

// Implicit links.

#[test]
fn detection_in_the_calling_thread_looks_at_no_other_server() {
    let desk = Desk::new(mentions);
    let mut session = desk.session(Os::Windows);
    for params in [json!({}), json!({"path": desk.document})] {
        let result = call(&mut session, "doc.links", params.clone());
        assert_eq!(result["complete"], true);
        assert_eq!(implicit(&result), ["docs/there.md"], "{params}");
        desk.noted.assert_no_contact(&format!("doc.links {params}"));
    }
}

#[test]
fn the_detection_job_looks_at_no_other_server() {
    let desk = Desk::new(mentions);
    let mut session = desk.session(Os::Windows);
    let (send, woken) = std::sync::mpsc::channel();
    session.set_job_waker(move || {
        let _ = send.send(());
    });
    let first = call(&mut session, "doc.links", json!({}));
    assert_eq!(first["complete"], false);
    woken.recv_timeout(WAIT).expect("the job ends");
    session.collect_jobs();
    let result = call(&mut session, "doc.links", json!({}));
    assert_eq!(result["complete"], true);
    assert_eq!(implicit(&result), ["docs/there.md"]);
    desk.noted.assert_no_contact("the job");
}

/// A file that is there is no link when its path names a server, and is
/// one as before off Windows.
#[cfg(unix)]
#[test]
fn a_path_with_two_slashes_is_an_implicit_link_only_off_windows() {
    let desk = Desk::new(|root| format!("See {} here.\n", with_two_slashes(root)));
    let there = with_two_slashes(desk.root());
    let result = call(&mut desk.session(Os::Unix), "doc.links", json!({}));
    assert_eq!(implicit(&result), [there.as_str()]);
    desk.noted.take();

    let result = call(&mut desk.session(Os::Windows), "doc.links", json!({}));
    assert_eq!(implicit(&result), [""; 0]);
    desk.noted.assert_no_contact("doc.links");
}

// `doc.links` of explicit links.

#[test]
fn without_check_nothing_is_said_of_a_target_and_nothing_looked_at() {
    let desk = Desk::new(|_| links_to(&FORMS));
    let mut session = desk.session(Os::Windows);
    let result = call(&mut session, "doc.links", json!({}));
    let links = result["links"].as_array().unwrap();
    let targets: Vec<_> = links.iter().map(|link| &link["target"]).collect();
    assert_eq!(targets, FORMS);
    for link in links {
        assert!(link.get("broken").is_none(), "{link}");
        assert!(link.get("unchecked").is_none(), "{link}");
    }
    desk.noted.assert_no_contact("doc.links");
}

#[test]
fn check_says_unchecked_of_another_server_and_does_not_look() {
    let desk = Desk::new(|_| links_to(&FORMS));
    let mut session = desk.session(Os::Windows);
    for params in [
        json!({"check": true}),
        json!({"check": true, "path": desk.document}),
    ] {
        let result = call(&mut session, "doc.links", params.clone());
        desk.noted.assert_no_contact(&format!("doc.links {params}"));
        let links = result["links"].as_array().unwrap();
        assert_eq!(links.len(), FORMS.len());
        for link in links {
            assert_eq!(link["unchecked"], true, "{link}");
            assert!(link.get("broken").is_none(), "{link}");
        }
    }
}

#[test]
fn check_says_broken_or_not_of_every_other_target() {
    let targets = [
        ("docs/there.md", false),
        ("docs/there.md#usage", false),
        ("docs/there.md#none", true),
        ("missing.md", true),
        ("https://evil.example/x.md", false),
        ("#none", true),
    ];
    let desk = Desk::new(|_| links_to(&targets.map(|(target, _)| target)));
    let mut session = desk.session(Os::Windows);
    let result = call(&mut session, "doc.links", json!({"check": true}));
    let links = result["links"].as_array().unwrap();
    assert_eq!(links.len(), targets.len());
    for (link, (target, broken)) in links.iter().zip(targets) {
        assert_eq!(link["target"], target);
        assert_eq!(link["broken"], broken, "{link}");
        assert!(link.get("unchecked").is_none(), "{link}");
    }
}

// A heading.

#[test]
fn a_heading_on_another_server_is_not_looked_for() {
    let targets = [
        r"\\evil\share\x.md#usage",
        "//evil/share/x.md#usage",
        "%5C%5Cevil%5Cshare%5Cx.md#usage",
        r"\\?\UNC\evil\share\x.md#usage",
    ];
    let desk = Desk::new(|_| links_to(&targets));
    let mut session = desk.session(Os::Windows);
    let result = call(&mut session, "doc.links", json!({"check": true}));
    desk.noted.assert_no_contact("doc.links check=true");
    for link in result["links"].as_array().unwrap() {
        assert_eq!(link["unchecked"], true, "{link}");
        assert!(link.get("broken").is_none(), "{link}");
    }
}

/// The headings of a target are read from the file itself, not through
/// the look, so the file says whether it was read: its access time, set
/// long before its modification, moves at a read (also with `relatime`).
#[cfg(unix)]
#[test]
fn the_file_of_a_heading_on_another_server_is_not_read() {
    use std::io::Write;
    use std::time::SystemTime;

    let desk = Desk::new(|root| {
        let there = with_two_slashes(root);
        links_to(&[&format!("{there}#usage"), &format!("{there}#none")])
    });
    let file = desk.root().join("docs/there.md");
    let long_ago = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    let reset = || {
        let times = fs::FileTimes::new()
            .set_accessed(long_ago)
            .set_modified(long_ago + Duration::from_secs(1000));
        let file = fs::File::options().write(true).open(&file).unwrap();
        file.set_times(times).unwrap();
    };
    let was_read = || fs::metadata(&file).unwrap().accessed().unwrap() != long_ago;

    reset();
    let mut session = desk.session(Os::Unix);
    let result = call(&mut session, "doc.links", json!({"check": true}));
    assert_eq!(result["links"][0]["broken"], false, "{result}");
    assert_eq!(result["links"][1]["broken"], true, "{result}");
    let shows_reads = was_read();
    if !shows_reads {
        // Not `eprintln!`, which the test runner keeps when a test passes.
        let text = "NOT SHOWN: this file system keeps no access times, so a read is not seen";
        let _ = writeln!(io::stderr(), "{text}");
    }

    reset();
    desk.noted.take();
    let mut session = desk.session(Os::Windows);
    let result = call(&mut session, "doc.links", json!({"check": true}));
    desk.noted.assert_no_contact("doc.links check=true");
    assert!(!(shows_reads && was_read()), "the file was read");
    for link in result["links"].as_array().unwrap() {
        assert_eq!(link["unchecked"], true, "{link}");
        assert!(link.get("broken").is_none(), "{link}");
    }
}

// What the reader asks for.

#[test]
fn a_link_that_is_followed_is_looked_at() {
    let desk = Desk::new(|_| links_to(&FORMS));
    let mut session = desk.session(Os::Windows);
    for n in 1..=FORMS.len() {
        desk.noted.take();
        let error = session
            .dispatch("nav.follow", json!({"link": format!("l{n}")}))
            .unwrap_err();
        assert_eq!(error.kind(), "nav.no_target", "{}", FORMS[n - 1]);
        let asked = desk.noted.take();
        assert!(
            asked.iter().any(|path| names_evil(path)),
            "{} was not looked at: {asked:?}",
            FORMS[n - 1]
        );
    }
}

#[test]
fn a_target_given_to_fs_resolve_is_looked_at_and_the_answer_has_no_new_field() {
    let desk = Desk::new(|_| String::new());
    let mut session = desk.session(Os::Windows);
    for form in FORMS {
        let params = json!({"target": form, "from": desk.document});
        let result = call(&mut session, "fs.resolve", params);
        assert!(result.get("unchecked").is_none(), "{result}");
        let asked = desk.noted.take();
        assert!(
            asked.iter().any(|path| names_evil(path)),
            "{form} was not looked at: {asked:?}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_followed_link_to_another_server_opens_the_file_there() {
    let desk = Desk::new(|root| {
        let there = with_two_slashes(root);
        links_to(&[&there, &format!("{there}#usage"), &format!("{there}:3")])
    });
    let there = desk.root().join("docs/there.md");
    for (link, line) in [("l1", 1), ("l2", 3), ("l3", 3)] {
        let mut session = desk.session(Os::Windows);
        let followed = call(&mut session, "nav.follow", json!({"link": link}));
        assert_eq!(followed["kind"], "location", "{followed}");
        assert_eq!(
            followed["location"]["path"],
            there.to_str().unwrap(),
            "{link}"
        );
        assert_eq!(followed["location"]["pos"]["line"], line, "{link}");
    }

    let named = with_two_slashes(desk.root());
    let mut session = desk.session(Os::Windows);
    let params = json!({"target": named, "from": desk.document});
    assert_eq!(call(&mut session, "fs.resolve", params)["exists"], true);
    let went = call(&mut session, "nav.goto", json!({"path": named}));
    assert_eq!(went["path"], there.to_str().unwrap());
}

// A `tags` file.

/// The fixture project with a file `lib/ten.txt` that defines `far` on
/// its second line, and `tags`, which says that `far` is in each of
/// `files` at `address`; indexed, by the rules of `os`.
fn session_with_tags(
    scratch: &Scratch,
    noted: &Arc<Noted>,
    os: Os,
    files: &[&str],
    address: &str,
) -> Session {
    let root = project(scratch);
    write(&root, "lib/ten.txt", "\nfn far() {}\n");
    let mut entries: Vec<String> = files
        .iter()
        .map(|file| format!("far\t{file}\t{address};\"\tf\n"))
        .collect();
    entries.sort();
    let tags = format!("!_TAG_FILE_SORTED\t1\t//\n{}", entries.concat());
    write(&root, "tags", &tags);
    let mut session = scratch.session();
    session.set_sight(Sight::new(os, noted.clone()));
    index_root(&mut session, &root);
    session
}

/// By pattern and by line number.
const ADDRESSES: [&str; 2] = ["/^fn far() {}$/", "2"];

fn candidates(session: &mut Session, method: &str, params: Value, list: &str) -> usize {
    let result = call(session, method, params);
    let listed = result[list].as_array();
    listed
        .unwrap_or_else(|| panic!("no {list}: {result}"))
        .len()
}

#[test]
fn a_file_of_a_tags_file_on_another_server_is_not_looked_at() {
    // Nothing decodes a path of a `tags` file.
    let mut files = FORMS.to_vec();
    files.retain(|form| !form.contains('%'));
    for address in ADDRESSES {
        let scratch = Scratch::new("no-contact-tags");
        let noted: Arc<Noted> = Arc::default();
        let mut session = session_with_tags(&scratch, &noted, Os::Windows, &files, address);
        let error = session
            .dispatch("sym.definition", json!({"name": "far"}))
            .unwrap_err();
        assert_eq!(error.kind(), "sym.not_found", "at {address}");
        noted.assert_no_contact(&format!("sym.definition at {address}"));
        let params = json!({"name": "fa", "match": "prefix"});
        let found = candidates(&mut session, "sym.search", params, "symbols");
        assert_eq!(found, 0, "at {address}");
        noted.assert_no_contact(&format!("sym.search at {address}"));
    }
}

/// The control: a file of the project is found by the same session.
#[test]
fn a_file_of_a_tags_file_in_the_project_is_looked_at() {
    for address in ADDRESSES {
        let scratch = Scratch::new("no-contact-tags-own");
        let noted: Arc<Noted> = Arc::default();
        let mut session =
            session_with_tags(&scratch, &noted, Os::Windows, &["lib/ten.txt"], address);
        let params = json!({"name": "far"});
        let found = candidates(&mut session, "sym.definition", params, "candidates");
        assert_eq!(found, 1, "{address}");
        assert!(noted.take().iter().any(|path| path.ends_with("ten.txt")));
    }
}

#[cfg(unix)]
#[test]
fn a_tags_file_with_two_slashes_names_a_file_only_off_windows() {
    for address in ADDRESSES {
        let scratch = Scratch::new("no-contact-tags-slashes");
        let noted: Arc<Noted> = Arc::default();
        let file = format!("/{}", scratch.path("lib/ten.txt"));
        let mut session = session_with_tags(&scratch, &noted, Os::Unix, &[&file], address);
        let params = json!({"name": "far"});
        let found = candidates(&mut session, "sym.definition", params.clone(), "candidates");
        assert_eq!(found, 1, "{address}");
        noted.take();

        let mut session = session_with_tags(&scratch, &noted, Os::Windows, &[&file], address);
        let error = session.dispatch("sym.definition", params).unwrap_err();
        assert_eq!(error.kind(), "sym.not_found", "{address}");
        noted.assert_no_contact(address);
    }
}

// Off Windows.

/// The answers of a session as a client gets it, to the byte: no field
/// more, and the same words.
#[cfg(unix)]
#[test]
fn off_windows_the_answers_are_as_they_were() {
    let desk = Desk::new(|root| {
        let there = with_two_slashes(root);
        links_to(&[
            r"\\evil\share\x.md",
            "//evil/share/x.md",
            &there,
            &format!("{there}#none"),
        ])
    });
    let there = with_two_slashes(desk.root());
    let mut session = Session::new();
    let params = json!({"path": desk.document, "check": true});
    let result = call(&mut session, "doc.links", params);
    let links: Vec<String> = result["links"]
        .as_array()
        .unwrap()
        .iter()
        .map(|link| {
            let mut link = link.clone();
            link.as_object_mut().unwrap().remove("source").unwrap();
            link.to_string()
        })
        .collect();
    let link = |id: &str, target: &str, broken: bool| {
        let target = Value::from(target);
        format!(r#"{{"broken":{broken},"id":"{id}","kind":"explicit","target":{target}}}"#)
    };
    assert_eq!(
        links,
        [
            link("l1", r"\\evil\share\x.md", true),
            link("l2", "//evil/share/x.md", true),
            link("l3", &there, false),
            link("l4", &format!("{there}#none"), true),
        ]
    );

    let root = desk.root().display();
    for (target, path, exists, outside) in [
        (
            r"\\evil\share\x.md",
            format!(r"{root}/\\evil\share\x.md"),
            false,
            false,
        ),
        (
            "//evil/share/x.md",
            "//evil/share/x.md".to_owned(),
            false,
            true,
        ),
        (there.as_str(), there.clone(), true, false),
    ] {
        let params = json!({"target": target, "from": desk.document});
        let result = call(&mut session, "fs.resolve", params);
        let path = Value::from(path);
        assert_eq!(
            result.to_string(),
            format!(r#"{{"exists":{exists},"outside_root":{outside},"path":{path}}}"#)
        );
    }
}
