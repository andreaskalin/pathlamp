//! The helper that keeps a server's socket path short enough for macOS:
//! a pure computation, so it is tested on any system.

mod common;

use common::{MACOS_TEMP, SOCKET_LIMIT, XTASK_TEMP, macos_socket_len};

#[test]
fn the_temp_directory_of_a_macos_runner_is_the_56_bytes_the_plan_computes() {
    assert_eq!(MACOS_TEMP.len(), 56);
    assert_eq!(XTASK_TEMP.len(), 11);
}

#[test]
fn the_socket_of_the_agent_recipe_is_98_bytes_on_a_macos_runner() {
    // `ar-` and four characters, `/run/pathlamp/ar1.sock`.
    assert_eq!(macos_socket_len(7, "/run/pathlamp/ar1.sock"), 98);
}

#[test]
fn a_scratch_directory_is_its_prefix_and_four_characters() {
    let dir = common::scratch("abc-", "/pathlamp/t1.sock");
    let name = dir.path().file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with("abc-"), "{name}");
    assert_eq!(name.len(), 8);
}

#[test]
fn the_longest_scratch_directory_the_tests_make_stays_under_the_limit() {
    // `pg-bin-` and four characters (the git sandboxes), and the socket
    // `/run/pathlamp/t1.sock` below it.
    let len = macos_socket_len("pg-bin-".len() + 4, "/run/pathlamp/t1.sock");
    assert_eq!(len, 101);
    assert!(len < SOCKET_LIMIT, "{len}");
}

#[test]
#[should_panic(expected = "use a shorter prefix")]
fn a_prefix_that_makes_the_socket_too_long_is_refused() {
    common::scratch(
        "a-very-long-prefix-that-overflows-",
        "/run/pathlamp/t1.sock",
    );
}
