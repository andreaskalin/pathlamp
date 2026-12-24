//! The manual pages and shell completions, generated from the argument
//! parser that drives the binary. `cargo xtask docs` runs the hidden
//! `--generate KIND` option to write them; see `docs/releasing.md`.

use clap::Command;
use clap_complete::Shell;

/// The shells that get a completion script, with the kind naming each.
const SHELLS: [(&str, Shell); 3] = [
    ("bash", Shell::Bash),
    ("zsh", Shell::Zsh),
    ("fish", Shell::Fish),
];

/// The command the pages are named after.
const NAME: &str = "pathlamp";

/// A copy of `command` with the arguments `global` ones pass down to
/// its subcommands already in place, and the version without the commit
/// of the build: the generated files are the same for every build.
fn built(command: &Command) -> Command {
    let mut command = command.clone().version(env!("CARGO_PKG_VERSION"));
    command.build();
    command
}

/// The subcommands that get a page: not the generated `help`.
fn subcommands(command: &Command) -> impl Iterator<Item = &Command> {
    command
        .get_subcommands()
        .filter(|s| s.get_name() != "help" && !s.is_hide_set())
}

/// The kinds `--generate` knows, one per generated file: `man` for the
/// page of `pathlamp`, `man:NAME` for that of subcommand NAME, and the
/// completion scripts `bash`, `zsh` and `fish`.
pub fn kinds(command: &Command) -> Vec<String> {
    let command = built(command);
    let mut kinds = vec!["man".to_string()];
    kinds.extend(subcommands(&command).map(|s| format!("man:{}", s.get_name())));
    kinds.extend(SHELLS.iter().map(|(kind, _)| (*kind).to_string()));
    kinds
}

/// The text of one generated file, or `None` for a kind that is not
/// listed by [`kinds`].
pub fn render(command: &Command, kind: &str) -> Option<Vec<u8>> {
    let mut command = built(command);
    if let Some((_, shell)) = SHELLS.iter().find(|(name, _)| *name == kind) {
        let mut out = Vec::new();
        clap_complete::generate(*shell, &mut command, NAME, &mut out);
        return Some(out);
    }
    let page = if kind == "man" {
        command
    } else {
        let name = kind.strip_prefix("man:")?;
        let sub = subcommands(&command).find(|s| s.get_name() == name)?;
        // A name is a `&'static str` without clap's `string` feature; the
        // process writes one page and exits.
        sub.clone().name(&*String::leak(format!("{NAME}-{name}")))
    };
    let mut out = Vec::new();
    clap_mangen::Man::new(page).render(&mut out).ok()?;
    Some(out)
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
    fn the_page_of_pathlamp_lists_the_subcommands() {
        let page = man("man");
        for name in ["run", "caps", "render", "serve", "ctl"] {
            assert!(page.contains(&format!("pathlamp\\-{name}")), "{name}");
        }
    }

    #[test]
    fn an_unknown_kind_is_none() {
        assert!(render(&command(), "man:nothing").is_none());
        assert!(render(&command(), "tcsh").is_none());
    }
}
