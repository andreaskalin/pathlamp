//! The local IPC endpoint on Windows, a named pipe: the refusals of
//! `bind`, a round trip with the stream operations the RPC layer uses,
//! the name of the runtime directory, and the pipe's security
//! descriptor, read back.
//!
//! These tests only exist on Windows, and run on the Windows CI job.
#![cfg(windows)]

use std::io::{self, Read, Write};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::thread;

use pathlamp_platform::dirs::runtime_dir;
use pathlamp_platform::ipc::{Listener, Stream, max_path_len};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, GetSecurityInfo, SE_KERNEL_OBJECT,
};
use windows_sys::Win32::Security::{
    ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, ACL_SIZE_INFORMATION, AclSizeInformation,
    DACL_SECURITY_INFORMATION, GetAce, GetAclInformation, GetTokenInformation, PSID, TOKEN_QUERY,
    TOKEN_USER, TokenUser,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, OPEN_EXISTING, PIPE_ACCESS_DUPLEX, READ_CONTROL,
};
use windows_sys::Win32::System::Pipes::{CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// `ACCESS_ALLOWED_ACE_TYPE` from `winnt.h`.
const ACCESS_ALLOWED_ACE_TYPE: u8 = 0;

/// A pipe name no other test or process uses.
fn unique(name: &str) -> PathBuf {
    PathBuf::from(format!(
        r"\\.\pipe\pathlamp-test-{}-{name}",
        std::process::id()
    ))
}

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

#[test]
fn a_name_longer_than_the_limit_is_invalid_input() {
    let long = PathBuf::from(format!(r"\\.\pipe\{}", "x".repeat(max_path_len())));
    let error = Listener::bind(&long).err().expect("bind must refuse");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{error}");
}

#[test]
fn a_name_already_served_is_addr_in_use() {
    let name = unique("served");
    let _first = Listener::bind(&name).unwrap();
    let error = Listener::bind(&name).err().expect("bind must refuse");
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
}

#[test]
fn a_pipe_created_first_by_someone_else_is_addr_in_use_not_joined() {
    let name = unique("squatted");
    let w = wide(&name);
    // SAFETY: CreateNamedPipeW with a NUL-terminated name that outlives
    // the call, and no security attributes.
    let squatter = unsafe {
        CreateNamedPipeW(
            w.as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_WAIT,
            1,
            4096,
            4096,
            0,
            null(),
        )
    };
    assert_ne!(
        squatter,
        INVALID_HANDLE_VALUE,
        "{}",
        io::Error::last_os_error()
    );
    let error = Listener::bind(&name).err().expect("bind must refuse");
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    // SAFETY: the handle was returned above and is closed once.
    unsafe { CloseHandle(squatter) };
}

#[test]
fn a_connection_carries_both_ways_through_clones_and_shutdowns() {
    let name = unique("round-trip");
    let listener = Listener::bind(&name).unwrap();
    let server = thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        let mut reader = stream.try_clone().unwrap();
        // The client's shutdown_write ends what the server reads.
        let mut received = String::new();
        reader.read_to_string(&mut received).unwrap();
        assert_eq!(received, "ping");
        stream.write_all(b"pong").unwrap();
        stream.flush().unwrap();
        stream.shutdown_write().unwrap();
    });
    let mut client = Stream::connect(&name).unwrap();
    let mut writer = client.try_clone().unwrap();
    writer.write_all(b"ping").unwrap();
    writer.flush().unwrap();
    writer.shutdown_write().unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "pong");
    server.join().unwrap();
}

#[test]
fn connecting_to_the_sessions_own_pipe_passes_the_server_check() {
    let name = unique("own-server");
    let listener = Listener::bind(&name).unwrap();
    let server = thread::spawn(move || listener.accept().map(|_| ()));
    let client = Stream::connect(&name);
    assert!(client.is_ok(), "{:?}", client.err());
    server.join().unwrap().unwrap();
}

#[test]
fn after_shutdown_read_a_read_returns_end_of_file() {
    let name = unique("shutdown-read");
    let listener = Listener::bind(&name).unwrap();
    let server = thread::spawn(move || listener.accept().unwrap());
    let mut client = Stream::connect(&name).unwrap();
    let _accepted = server.join().unwrap();
    client.shutdown_read().unwrap();
    let mut buf = [0u8; 8];
    assert_eq!(client.read(&mut buf).unwrap(), 0);
    let mut other = client.try_clone().unwrap();
    assert_eq!(other.read(&mut buf).unwrap(), 0);
}

#[test]
fn the_runtime_dir_is_the_users_prefix_in_the_pipe_namespace() {
    let user = std::env::var("USERNAME").expect("USERNAME is set on Windows");
    assert_eq!(
        runtime_dir().unwrap(),
        PathBuf::from(format!(r"\\.\pipe\pathlamp-{user}"))
    );
}

/// A SID in the `S-1-...` form, for messages.
fn sid_text(sid: PSID) -> String {
    let mut text: *mut u16 = null_mut();
    // SAFETY: `sid` is a valid SID; on success `text` is a LocalAlloc'd
    // NUL-terminated string, read and freed here.
    unsafe {
        if ConvertSidToStringSidW(sid, &mut text) == 0 {
            return "<unprintable SID>".to_string();
        }
        let len = (0..).take_while(|&i| *text.add(i) != 0).count();
        let string = String::from_utf16_lossy(std::slice::from_raw_parts(text, len));
        LocalFree(text.cast());
        string
    }
}

/// The SID of the user this process runs as, in the buffer that owns it.
fn current_user() -> Vec<u8> {
    // SAFETY: the token handle is opened, used and closed here; the buffer
    // is sized by the first call, as GetTokenInformation documents.
    unsafe {
        let mut token: HANDLE = null_mut();
        assert_ne!(
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token),
            0
        );
        let mut needed = 0u32;
        GetTokenInformation(token, TokenUser, null_mut(), 0, &mut needed);
        let mut buffer = vec![0u8; needed as usize];
        assert_ne!(
            GetTokenInformation(
                token,
                TokenUser,
                buffer.as_mut_ptr().cast(),
                needed,
                &mut needed
            ),
            0
        );
        CloseHandle(token);
        buffer
    }
}

/// The SID of every access-allowed entry in the DACL of the pipe at
/// `name`, read through a client handle opened for `READ_CONTROL` only.
/// Panics when the pipe has no DACL at all (a null DACL grants everyone).
fn allowed_sids(name: &Path) -> Vec<String> {
    let w = wide(name);
    // SAFETY: every pointer passed is valid for the call; the handle and
    // the descriptor are released below; each ACE is read inside the ACL
    // whose size GetAclInformation reported.
    unsafe {
        let handle = CreateFileW(
            w.as_ptr(),
            READ_CONTROL,
            0,
            null(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        assert_ne!(
            handle,
            INVALID_HANDLE_VALUE,
            "{}",
            io::Error::last_os_error()
        );
        let mut dacl: *mut ACL = null_mut();
        let mut descriptor = null_mut();
        let status = GetSecurityInfo(
            handle,
            SE_KERNEL_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut dacl,
            null_mut(),
            &mut descriptor,
        );
        assert_eq!(status, 0, "GetSecurityInfo failed with {status}");
        assert!(
            !dacl.is_null(),
            "the pipe has a null DACL: open to everyone"
        );
        let mut size = std::mem::zeroed::<ACL_SIZE_INFORMATION>();
        assert_ne!(
            GetAclInformation(
                dacl,
                (&raw mut size).cast(),
                size_of::<ACL_SIZE_INFORMATION>() as u32,
                AclSizeInformation,
            ),
            0
        );
        let mut sids = Vec::new();
        for index in 0..size.AceCount {
            let mut ace = null_mut();
            assert_ne!(GetAce(dacl, index, &mut ace), 0);
            let header = &*(ace as *const ACE_HEADER);
            if header.AceType == ACCESS_ALLOWED_ACE_TYPE {
                let allowed = ace as *const ACCESS_ALLOWED_ACE;
                let sid = (&raw const (*allowed).SidStart) as PSID;
                sids.push(sid_text(sid));
            }
        }
        LocalFree(descriptor);
        CloseHandle(handle);
        sids
    }
}

#[test]
fn the_pipe_grants_access_to_the_current_user_only() {
    let name = unique("security");
    let _listener = Listener::bind(&name).unwrap();
    let user = current_user();
    // SAFETY: the buffer holds a TOKEN_USER filled in by the system.
    let user_sid = unsafe { (*(user.as_ptr() as *const TOKEN_USER)).User.Sid };
    let own = sid_text(user_sid);
    let allowed = allowed_sids(&name);
    assert!(
        !allowed.is_empty(),
        "no allow entry: nobody, not even the owner, may connect"
    );
    for sid in &allowed {
        // Everyone is S-1-1-0, Authenticated Users S-1-5-11, BUILTIN\Users
        // S-1-5-32-545: none of them, and nothing else, is allowed.
        assert_eq!(sid, &own, "allowed: {allowed:?}, current user: {own}");
    }
}

#[test]
fn after_a_rename_the_new_name_is_served_and_the_old_one_is_not() {
    let old = unique("rename-old");
    let new = unique("rename-new");
    let listener = Listener::bind(&old).unwrap();
    listener.endpoint().rename(&new).unwrap();
    let server = thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        stream.write_all(b"hello").unwrap();
        stream.flush().unwrap();
        stream.shutdown_write().unwrap();
    });
    assert!(
        Stream::connect(&old).is_err(),
        "the old name is still served"
    );
    let mut client = Stream::connect(&new).unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "hello");
    server.join().unwrap();
}

#[test]
fn a_client_connected_before_a_rename_stays_connected() {
    let old = unique("rename-connected-old");
    let new = unique("rename-connected-new");
    let listener = Listener::bind(&old).unwrap();
    let endpoint = listener.endpoint();
    let server = thread::spawn(move || {
        let mut stream = listener.accept().unwrap();
        let mut reader = stream.try_clone().unwrap();
        let mut received = String::new();
        reader.read_to_string(&mut received).unwrap();
        assert_eq!(received, "ping");
        stream.write_all(b"pong").unwrap();
        stream.flush().unwrap();
        stream.shutdown_write().unwrap();
    });
    let mut client = Stream::connect(&old).unwrap();
    endpoint.rename(&new).unwrap();
    let mut writer = client.try_clone().unwrap();
    writer.write_all(b"ping").unwrap();
    writer.flush().unwrap();
    writer.shutdown_write().unwrap();
    let mut answer = String::new();
    client.read_to_string(&mut answer).unwrap();
    assert_eq!(answer, "pong");
    server.join().unwrap();
}

#[test]
fn renaming_to_a_name_already_served_is_addr_in_use_and_keeps_the_old_name() {
    let mine = unique("rename-busy-mine");
    let busy = unique("rename-busy-other");
    let listener = Listener::bind(&mine).unwrap();
    let _other = Listener::bind(&busy).unwrap();
    let error = listener
        .endpoint()
        .rename(&busy)
        .err()
        .expect("rename must refuse");
    assert_eq!(error.kind(), io::ErrorKind::AddrInUse, "{error}");
    let server = thread::spawn(move || listener.accept().unwrap());
    let _client = Stream::connect(&mine).expect("the old name is still served");
    server.join().unwrap();
}
