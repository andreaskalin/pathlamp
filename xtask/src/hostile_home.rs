//! The "hostile home": the environment `ci`, `red` and `stress` run the
//! tests in. `HOME` and `XDG_CONFIG_HOME` point at
//! `fixtures/hostile-home`, whose configuration declares a user command,
//! a key profile and changed options; the state and cache directories
//! are fresh empty ones. A test that reads the reader's configuration,
//! state or cache, instead of the one it sets up, fails on every machine.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The fixture directory under the workspace `root`.
fn home(root: &Path) -> PathBuf {
    root.join("fixtures").join("hostile-home")
}

/// The variables of the hostile home, with the writable state and cache
/// directories under `scratch`.
fn vars(root: &Path, scratch: &Path) -> Vec<(&'static str, PathBuf)> {
    let home = home(root);
    vec![
        ("HOME", home.clone()),
        ("XDG_CONFIG_HOME", home.join(".config")),
        ("XDG_STATE_HOME", scratch.join("state")),
        ("XDG_CACHE_HOME", scratch.join("cache")),
    ]
}

/// Runs `command` in the hostile home of the workspace at `root`. The
/// scratch directories are made fresh for each call.
pub fn apply(command: &mut Command, root: &Path) {
    // Cargo and rustup find their directories from HOME: keep the real ones.
    for (name, dir) in [("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")] {
        if std::env::var_os(name).is_none()
            && let Some(real) = std::env::var_os("HOME")
        {
            command.env(name, Path::new(&real).join(dir));
        }
    }
    let scratch =
        std::env::temp_dir().join(format!("codeless-hostile-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    for (name, path) in vars(root, &scratch) {
        if name.contains("STATE") || name.contains("CACHE") {
            let _ = std::fs::create_dir_all(&path);
        }
        command.env(name, path);
    }
    command.env_remove("CODELESS_CONFIG").env_remove("CODELESS");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
    }

    #[test]
    fn the_hostile_configuration_declares_a_command_a_key_profile_and_options() {
        let config =
            std::fs::read_to_string(home(&root()).join(".config/codeless/config.toml")).unwrap();
        assert!(config.contains("[commands."));
        assert!(config.contains("keys.profile"));
        assert!(config.contains("view.wrap"));
    }

    #[test]
    fn the_command_gets_home_and_the_xdg_directories_and_no_codeless_variables() {
        let mut command = Command::new("true");
        apply(&mut command, &root());
        let set = |name: &str| {
            command
                .get_envs()
                .find(|(n, _)| *n == name)
                .map(|(_, v)| v.map(PathBuf::from))
        };
        for name in [
            "HOME",
            "XDG_CONFIG_HOME",
            "XDG_STATE_HOME",
            "XDG_CACHE_HOME",
        ] {
            assert!(matches!(set(name), Some(Some(_))), "{name}");
        }
        assert_eq!(set("CODELESS_CONFIG"), Some(None));
        assert_eq!(set("CODELESS"), Some(None));
    }
}
