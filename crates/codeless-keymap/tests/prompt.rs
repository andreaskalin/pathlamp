//! The `prompt` context of the shipped profiles: line editing is the
//! same in every profile, each action on an unmodified key with the
//! emacs chords as aliases, and a typed character is inserted.

use codeless_keymap::{Context, Layers, Outcome, Resolver, base, parse, profile};

fn resolve(profile_name: &str, key: &str) -> Vec<String> {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(profile_name, profile(profile_name).unwrap().layer);
    let bindings = layers.bindings(Context::Prompt);
    Resolver::new()
        .feed(&bindings, parse(key).unwrap())
        .into_iter()
        .filter_map(|outcome| match outcome {
            Outcome::Resolved(r) => Some(r.command),
            _ => None,
        })
        .collect()
}

const TABLE: &[(&str, &str)] = &[
    ("left", "prompt.edit action=move_char direction=back"),
    ("ctrl-b", "prompt.edit action=move_char direction=back"),
    ("right", "prompt.edit action=move_char direction=forward"),
    ("ctrl-f", "prompt.edit action=move_char direction=forward"),
    ("shift-left", "prompt.edit action=move_word direction=back"),
    ("alt-b", "prompt.edit action=move_word direction=back"),
    (
        "shift-right",
        "prompt.edit action=move_word direction=forward",
    ),
    ("alt-f", "prompt.edit action=move_word direction=forward"),
    ("home", "prompt.edit action=move_line direction=back"),
    ("ctrl-a", "prompt.edit action=move_line direction=back"),
    ("end", "prompt.edit action=move_line direction=forward"),
    ("ctrl-e", "prompt.edit action=move_line direction=forward"),
    ("backspace", "prompt.edit action=delete_char direction=back"),
    ("ctrl-h", "prompt.edit action=delete_char direction=back"),
    ("delete", "prompt.edit action=delete_char direction=forward"),
    ("ctrl-d", "prompt.edit action=delete_char direction=forward"),
    ("shift-backspace", "prompt.edit action=delete_word_back"),
    ("ctrl-w", "prompt.edit action=delete_word_back"),
    ("alt-backspace", "prompt.edit action=delete_word_back"),
    (
        "shift-delete",
        "prompt.edit action=kill_line direction=forward",
    ),
    ("ctrl-k", "prompt.edit action=kill_line direction=forward"),
    ("shift-home", "prompt.edit action=kill_to_start"),
    ("ctrl-u", "prompt.edit action=kill_to_start"),
    ("shift-insert", "prompt.edit action=yank"),
    ("ctrl-y", "prompt.edit action=yank"),
    ("f2", "prompt.edit action=transpose"),
    ("ctrl-t", "prompt.edit action=transpose"),
    ("up", "prompt.edit action=history direction=back"),
    ("ctrl-p", "prompt.edit action=history direction=back"),
    ("down", "prompt.edit action=history direction=forward"),
    ("ctrl-n", "prompt.edit action=history direction=forward"),
    ("a", r#"prompt.edit action=insert text="\"a\"""#),
    ("space", "prompt.edit action=insert text=\" \""),
];

#[test]
fn every_profile_edits_the_line_the_same_way() {
    for name in ["less", "vi", "emacs"] {
        for (key, command) in TABLE {
            assert_eq!(resolve(name, key), [*command], "{name}: {key}");
        }
    }
}

#[test]
fn a_letter_is_inserted_not_a_navigation_key() {
    for name in ["less", "vi", "emacs"] {
        assert_eq!(
            resolve(name, "j"),
            [r#"prompt.edit action=insert text="\"j\"""#],
            "{name}"
        );
    }
}
