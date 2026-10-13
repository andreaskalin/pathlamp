//! The shipped keys for go to definition: vi `g d`, emacs `D` with
//! `alt-.` as its alias, less `t`. Each is bound in the document
//! context, so the cursor mode has it by fall-through; the label table
//! names it.

use codeless_keymap::{Context, Key, Layers, Outcome, Resolver, base, labels, parse, profile};

fn layers(name: &str) -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    layers
}

fn resolve(name: &str, context: Context, keys: &str) -> Vec<String> {
    let bindings = layers(name).bindings(context);
    let mut resolver = Resolver::new();
    let mut commands = Vec::new();
    for key in keys
        .split_whitespace()
        .map(|k| -> Key { parse(k).unwrap() })
    {
        for outcome in resolver.feed(&bindings, key) {
            if let Outcome::Resolved(r) = outcome {
                commands.push(r.command);
            }
        }
    }
    commands
}

const KEYS: [(&str, &str); 4] = [
    ("vi", "g d"),
    ("emacs", "D"),
    ("emacs", "alt-."),
    ("less", "t"),
];

#[test]
fn each_profile_binds_its_key_to_sym_definition_in_the_document() {
    for (name, keys) in KEYS {
        assert_eq!(
            resolve(name, Context::Document, keys),
            ["sym.definition"],
            "{name}: {keys}"
        );
    }
}

#[test]
fn the_cursor_mode_has_the_same_keys_by_fall_through() {
    for (name, keys) in KEYS.iter().filter(|(name, _)| *name != "less") {
        assert_eq!(
            resolve(name, Context::Cursor, keys),
            ["sym.definition"],
            "{name}: {keys}"
        );
    }
}

#[test]
fn in_the_cursor_mode_of_less_t_and_a_character_is_still_the_till_motion() {
    assert_eq!(
        resolve("less", Context::Cursor, "t x"),
        ["view.goto target=till value=\"\\\"x\\\"\" direction=next"]
    );
}

#[test]
fn the_label_table_calls_it_go_to_definition_in_the_links_group() {
    let label = labels().get("sym.definition").expect("a label");
    assert_eq!(
        (label.group.as_str(), label.label.as_str()),
        ("links", "go to definition")
    );
}
