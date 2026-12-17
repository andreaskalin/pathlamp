//! `ipc::listening` with descriptors scarce: a process whose standard
//! input is closed (the probe's socket gets descriptor 0), and one that
//! can open no more descriptors (the error is the system's, not a
//! panic or a different one).
//!
//! One test in a binary of its own: it closes descriptor 0 and lowers
//! the process's limit on descriptors, which no other test may see.
#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;

use pathlamp_platform::ipc::listening;

#[test]
fn probing_works_with_descriptor_zero_free_and_fails_cleanly_with_none() {
    let handle = tempfile::Builder::new().prefix("cl-fd-").tempdir().unwrap();
    fs::set_permissions(handle.path(), fs::Permissions::from_mode(0o700)).unwrap();
    let path = handle.path().join("live.sock");
    let _listener = UnixListener::bind(&path).unwrap();

    // SAFETY: closing descriptor 0 (standard input, unused by the test
    // harness); the probe's socket then gets that number.
    unsafe { libc::close(0) };
    assert!(listening(&path).unwrap(), "a socket on descriptor 0");

    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit and setrlimit with a valid struct.
    unsafe {
        assert_eq!(libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit), 0);
        let saved = limit;
        limit.rlim_cur = 0;
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &limit), 0);
        let result = listening(&path);
        assert_eq!(libc::setrlimit(libc::RLIMIT_NOFILE, &saved), 0);
        let error = result.expect_err("no descriptor for the probe");
        assert_eq!(error.raw_os_error(), Some(libc::EMFILE));
    }
}
