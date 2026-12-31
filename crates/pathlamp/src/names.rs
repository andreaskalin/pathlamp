//! File names on the command line that read as options. The shell gives
//! the names of a folder's files as they are (`pathlamp *`), and whoever
//! made the folder chose them.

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
        .find(|arg| Path::new(arg).symlink_metadata().is_ok());
    let Some(name) = name else {
        return Ok(());
    };
    let name = name.to_string_lossy().replace(['\n', '\r'], " ");
    Err(format!(
        "`{name}` is the name of a file here, and is not taken for an option.\n\
         To open files, write `./*` for `*`, or `--` before the names. \
         To give the option, start pathlamp in another directory."
    ))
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
