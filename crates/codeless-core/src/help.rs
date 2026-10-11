//! The content of the help document (`help.open`): the bindings of
//! `keys.effective` joined with the descriptions of `rpc.discover` by
//! command name, grouped by context the way the generated cheat sheet
//! is (`keys.effective format=markdown`): a section per context, an
//! entry per distinct command string, its keys (aliases) together; and
//! that as markdown, the reference.
//!
//! Pure: it takes what the two commands returned and does no I/O.

use codeless_text::sanitise;

pub mod sheet;

/// One binding of a context, as `keys.effective` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    /// The key sequence in canonical notation.
    pub keys: String,
    /// The bound command string.
    pub command: String,
    /// The layer it comes from: `base`, `profile:<name>` or `user`.
    pub origin: String,
    /// The label the label table gives the command string, if any.
    pub label: Option<String>,
}

/// A row of a section: one command string and every key that runs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub keys: Vec<String>,
    /// The bound command string.
    pub command: String,
    pub origins: Vec<String>,
    /// The label the label table gives the command string, if any.
    pub label: Option<String>,
    /// The first sentence of the command's description; `None` when
    /// `rpc.discover` does not know the command.
    pub summary: Option<String>,
}

/// The text shown for a command `rpc.discover` does not describe.
pub const NO_DESCRIPTION: &str = "(no description)";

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

/// Joins the bindings of each context (own bindings only) with the
/// command descriptions `(name, description)`. The entries of a section
/// are in the order of their first key without regard to case, then as
/// the key is written, so that `t`, `T` and `tab` stand together.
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
                            label: b.label.clone(),
                            summary: descriptions
                                .iter()
                                .find(|(n, _)| n == name)
                                .map(|(_, d)| summary(d)),
                        });
                    }
                }
            }
            entries.sort_by_cached_key(|entry| {
                let first = entry.keys.first().cloned().unwrap_or_default();
                (first.to_lowercase(), first)
            });
            Section {
                context: context.clone(),
                entries,
            }
        })
        .collect()
}

/// The command that pages on from the sheet to the reference.
const PAGE_DOWN: &str = "view.scroll unit=page";

/// The command that leaves the help.
const BACK: &str = "nav.back";

/// The key context the help is read in.
const HELP_CONTEXT: &str = "help";

/// The heading of the reference.
const REFERENCE: &str = "All keys";

/// The help as markdown: the title line, the key sheet of `first` in
/// `columns` pairs of columns, and the reference. `contexts` holds the
/// bindings in effect in each key context, `first` among them and the
/// section of `first` in front; `groups` are the label table's, as
/// `(name, title)`; `descriptions` are the commands' `(name,
/// description)`.
pub fn document(
    first: &str,
    columns: usize,
    contexts: &[(String, Vec<sheet::Bound>)],
    groups: &[(String, String)],
    descriptions: &[(String, String)],
) -> String {
    let shown = contexts
        .iter()
        .find(|(name, _)| name == first)
        .map_or(&[][..], |(_, bound)| bound.as_slice());
    let in_help = contexts
        .iter()
        .find(|(name, _)| name == HELP_CONTEXT)
        .map_or(&[][..], |(_, bound)| bound.as_slice());
    let title = sheet::title_line(
        first,
        &sheet::profiles(shown),
        &sheet::keys_of(HELP_CONTEXT, in_help, BACK),
        sheet::keys_of(HELP_CONTEXT, in_help, PAGE_DOWN)
            .first()
            .map(String::as_str),
    );
    let sheet = sheet::sheet(first, shown, groups);
    let own: Vec<(String, Vec<Binding>)> = contexts
        .iter()
        .map(|(name, bound)| {
            let held = bound
                .iter()
                .filter(|b| b.context == *name)
                .map(|b| Binding {
                    keys: b.keys.clone(),
                    command: b.command.clone(),
                    origin: b.origin.clone(),
                    label: b.labelled.as_ref().map(|l| l.label.clone()),
                })
                .collect();
            (name.clone(), held)
        })
        .collect();
    let reference = reference(&sections(&own, descriptions));
    // A link does not change the height of the table, so the lines
    // before the reference are the same with or without the links.
    let before = |table: &str| format!("{title}\n\n{table}\n# {REFERENCE}\n\n");
    let offset = before(&sheet::table(&sheet, columns, &|_| None))
        .matches('\n')
        .count();
    let table = sheet::table(&sheet, columns, &|row| {
        reference
            .entries
            .iter()
            .find(|at| at.context == row.context && at.command == row.command)
            .map(|at| offset + at.line)
    });
    format!("{}{}", before(&table), reference.text)
}

/// Where an entry stands in the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryAt {
    /// The context of the section the entry is in.
    pub context: String,
    /// The bound command string the entry is for.
    pub command: String,
    /// The 1-based line of the reference text that holds the entry.
    pub line: usize,
}

/// The reference as markdown, and where each entry stands in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    pub text: String,
    pub entries: Vec<EntryAt>,
}

/// The paragraph of a section with no entry.
const NO_BINDINGS: &str = "No bindings.";

/// The reference as markdown: a heading per section and a list item
/// per entry (its keys, its label if it has one, its command string,
/// the summary, the layers it comes from), so that every entry wraps at
/// any width; a section whose context falls through to another ends
/// with a line saying so, linked to that section. Keys and command
/// strings are code spans: they show as written, whatever markdown
/// they hold.
pub fn reference(sections: &[Section]) -> Reference {
    let mut text = String::new();
    let mut entries = Vec::new();
    for (i, section) in sections.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        text.push_str(&format!("## {}\n\n", section.context));
        if section.entries.is_empty() {
            text.push_str(NO_BINDINGS);
            text.push('\n');
        }
        for entry in &section.entries {
            entries.push(EntryAt {
                context: section.context.clone(),
                command: entry.command.clone(),
                line: text.matches('\n').count() + 1,
            });
            let keys: Vec<String> = entry.keys.iter().map(|k| code(k)).collect();
            let label = entry
                .label
                .as_ref()
                .map_or(String::new(), |label| format!("{label} - "));
            text.push_str(&format!(
                "- {} - {label}{} - {} ({})\n",
                keys.join(", "),
                code(&entry.command),
                entry.summary.as_deref().unwrap_or(NO_DESCRIPTION),
                entry.origins.join(", ")
            ));
        }
        if let Some(next) = fallback(&section.context) {
            text.push_str(&format!(
                "\nThe keys of [{next}](#{next}) work here too, unless bound above.\n"
            ));
        }
    }
    Reference { text, entries }
}

/// The name of the key context that `context` falls through to.
fn fallback(context: &str) -> Option<&'static str> {
    context
        .parse::<codeless_keymap::Context>()
        .ok()?
        .fallback()
        .map(codeless_keymap::Context::name)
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
            label: None,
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
                binding("f1", "pane.toggle name=toc", "base"),
            ],
        )];
        let sections = sections(&contexts, &described());
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].context, "document");
        assert_eq!(
            sections[0].entries,
            [
                Entry {
                    keys: vec!["f1".into()],
                    command: "pane.toggle name=toc".into(),
                    origins: vec!["base".into()],
                    label: None,
                    summary: Some("Opens or closes a pane".into()),
                },
                Entry {
                    keys: vec!["j".into(), "down".into()],
                    command: "view.scroll unit=line".into(),
                    origins: vec!["profile:vi".into(), "base".into()],
                    label: None,
                    summary: Some("Scrolls the view.".into()),
                },
            ]
        );
    }

    #[test]
    fn a_command_nobody_describes_is_kept_without_a_summary() {
        let contexts = vec![("toc".to_owned(), vec![binding("z", "no.such", "user")])];
        let sections = sections(&contexts, &described());
        assert_eq!(sections[0].entries[0].summary, None);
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
    fn the_reference_is_a_heading_per_section_and_a_list_item_per_entry() {
        let sections = [
            Section {
                context: "document".into(),
                entries: vec![
                    Entry {
                        keys: vec!["j".into(), "down".into()],
                        command: "view.scroll unit=line".into(),
                        origins: vec!["profile:vi".into(), "base".into()],
                        label: Some("line down".into()),
                        summary: Some("Scrolls the view.".into()),
                    },
                    Entry {
                        keys: vec!["z".into()],
                        command: "no.such".into(),
                        origins: vec!["user".into()],
                        label: None,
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
            reference(&sections).text,
            "## document\n\n\
             - `j`, `down` - line down - `view.scroll unit=line` - Scrolls the view. (profile:vi, base)\n\
             - `z` - `no.such` - (no description) (user)\n\n\
             ## results\n\n\
             No bindings.\n\n\
             The keys of [document](#document) work here too, unless bound above.\n"
        );
    }

    #[test]
    fn a_section_that_falls_through_to_document_says_so_after_its_entries_and_no_other_does() {
        let sections: Vec<Section> = ["document", "toc", "prompt", "hints", "ask"]
            .into_iter()
            .map(|context| Section {
                context: context.into(),
                entries: vec![Entry {
                    keys: vec!["z".into()],
                    command: "no.such".into(),
                    origins: vec!["user".into()],
                    label: None,
                    summary: None,
                }],
            })
            .collect();
        let line = "The keys of [document](#document) work here too, unless bound above.";
        let text = reference(&sections).text;
        let blocks: Vec<&str> = text.split("\n## ").collect();
        for (block, falls) in blocks.iter().zip([false, true, false, false, false]) {
            assert_eq!(block.contains(line), falls, "{block}");
        }
        assert!(blocks[1].contains(&format!("(user)\n\n{line}\n")));
    }

    #[test]
    fn every_entry_has_the_line_of_the_reference_that_holds_it() {
        let entry = |key: &str, command: &str| Entry {
            keys: vec![key.into()],
            command: command.into(),
            origins: vec!["base".into()],
            label: None,
            summary: None,
        };
        let sections = [
            Section {
                context: "document".into(),
                entries: vec![entry("a", "one.x"), entry("b", "two.x")],
            },
            Section {
                context: "toc".into(),
                entries: vec![entry("c", "three.x")],
            },
            Section {
                context: "dir".into(),
                entries: vec![],
            },
        ];
        let reference = reference(&sections);
        let lines: Vec<&str> = reference.text.lines().collect();
        let at: Vec<(&str, &str, usize)> = reference
            .entries
            .iter()
            .map(|e| (e.context.as_str(), e.command.as_str(), e.line))
            .collect();
        assert_eq!(
            at,
            [
                ("document", "one.x", 3),
                ("document", "two.x", 4),
                ("toc", "three.x", 8)
            ]
        );
        for (_, command, line) in at {
            assert!(lines[line - 1].contains(&format!("`{command}`")), "{line}");
        }
    }

    #[test]
    fn the_entries_of_a_section_are_in_case_insensitive_order_of_their_first_key() {
        let contexts = vec![(
            "toc".to_owned(),
            vec![
                binding("tab", "c.tab", "base"),
                binding("t", "c.t", "base"),
                binding("z", "c.z", "base"),
                binding("T", "c.big", "base"),
                binding("a", "c.a", "base"),
                binding("Y", "c.y", "base"),
            ],
        )];
        let keys: Vec<String> = sections(&contexts, &described())[0]
            .entries
            .iter()
            .map(|entry| entry.keys[0].clone())
            .collect();
        assert_eq!(keys, ["a", "T", "t", "tab", "Y", "z"]);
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
