//! The manual pages and shell completions, generated from the argument
//! parser that drives the binary. `cargo xtask docs` runs the hidden
//! `--generate KIND` option to write them; see `docs/releasing.md`.

use clap::Command;

/// The kinds `--generate` knows, one per generated file: `man` for the
/// page of `codeless`, `man:NAME` for that of subcommand NAME, and the
/// completion scripts `bash`, `zsh` and `fish`.
pub fn kinds(_command: &Command) -> Vec<String> {
    Vec::new()
}

/// The text of one generated file, or `None` for a kind that is not
/// listed by [`kinds`].
pub fn render(_command: &Command, _kind: &str) -> Option<Vec<u8>> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    fn command() -> Command {
        crate::Cli::command()
    }

    fn man(kind: &str) -> String {
        let bytes = render(&command(), kind).unwrap_or_else(|| panic!("no kind {kind}"));
        String::from_utf8(bytes).unwrap()
    }

    #[test]
    fn there_is_a_page_per_command_and_a_script_per_shell() {
        let kinds = kinds(&command());
        for expected in [
            "man",
            "man:run",
            "man:caps",
            "man:render",
            "man:serve",
            "man:ctl",
            "bash",
            "zsh",
            "fish",
        ] {
            assert!(kinds.iter().any(|k| k == expected), "{expected}: {kinds:?}");
        }
        assert!(!kinds.iter().any(|k| k.contains("help")), "{kinds:?}");
    }

    #[test]
    fn every_flag_of_every_command_is_in_its_man_page() {
        let mut root = command();
        root.build();
        let mut commands = vec![("man".to_string(), root.clone())];
        for sub in root.get_subcommands().filter(|s| s.get_name() != "help") {
            commands.push((format!("man:{}", sub.get_name()), sub.clone()));
        }
        let mut checked = 0;
        for (kind, command) in commands {
            let page = man(&kind);
            for arg in command.get_arguments().filter(|a| !a.is_hide_set()) {
                if let Some(long) = arg.get_long() {
                    let flag = format!("\\-\\-{}", long.replace('-', "\\-"));
                    assert!(page.contains(&flag), "{kind}: --{long} is missing:\n{page}");
                    checked += 1;
                }
                if let Some(short) = arg.get_short() {
                    let flag = format!("\\-{short}");
                    assert!(page.contains(&flag), "{kind}: -{short} is missing:\n{page}");
                    checked += 1;
                }
            }
        }
        assert!(checked > 30, "only {checked} flags were checked");
    }

    #[test]
    fn the_page_of_codeless_lists_the_subcommands() {
        let page = man("man");
        for name in ["run", "caps", "render", "serve", "ctl"] {
            assert!(page.contains(&format!("codeless\\-{name}")), "{name}");
        }
    }

    #[test]
    fn an_unknown_kind_is_none() {
        assert!(render(&command(), "man:nothing").is_none());
        assert!(render(&command(), "tcsh").is_none());
    }
}
