//! File names on the command line that read as options or as a command.
//! The shell gives the names of a folder's files as they are
//! (`pathlamp *`), and whoever made the folder chose them.

use std::ffi::{OsStr, OsString};
use std::io::{Error, ErrorKind};
use std::path::Path;

/// What is wrong with `args`, the arguments as the program got them, when
/// one of them would be taken for an option and is the name of something
/// in the working directory, or may be.
///
/// It asks nothing of the parser: no option's value may start with a `-`,
/// so before a `--` every argument that does is an option, in every mode.
pub fn refuse_options(args: impl IntoIterator<Item = OsString>) -> Result<(), String> {
    let options = args
        .into_iter()
        .take_while(|arg| arg != "--")
        .filter(|arg| arg != "-" && arg.as_encoded_bytes().starts_with(b"-"));
    for option in options {
        let name = one_line(&option.to_string_lossy());
        let wrong = match is_here(&option) {
            Ok(false) => continue,
            Ok(true) => format!("`{name}` is the name of a file here"),
            Err(error) => {
                format!("cannot tell whether `{name}` is the name of a file here ({error})")
            }
        };
        return Err(format!(
            "{wrong}, and it is not taken for an option.\n{}",
            instead("the option")
        ));
    }
    Ok(())
}

/// What is wrong with `command` as the command of the subcommand `mode`,
/// when both words are names in the working directory, or may be. One of
/// them alone is no more than a file that happens to be there.
///
/// It is for the words as the parser took them, which knows the options
/// and their values between them.
pub fn refuse_command(mode: &str, command: &str) -> Result<(), String> {
    let name = one_line(command);
    let wrong = match (is_here(mode.as_ref()), is_here(command.as_ref())) {
        (Ok(false), _) | (_, Ok(false)) => return Ok(()),
        (Ok(true), Ok(true)) => format!("`{mode}` and `{name}` are the names of files here"),
        (Err(error), _) | (_, Err(error)) => format!(
            "cannot tell whether `{mode}` and `{name}` are the names of files here ({error})"
        ),
    };
    Err(format!(
        "{wrong}, and they are not taken for a command.\n{}",
        instead("the command")
    ))
}

/// Whether the working directory has something, be it a link that leads
/// nowhere, that `name` names or that a path in `name` begins with: what is
/// inside a directory may be closed to us, though the shell can list it.
///
/// An error is one that leaves the question open. A name that can be none
/// (too long, or on Windows with a character that no name has) is not here.
fn is_here(name: &OsStr) -> Result<bool, Error> {
    let first = Path::new(name).components().next();
    let Some(first) = first else {
        return Ok(false);
    };
    match Path::new(&first).symlink_metadata() {
        Ok(_) => Ok(true),
        Err(error) => match error.kind() {
            ErrorKind::NotFound | ErrorKind::NotADirectory | ErrorKind::InvalidFilename => {
                Ok(false)
            }
            _ => Err(error),
        },
    }
}

fn one_line(name: &str) -> String {
    name.replace(['\n', '\r'], " ")
}

/// What to write, for files and for `meant`.
fn instead(meant: &str) -> String {
    format!(
        "To open files here, write `./*` for `*`; before names that another program lists, put `--`. \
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
