//! The content of the help screen: the bindings of `keys.effective`
//! joined with the descriptions of `rpc.discover` by command name,
//! grouped by context the way the generated cheat sheet is
//! (`keys.effective format=markdown`): a section per context, a row
//! per distinct command string, its keys (aliases) together.
//!
//! Pure: it takes what the two commands returned and does no I/O.

use codeless_text::sanitise;

/// One binding of a context, as `keys.effective` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The key sequence in canonical notation.
    pub keys: String,
    /// The bound command string.
    pub command: String,
    /// The layer it comes from: `base`, `profile:<name>` or `user`.
    pub origin: String,
}

/// A row of a section: one command string and every key that runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub keys: Vec<String>,
    /// The bound command string.
    pub command: String,
    pub origins: Vec<String>,
    /// The first sentence of the command's description; `None` when
    /// `rpc.discover` does not know the command.
    pub summary: Option<String>,
}

/// The text shown for a command `rpc.discover` does not describe.
pub const NO_DESCRIPTION: &str = "(no description)";

impl Entry {
    /// The row as one line: the keys, the command string, the summary.
    pub fn text(&self) -> String {
        let summary = self.summary.as_deref().unwrap_or(NO_DESCRIPTION);
        format!("{}  {} - {summary}", self.keys.join(", "), self.command)
    }
}

/// A context and its rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub context: String,
    pub entries: Vec<Entry>,
}

/// The first sentence of a command's description, on one line.
pub fn summary(description: &str) -> String {
    let words: Vec<&str> = description.split_whitespace().collect();
    let end = words
        .iter()
        .position(|w| w.ends_with('.'))
        .map_or(words.len(), |i| i + 1);
    words[..end].join(" ")
}

/// Joins the bindings of each context (own bindings only, in the order
/// given) with the command descriptions `(name, description)`.
pub fn sections(
    contexts: &[(String, Vec<Binding>)],
    descriptions: &[(String, String)],
) -> Vec<Section> {
    contexts
        .iter()
        .map(|(context, bindings)| {
            let mut entries: Vec<Entry> = Vec::new();
            for b in bindings {
                match entries.iter_mut().find(|e| e.command == b.command) {
                    Some(entry) => {
                        entry.keys.push(b.keys.clone());
                        if !entry.origins.contains(&b.origin) {
                            entry.origins.push(b.origin.clone());
                        }
                    }
                    None => {
                        let name = b.command.split_whitespace().next().unwrap_or_default();
                        entries.push(Entry {
                            keys: vec![b.keys.clone()],
                            command: b.command.clone(),
                            origins: vec![b.origin.clone()],
                            summary: descriptions
                                .iter()
                                .find(|(n, _)| n == name)
                                .map(|(_, d)| summary(d)),
                        });
                    }
                }
            }
            Section {
                context: context.clone(),
                entries,
            }
        })
        .collect()
}

/// The paragraph of a section with no entry.
const NO_BINDINGS: &str = "No bindings.";

/// The reference as markdown: a heading per section and a list item
/// per entry (its keys, its command string, the summary, the layers it
/// comes from), so that every entry wraps at any width. Keys and
/// command strings are code spans: they show as written, whatever
/// markdown they hold.
pub fn reference(sections: &[Section]) -> String {
    let sections: Vec<String> = sections
        .iter()
        .map(|section| {
            let mut out = format!("## {}\n\n", section.context);
            if section.entries.is_empty() {
                out.push_str(NO_BINDINGS);
                out.push('\n');
            }
            for entry in &section.entries {
                let keys: Vec<String> = entry.keys.iter().map(|k| code(k)).collect();
                out.push_str(&format!(
                    "- {} - {} - {} ({})\n",
                    keys.join(", "),
                    code(&entry.command),
                    entry.summary.as_deref().unwrap_or(NO_DESCRIPTION),
                    entry.origins.join(", ")
                ));
            }
            out
        })
        .collect();
    sections.join("\n")
}

/// `text` as a markdown code span that shows it literally, on one line:
/// control characters are replaced and the rest sanitised, the fence is
/// longer than any run of backticks in it, and a text that starts or
/// ends with a backtick or a space is padded, as CommonMark strips one
/// space from each end.
fn code(text: &str) -> String {
    let flat: String = text
        .chars()
        .map(|c| if c.is_control() { '\u{fffd}' } else { c })
        .collect();
    let shown = sanitise(&flat);
    let longest = shown
        .split(|c| c != '`')
        .map(str::len)
        .max()
        .unwrap_or_default();
    let fence = "`".repeat(longest + 1);
    let edge = |c: char| c == '`' || c == ' ';
    let pad = if shown.starts_with(edge) || shown.ends_with(edge) {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{shown}{pad}{fence}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn binding(keys: &str, command: &str, origin: &str) -> Binding {
        Binding {
            keys: keys.into(),
            command: command.into(),
            origin: origin.into(),
        }
    }

    fn described() -> Vec<(String, String)> {
        vec![
            (
                "view.scroll".into(),
                "Scrolls the view.  Takes a `unit`.".into(),
            ),
            ("pane.toggle".into(), "Opens or closes a pane".into()),
        ]
    }

    #[test]
    fn the_summary_is_the_first_sentence_on_one_line() {
        assert_eq!(
            summary("Scrolls the\n   view. Takes a unit."),
            "Scrolls the view."
        );
        assert_eq!(summary("No full stop"), "No full stop");
        assert_eq!(summary("Ends here."), "Ends here.");
        assert_eq!(
            summary("Uses e.g.x like this. More."),
            "Uses e.g.x like this."
        );
        assert_eq!(summary(""), "");
    }

    #[test]
    fn aliases_of_a_command_string_share_a_row_and_are_joined_by_command_name() {
        let contexts = vec![(
            "document".to_owned(),
            vec![
                binding("j", "view.scroll unit=line", "profile:vi"),
                binding("down", "view.scroll unit=line", "base"),
                binding("f1", "pane.toggle name=help", "base"),
            ],
        )];
        let sections = sections(&contexts, &described());
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].context, "document");
        assert_eq!(
            sections[0].entries,
            [
                Entry {
                    keys: vec!["j".into(), "down".into()],
                    command: "view.scroll unit=line".into(),
                    origins: vec!["profile:vi".into(), "base".into()],
                    summary: Some("Scrolls the view.".into()),
                },
                Entry {
                    keys: vec!["f1".into()],
                    command: "pane.toggle name=help".into(),
                    origins: vec!["base".into()],
                    summary: Some("Opens or closes a pane".into()),
                },
            ]
        );
    }

    #[test]
    fn a_command_nobody_describes_is_kept_without_a_summary() {
        let contexts = vec![("toc".to_owned(), vec![binding("z", "no.such", "user")])];
        let sections = sections(&contexts, &described());
        assert_eq!(sections[0].entries[0].summary, None);
        assert!(sections[0].entries[0].text().contains(NO_DESCRIPTION));
    }

    #[test]
    fn every_context_gets_a_section_in_the_order_given_even_when_empty() {
        let contexts = vec![
            ("document".to_owned(), vec![]),
            ("toc".to_owned(), vec![binding("t", "view.scroll", "base")]),
        ];
        let names: Vec<_> = sections(&contexts, &described())
            .into_iter()
            .map(|s| s.context)
            .collect();
        assert_eq!(names, ["document", "toc"]);
    }

    #[test]
    fn the_text_of_a_row_names_keys_command_and_summary() {
        let entry = Entry {
            keys: vec!["j".into(), "down".into()],
            command: "view.scroll unit=line".into(),
            origins: vec!["base".into()],
            summary: Some("Scrolls the view.".into()),
        };
        assert_eq!(
            entry.text(),
            "j, down  view.scroll unit=line - Scrolls the view."
        );
    }

    #[test]
    fn the_reference_is_a_heading_per_section_and_a_list_item_per_entry() {
        let sections = [
            Section {
                context: "document".into(),
                entries: vec![
                    Entry {
                        keys: vec!["j".into(), "down".into()],
                        command: "view.scroll unit=line".into(),
                        origins: vec!["profile:vi".into(), "base".into()],
                        summary: Some("Scrolls the view.".into()),
                    },
                    Entry {
                        keys: vec!["z".into()],
                        command: "no.such".into(),
                        origins: vec!["user".into()],
                        summary: None,
                    },
                ],
            },
            Section {
                context: "results".into(),
                entries: vec![],
            },
        ];
        assert_eq!(
            reference(&sections),
            "## document\n\n\
             - `j`, `down` - `view.scroll unit=line` - Scrolls the view. (profile:vi, base)\n\
             - `z` - `no.such` - (no description) (user)\n\n\
             ## results\n\n\
             No bindings.\n"
        );
    }

    #[test]
    fn a_code_span_shows_its_text_literally() {
        assert_eq!(code("g ?"), "`g ?`");
        assert_eq!(code("*_[<|\\"), "`*_[<|\\`");
        assert_eq!(code("a`b"), "``a`b``");
        assert_eq!(code("a``b`c"), "```a``b`c```");
        assert_eq!(code("`"), "`` ` ``");
        assert_eq!(code("x`"), "`` x` ``");
        assert_eq!(code(" x "), "`  x  `");
    }

    #[test]
    fn a_code_span_holds_no_control_or_bidi_character_and_stays_on_one_line() {
        let shown = code("a\u{1b}[31m\nb\tc\u{202e}d");
        assert!(
            !shown.contains(['\u{1b}', '\n', '\t', '\u{202e}']),
            "{shown:?}"
        );
        assert!(
            shown.starts_with("`a") && shown.ends_with("d`"),
            "{shown:?}"
        );
    }
}
