//! What tells a file from every other, by its path and as standard input
//! (story new-pipe-known-under-musl).
#![cfg(unix)]

use std::fs::{self, File, OpenOptions, Permissions};
use std::io::Write;
use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use pathlamp_platform::fs::{identity_at, stdin_identity};

/// The named pipe a test run again as a child has as standard input.
const CHILD: &str = "PATHLAMP_TEST_STDIN_PIPE";

/// A directory under the build's own: on the file system of the sources,
/// as some others, tmpfs among them, never give an inode twice.
fn place() -> tempfile::TempDir {
    tempfile::Builder::new()
        .prefix("pl-identity-")
        .tempdir_in(env!("CARGO_TARGET_TMPDIR"))
        .unwrap()
}

fn mkfifo(path: &Path) {
    let made = Command::new("mkfifo").arg(path).status().unwrap();
    assert!(made.success());
}

/// The named pipe `path`, open both ways, so that no open of it waits.
fn held(path: &Path) -> File {
    let mut both = OpenOptions::new();
    both.read(true).write(true).open(path).unwrap()
}

/// Waits so that what is done next has another time on the disk.
fn a_moment() {
    std::thread::sleep(Duration::from_millis(30));
}

#[test]
fn a_pipe_has_one_identity_by_every_path_that_leads_to_it() {
    let tmp = place();
    let path = |name: &str| -> PathBuf { tmp.path().join(name) };
    mkfifo(&path("p"));
    mkfifo(&path("other"));
    fs::create_dir(path("sub")).unwrap();
    symlink("p", path("way")).unwrap();
    symlink("way", path("further")).unwrap();
    let pipe = identity_at(path("p"));
    assert!(pipe.is_some());
    for name in ["sub/../p", "way", "further", "./p"] {
        assert_eq!(identity_at(path(name)), pipe, "{name}");
    }
    assert_ne!(identity_at(path("other")), pipe);
}

/// A file system may give the inode of a removed file to the next one
/// made, and does so here as soon as it is the lowest that is free: what
/// got another is kept beside it, so that the old one is reached. A test
/// beside this one may take it for itself, so there is more than one
/// round, each with an old pipe of its own.
#[test]
fn a_new_pipe_with_the_inode_of_the_old_one_has_another_identity() {
    let tmp = place();
    for round in 0..5 {
        let path = tmp.path().join(format!("p-{round}"));
        mkfifo(&path);
        let inode = fs::metadata(&path).unwrap().ino();
        let old = identity_at(&path);
        assert!(old.is_some());
        a_moment();
        fs::remove_file(&path).unwrap();
        for spare in 0..20 {
            mkfifo(&path);
            if fs::metadata(&path).unwrap().ino() == inode {
                assert_ne!(identity_at(&path), old, "inode {inode} again");
                return;
            }
            fs::rename(&path, tmp.path().join(format!("spare-{round}-{spare}"))).unwrap();
        }
    }
    // Past the harness, which holds back what a test that passes prints.
    writeln!(
        std::io::stderr(),
        "could not look: no inode of a removed pipe was given again"
    )
    .unwrap();
}

#[test]
fn a_file_that_is_written_to_or_made_private_keeps_its_identity() {
    let tmp = place();
    let file = tmp.path().join("file");
    fs::write(&file, b"x").unwrap();
    let pipe = tmp.path().join("p");
    mkfifo(&pipe);
    let mut writer = held(&pipe);
    let before = [identity_at(&file), identity_at(&pipe)];
    assert!(before.iter().all(Option::is_some));
    a_moment();
    fs::write(&file, b"longer").unwrap();
    writer.write_all(b"words\n").unwrap();
    assert_eq!([identity_at(&file), identity_at(&pipe)], before);
    a_moment();
    for path in [&file, &pipe] {
        fs::set_permissions(path, Permissions::from_mode(0o700)).unwrap();
    }
    assert_eq!([identity_at(&file), identity_at(&pipe)], before);
}

#[test]
fn a_path_that_leads_to_nothing_has_no_identity() {
    let tmp = place();
    symlink("gone", tmp.path().join("way")).unwrap();
    assert_eq!(identity_at(tmp.path().join("gone")), None);
    assert_eq!(identity_at(tmp.path().join("way")), None);
}

/// Run again with a named pipe as standard input, the test looks at it.
#[test]
fn a_named_pipe_as_standard_input_has_the_identity_of_its_path() {
    if let Some(pipe) = std::env::var_os(CHILD) {
        let by_path = identity_at(pipe);
        assert!(by_path.is_some());
        assert_eq!(stdin_identity(), by_path);
        return;
    }
    let tmp = place();
    let pipe = tmp.path().join("p");
    mkfifo(&pipe);
    run_as_child(
        "a_named_pipe_as_standard_input_has_the_identity_of_its_path",
        &pipe,
        held(&pipe).into(),
    );
}

/// The pipe of a `|`, which has a name under `/proc` only.
#[cfg(target_os = "linux")]
#[test]
fn a_nameless_pipe_as_standard_input_has_the_identity_of_its_descriptor() {
    if std::env::var_os(CHILD).is_some() {
        let by_path = identity_at("/proc/self/fd/0");
        assert!(by_path.is_some());
        assert_eq!(stdin_identity(), by_path);
        assert_eq!(identity_at("/dev/stdin"), by_path);
        return;
    }
    run_as_child(
        "a_nameless_pipe_as_standard_input_has_the_identity_of_its_descriptor",
        Path::new("-"),
        Stdio::piped(),
    );
}

/// The test `name` of this program alone, in a process of its own with
/// `stdin`.
fn run_as_child(name: &str, pipe: &Path, stdin: Stdio) {
    let run = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name])
        .env(CHILD, pipe)
        .stdin(stdin)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "{said}");
    assert!(said.contains("1 passed"), "{said}");
}
