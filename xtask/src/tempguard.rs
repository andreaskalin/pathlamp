//! The private temp directory of the `ci` test step. The tests run with
//! `TMPDIR`, `TMP` and `TEMP` pointed at a directory made for the run;
//! afterwards the run fails if anything is left in it, so that the pile
//! of directories in `/tmp` cannot grow back unnoticed. The hostile home
//! (see `hostile_home`) is made by xtask itself, outside this directory.

use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory made for one run, removed when the value is dropped.
pub struct PrivateTemp(tempfile::TempDir);

impl PrivateTemp {
    /// Makes the directory in the temp directory of this process. The name
    /// is `xt-` and eight random characters, so it is short, of fixed
    /// length, and never `pathlamp-<digits>` (the socket directory of a
    /// running viewer).
    pub fn new() -> std::io::Result<Self> {
        tempfile::Builder::new()
            .prefix("xt-")
            .rand_bytes(8)
            .tempdir()
            .map(Self)
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    /// Checks that nothing is left, then removes the directory, on a pass
    /// and on a failure. `Err` names every entry left.
    pub fn finish(self) -> Result<(), String> {
        let left = left_in(self.path());
        let dir = self.path().display().to_string();
        drop(self);
        if left.is_empty() {
            return Ok(());
        }
        let names: Vec<String> = left.iter().map(|p| p.display().to_string()).collect();
        Err(format!(
            "the tests left {} entr{} in the temp directory {dir}:\n  {}",
            names.len(),
            if names.len() == 1 { "y" } else { "ies" },
            names.join("\n  ")
        ))
    }
}

/// Points the temp directory variables of `command` at `dir`.
pub fn apply(command: &mut Command, dir: &Path) {
    for name in ["TMPDIR", "TMP", "TEMP"] {
        command.env(name, dir);
    }
}

/// The entries in `dir`, sorted.
pub fn left_in(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .collect();
    entries.sort();
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env_of(command: &Command, name: &str) -> Option<PathBuf> {
        command
            .get_envs()
            .find(|(n, _)| *n == name)
            .and_then(|(_, v)| v.map(PathBuf::from))
    }

    #[test]
    fn the_variables_of_the_temp_directory_point_at_the_private_directory() {
        let dir = tempfile::tempdir().unwrap();
        let mut command = Command::new("true");
        apply(&mut command, dir.path());
        for name in ["TMPDIR", "TMP", "TEMP"] {
            assert_eq!(
                env_of(&command, name).as_deref(),
                Some(dir.path()),
                "{name}"
            );
        }
    }

    #[test]
    fn an_entry_left_in_the_directory_fails_the_check_and_is_named() {
        let private = PrivateTemp::new().unwrap();
        std::fs::create_dir(private.path().join("left-one")).unwrap();
        std::fs::write(private.path().join("left-two"), "x").unwrap();
        let err = private.finish().unwrap_err();
        assert!(err.contains("left-one"), "{err}");
        assert!(err.contains("left-two"), "{err}");
    }

    #[test]
    fn an_empty_directory_passes_the_check() {
        let private = PrivateTemp::new().unwrap();
        assert_eq!(private.finish(), Ok(()));
    }

    #[test]
    fn left_in_lists_the_entries_sorted() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("b"), "").unwrap();
        std::fs::create_dir(dir.path().join("a")).unwrap();
        let names: Vec<_> = left_in(dir.path())
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, ["a", "b"]);
    }

    #[test]
    fn the_directory_is_removed_after_a_pass_and_after_a_failure() {
        let pass = PrivateTemp::new().unwrap();
        let pass_path = pass.path().to_path_buf();
        pass.finish().unwrap();
        assert!(!pass_path.exists());
        let fail = PrivateTemp::new().unwrap();
        let fail_path = fail.path().to_path_buf();
        std::fs::write(fail_path.join("left"), "").unwrap();
        fail.finish().unwrap_err();
        assert!(!fail_path.exists());
    }

    #[test]
    fn the_name_is_short_fixed_in_length_and_not_a_socket_directory() {
        let a = PrivateTemp::new().unwrap();
        let b = PrivateTemp::new().unwrap();
        let name = |p: &PrivateTemp| p.path().file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(name(&a).len(), name(&b).len());
        assert!(name(&a).starts_with("xt-"), "{}", name(&a));
        assert_eq!(name(&a).len(), 11, "{}", name(&a));
        assert!(!name(&a).starts_with("pathlamp-"));
    }

    #[test]
    fn a_temp_dir_made_by_the_convention_is_removed_when_the_holder_panics() {
        let made = std::sync::Mutex::new(None);
        let result = std::panic::catch_unwind(|| {
            let dir = tempfile::Builder::new()
                .prefix("pathlamp-panic-")
                .tempdir()
                .unwrap();
            std::fs::write(dir.path().join("f"), "x").unwrap();
            *made.lock().unwrap() = Some(dir.path().to_path_buf());
            panic!("the test fails");
        });
        assert!(result.is_err());
        let path = made.lock().unwrap().take().unwrap();
        assert!(!path.exists());
    }
}
