//! The send key, `S`, in the shipped profiles (P119; release 5,
//! send-key): bound in the document, and reached from the cursor mode and
//! from a selection by falling through.

use pathlamp_keymap::{Context, Key, Layers, Outcome, Resolver, base, parse, profile};

const PROFILES: [&str; 3] = ["vi", "emacs", "less"];

fn resolve(name: &str, context: Context, notation: &str) -> Vec<String> {
    let mut layers = Layers::new(base().layer);
    layers.set_profile(name, profile(name).unwrap().layer);
    let bindings = layers.bindings(context);
    let mut resolver = Resolver::new();
    let key: Key = parse(notation).unwrap();
    resolver
        .feed(&bindings, key)
        .into_iter()
        .filter_map(|outcome| match outcome {
            Outcome::Resolved(resolved) => Some(resolved.command),
            _ => None,
        })
        .collect()
}

#[test]
fn shift_s_sends_in_the_document_the_cursor_mode_and_a_selection() {
    for name in PROFILES {
        for context in [Context::Document, Context::Cursor, Context::Select] {
            assert_eq!(
                resolve(name, context, "S"),
                ["view.send"],
                "{name} {context:?}"
            );
        }
    }
}
