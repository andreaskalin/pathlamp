//! The shipped keys for find references: vi `g r`, emacs `R` with
//! `alt-,` as its alias, less `T`. Each is bound in the document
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
    ("vi", "g r"),
    ("emacs", "R"),
    ("emacs", "alt-,"),
    ("less", "T"),
];

#[test]
fn each_profile_binds_its_key_to_sym_references_in_the_document() {
    for (name, keys) in KEYS {
        assert_eq!(
            resolve(name, Context::Document, keys),
            ["sym.references"],
            "{name}: {keys}"
        );
    }
}

#[test]
fn the_cursor_mode_has_the_same_keys_by_fall_through() {
    for (name, keys) in KEYS {
        assert_eq!(
            resolve(name, Context::Cursor, keys),
            ["sym.references"],
            "{name}: {keys}"
        );
    }
}

#[test]
fn the_label_table_calls_it_references_in_the_links_group() {
    let label = labels().get("sym.references").expect("a label");
    assert_eq!(
        (label.group.as_str(), label.label.as_str()),
        ("links", "references")
    );
}
