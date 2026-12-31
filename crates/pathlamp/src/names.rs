//! File names on the command line that read as options or as a command.
//! The shell gives the names of a folder's files as they are
//! (`pathlamp *`), and whoever made the folder chose them.

use std::ffi::OsString;
use std::path::Path;

/// What is wrong with `args`, the arguments as the program got them, when
/// one of them would be taken for an option and is the name of something
/// in the working directory, also of a link that leads nowhere.
///
/// It asks nothing of the parser: no option's value may start with a `-`,
/// so before a `--` every argument that does is an option, in every mode.
pub fn refuse_options(args: impl IntoIterator<Item = OsString>) -> Result<(), String> {
    let name = args
        .into_iter()
        .take_while(|arg| arg != "--")
        .filter(|arg| arg != "-" && arg.as_encoded_bytes().starts_with(b"-"))
        .find(|arg| is_here(Path::new(arg)));
    let Some(name) = name else {
        return Ok(());
    };
    Err(format!(
        "`{}` is the name of a file here, and is not taken for an option.\n{}",
        one_line(&name.to_string_lossy()),
        instead("the option")
    ))
}

/// What is wrong with `command` as the command of the subcommand `mode`,
/// when both words are names in the working directory. One of them alone
/// is no more than a file that happens to be there.
///
/// It is for the words as the parser took them, which knows the options
/// and their values between them.
pub fn refuse_command(mode: &str, command: &str) -> Result<(), String> {
    if !(is_here(Path::new(mode)) && is_here(Path::new(command))) {
        return Ok(());
    }
    Err(format!(
        "`{mode}` and `{}` are the names of files here, and are not taken for a command.\n{}",
        one_line(command),
        instead("the command")
    ))
}

/// Whether there is something at `path`, be it a link that leads nowhere.
fn is_here(path: &Path) -> bool {
    path.symlink_metadata().is_ok()
}

fn one_line(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
}

/// What to write, for files and for `meant`.
fn instead(meant: &str) -> String {
    format!(
        "To open files, write `./*` for `*`, or `--` before the names. \
         To give {meant}, start pathlamp in another directory."
    )
}

#[cfg(test)]
mod tests {
    use clap::{Command, CommandFactory};

    /// What [`super::refuse_options`] relies on.
    #[test]
    fn no_value_of_an_option_may_start_with_a_dash() {
        fn check(command: &Command) {
            for arg in command.get_arguments() {
                let dash = arg.is_allow_hyphen_values_set() || arg.is_allow_negative_numbers_set();
                assert!(!dash, "{}: {}", command.get_name(), arg.get_id());
            }
            assert!(!command.is_allow_external_subcommands_set());
            command.get_subcommands().for_each(check);
        }
        let mut command = crate::Cli::command();
        command.build();
        check(&command);
    }
}
