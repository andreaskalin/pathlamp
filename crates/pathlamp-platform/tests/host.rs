//! The host name, which `file://` hyperlinks name.
#![cfg(unix)]

use std::process::Command;

#[test]
fn the_host_name_is_what_the_hostname_program_prints() {
    let output = Command::new("hostname").output().unwrap();
    let expected = String::from_utf8(output.stdout).unwrap();
    let name = pathlamp_platform::host::hostname();
    assert!(!name.is_empty());
    assert_eq!(name, expected.trim());
}
