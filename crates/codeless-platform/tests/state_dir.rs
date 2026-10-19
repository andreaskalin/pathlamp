//! `state_dir` is `state_dir_in` over the process environment.

use codeless_platform::dirs::{state_dir, state_dir_in};

#[test]
fn the_state_directory_is_the_one_the_process_environment_names() {
    let expected = state_dir_in(|name| std::env::var_os(name));
    assert_eq!(state_dir(), expected);
    if let Some(dir) = expected {
        assert!(dir.is_absolute(), "{}", dir.display());
        assert!(
            dir.ends_with("codeless") || dir.ends_with("state"),
            "{}",
            dir.display()
        );
    }
}
