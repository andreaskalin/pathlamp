//! Finding a program by its name, in the one place that decides that it
//! is never found through the working directory, and which files a name
//! stands for on Windows.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::os::{Os, current_os};

/// The extensions of the files Windows starts by themselves; any other
/// type in `PATHEXT` needs a program to run it.
const STARTED: [&str; 4] = [".com", ".exe", ".bat", ".cmd"];

/// The file names to look for, in order, when `program` is to be run on
/// `os`, where `PATHEXT` is `pathext`. `program` may have a directory in
/// front, which every name then has.
///
/// Off Windows that is the name alone. On Windows a name that ends in
/// `.com`, `.exe`, `.bat` or `.cmd`, in any case, is itself only,
/// whatever `PATHEXT` says; any other gets those of the four that
/// `PATHEXT` lists, in its order, or all four when it is unset or lists
/// none of them. It is never looked for without one: Windows cannot
/// start such a file, as the shell script `code` that VS Code has beside
/// `code.cmd`.
pub fn program_names_on(os: Os, program: &str, pathext: Option<&str>) -> Vec<String> {
    if os != Os::Windows {
        return vec![program.to_owned()];
    }
    let lower = program.to_ascii_lowercase();
    if STARTED.iter().any(|extension| lower.ends_with(extension)) {
        return vec![program.to_owned()];
    }
    let mut extensions: Vec<String> = pathext
        .unwrap_or_default()
        .split(';')
        .map(|entry| entry.trim().to_ascii_lowercase())
        .filter(|entry| STARTED.contains(&entry.as_str()))
        .collect();
    if extensions.is_empty() {
        extensions = STARTED.map(str::to_owned).to_vec();
    }
    extensions
        .iter()
        .map(|extension| format!("{program}{extension}"))
        .collect()
}

/// [`program_names_on`] this system, with this process's `PATHEXT`.
pub(crate) fn program_names(program: &str) -> Vec<String> {
    program_names_on(current_os(), program, pathext().as_deref())
}

/// This process's `PATHEXT`.
pub(crate) fn pathext() -> Option<String> {
    std::env::var_os("PATHEXT").map(|value| value.to_string_lossy().into_owned())
}

/// The executable file that `program` names in the directories of
/// `path` (a `PATH` value): each directory is searched for all of
/// [`program_names`] before the next. A relative or empty entry would be
/// the working directory's, and so would one on Windows without its
/// drive or without its root: skipped. `program` is taken as a bare
/// name; the caller has checked it.
pub(crate) fn find_in_dirs(program: &str, path: &OsStr) -> Option<PathBuf> {
    let names = program_names(program);
    std::env::split_paths(path)
        .filter(|dir| dir.is_absolute())
        .find_map(|dir| first_executable(names.iter().map(|name| dir.join(name))))
}

/// The first of `candidates` that is a file this process may run. One
/// that is not absolute is passed over: joined to a directory, a name
/// with a drive (`c:tool`) is the working directory's on that drive.
pub(crate) fn first_executable(candidates: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    candidates
        .into_iter()
        .find(|candidate| candidate.is_absolute() && is_executable(candidate))
}

/// Whether `path` is a file this process may run.
fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.is_file() && metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        metadata.is_file()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_odd_pathext_changes_neither_a_whole_name_nor_the_types() {
        let names = |program, pathext| program_names_on(Os::Windows, program, Some(pathext));
        for pathext in [".CMD", ".JS;.VBS", ";", "exe"] {
            assert_eq!(names("clip.exe", pathext), ["clip.exe"], "{pathext}");
        }
        for pathext in [".JS;.VBS", ";", "exe"] {
            assert_eq!(
                names("git", pathext),
                ["git.com", "git.exe", "git.bat", "git.cmd"],
                "{pathext}"
            );
        }
        assert_eq!(names("git", ";.Exe; .CMD ;"), ["git.exe", "git.cmd"]);
    }

    /// On Windows a directory joined with `c:tool` is `c:tool`, a file
    /// of the working directory.
    #[test]
    fn a_candidate_that_is_not_absolute_is_passed_over() {
        let exe = std::env::current_exe().unwrap();
        let here = std::env::current_dir().unwrap();
        let mut relative = PathBuf::new();
        for _ in here.ancestors().skip(1) {
            relative.push("..");
        }
        relative.extend(
            exe.components()
                .filter(|component| matches!(component, std::path::Component::Normal(_))),
        );
        assert!(is_executable(&relative), "{relative:?}");
        assert_eq!(first_executable([relative, exe.clone()]), Some(exe));
    }
}
