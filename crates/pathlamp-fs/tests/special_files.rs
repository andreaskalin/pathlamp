//! What is no regular file is named and not opened, whatever its name.
#![cfg(unix)]

use std::os::unix::fs::symlink;
use std::os::unix::net::UnixListener;

use pathlamp_fs::{Class, classify, image_size_of};

#[test]
fn a_device_and_a_socket_have_no_class_and_no_image_size() {
    let temp = tempfile::Builder::new()
        .prefix("pl-special-")
        .tempdir()
        .unwrap();
    let socket = temp.path().join("s");
    let _bound = UnixListener::bind(&socket).unwrap();
    for (target, says) in [
        ("/dev/null".as_ref(), "is a device"),
        (socket.as_path(), "is a socket"),
    ] {
        for name in ["x.md", "x.png", "x"] {
            let link = temp.path().join(name);
            symlink(target, &link).unwrap();
            assert_eq!(classify(&link).unwrap_err().to_string(), says, "{name}");
            assert_eq!(image_size_of(&link).unwrap_err().to_string(), says);
            std::fs::remove_file(&link).unwrap();
        }
    }
}

#[test]
fn guard_a_known_extension_decides_when_nothing_is_there() {
    let temp = tempfile::Builder::new()
        .prefix("pl-special-")
        .tempdir()
        .unwrap();
    let gone = temp.path().join("gone.md");
    assert_eq!(classify(&gone).unwrap(), Class::Markdown);
    std::fs::create_dir(&gone).unwrap();
    assert_eq!(classify(&gone).unwrap(), Class::Markdown);
}
