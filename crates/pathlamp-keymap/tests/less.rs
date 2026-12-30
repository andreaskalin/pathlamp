//! The shipped less profile: what its keys resolve to in each context.

use pathlamp_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, load, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn less_layers() -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile("less", profile("less").unwrap().layer);
    layers
}

fn resolve(context: Context, keys: &str) -> Vec<String> {
    let bindings = less_layers().bindings(context);
    let mut resolver = Resolver::new();
    let mut commands = Vec::new();
    for key in ks(keys) {
        for outcome in resolver.feed(&bindings, key) {
            if let Outcome::Resolved(r) = outcome {
                commands.push(r.command);
            }
        }
    }
    commands
}

#[test]
fn the_table_resolves_in_the_document() {
    let table = [
        ("enter", "view.scroll unit=line"),
        ("j", "view.scroll unit=line"),
        ("e", "view.scroll unit=line"),
        ("down", "view.scroll unit=line"),
        ("ctrl-e", "view.scroll unit=line"),
        ("y", "view.scroll unit=line count=-1"),
        ("k", "view.scroll unit=line count=-1"),
        ("up", "view.scroll unit=line count=-1"),
        ("ctrl-y", "view.scroll unit=line count=-1"),
        ("space", "view.scroll unit=page"),
        ("f", "view.scroll unit=page"),
        ("ctrl-f", "view.scroll unit=page"),
        ("b", "view.scroll unit=page count=-1"),
        ("ctrl-b", "view.scroll unit=page count=-1"),
        ("d", "view.scroll unit=half_page"),
        ("u", "view.scroll unit=half_page count=-1"),
        ("ctrl-d", "view.scroll unit=half_page"),
        ("ctrl-u", "view.scroll unit=half_page count=-1"),
        ("g", "view.goto target=line value=1"),
        ("G", "view.goto target=line"),
        ("%", "view.goto target=percent"),
        ("p", "view.goto target=percent"),
        ("/", "prompt.open kind=search direction=forward"),
        ("?", "prompt.open kind=search direction=backward"),
        ("n", "search.next"),
        ("N", "search.prev"),
        ("- N", "config.toggle name=view.line_numbers"),
        ("&", "prompt.open kind=lines"),
        ("esc u", "search.clear"),
        ("esc v", "view.column enabled=true"),
        (":", "prompt.open kind=command"),
        ("h", "help.open"),
        ("H", "help.open"),
        ("f1", "help.open"),
        ("q", "session.close"),
        ("r", "view.redraw"),
        ("ctrl-l", "view.redraw"),
        ("M", "term.mouse toggle=true"),
        ("ctrl-z", "term.suspend"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Document, keys), [command], "{keys}");
    }
}

#[test]
fn the_cursor_mode_has_its_keys_the_rows_and_the_documents_half_pages() {
    let table = [
        ("h", "view.goto target=char direction=prev"),
        ("l", "view.goto target=char direction=next"),
        ("w", "view.goto target=word direction=next"),
        ("b", "view.goto target=word direction=prev"),
        ("e", "view.goto target=word_end direction=next"),
        ("0", "view.goto target=line_start"),
        ("$", "view.goto target=line_end"),
        (
            "f x",
            "view.goto target=find value=\"\\\"x\\\"\" direction=next",
        ),
        (
            "F x",
            "view.goto target=find value=\"\\\"x\\\"\" direction=prev",
        ),
        ("v", "sel.start mode=char"),
        ("space", "sel.start mode=char"),
        ("V", "sel.start mode=line"),
        ("y", "sel.yank target=selection"),
        ("enter", "sel.yank target=selection"),
        ("q", "view.column enabled=false"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Cursor, keys), [command], "{keys}");
    }
    // No till motion here: `t` and `T` are less's tag keys, and fall
    // through to the document: go to definition and references.
    assert_eq!(resolve(Context::Cursor, "t"), ["sym.definition"]);
    assert_eq!(resolve(Context::Cursor, "T"), ["sym.references"]);
    // The keys the document scrolls a line with move the cursor a row
    // (P48): the cursor moves and the text stays.
    let rows = [
        ("j", "view.goto target=row direction=next"),
        ("k", "view.goto target=row direction=prev"),
        ("down", "view.goto target=row direction=next"),
        ("up", "view.goto target=row direction=prev"),
        ("ctrl-e", "view.goto target=row direction=next"),
        ("ctrl-y", "view.goto target=row direction=prev"),
    ];
    for (keys, command) in rows {
        assert_eq!(resolve(Context::Cursor, keys), [command], "{keys}");
    }
    // The half pages are the document's.
    assert_eq!(
        resolve(Context::Cursor, "d"),
        ["view.scroll unit=half_page"]
    );
    assert_eq!(
        resolve(Context::Cursor, "u"),
        ["view.scroll unit=half_page count=-1"]
    );
    // `esc` starts `esc u` and `esc v` in the document, but the mode's
    // own `esc` wins: it leaves at once, and those two are not reached.
    let bindings = less_layers().bindings(Context::Cursor);
    assert_eq!(
        bindings.lookup(&ks("esc")),
        Lookup::Command("view.column enabled=false")
    );
    assert_eq!(bindings.lookup(&ks("esc v")), Lookup::Unbound);
}

#[test]
fn a_digit_after_f_is_the_character_to_find_and_zero_is_the_line_start_or_a_counts_digit() {
    assert_eq!(
        resolve(Context::Cursor, "f 3"),
        ["view.goto target=find value=\"\\\"3\\\"\" direction=next"]
    );
    let bindings = less_layers().bindings(Context::Cursor);
    let mut resolver = Resolver::new();
    let mut resolved = Vec::new();
    for key in ks("0 1 0 l") {
        for outcome in resolver.feed(&bindings, key) {
            if let Outcome::Resolved(r) = outcome {
                resolved.push((r.command, r.count));
            }
        }
    }
    assert_eq!(
        resolved,
        [
            ("view.goto target=line_start".to_string(), None),
            ("view.goto target=char direction=next".to_string(), Some(10)),
        ]
    );
}

#[test]
fn marks_bind_a_typed_character() {
    // The command text with the typed key filled in is `keys.feed`'s
    // business (pathlamp-core's feed tests); here the rows themselves.
    let loaded = load("less.toml", include_str!("../profiles/less.toml")).unwrap();
    let command = |keys: &str| {
        loaded
            .entries
            .iter()
            .find(|e| e.notation == keys)
            .map(|e| e.command.clone())
    };
    assert_eq!(command("m <char>").unwrap(), "mark.set name={char}");
    assert_eq!(command("' <char>").unwrap(), "mark.jump name={char}");
    for keys in ["m a", "m 7", "' a"] {
        assert_eq!(resolve(Context::Document, keys).len(), 1, "{keys}");
    }
}

#[test]
fn unbound_keys_dispatch_nothing() {
    // There is no bare `z` (ctrl-z suspends, P11); a lone `esc` is only
    // a prefix.
    for keys in ["z", "esc"] {
        assert!(resolve(Context::Document, keys).is_empty(), "{keys}");
    }
}

#[test]
fn v_is_the_editor_but_in_the_cursor_mode() {
    for context in [
        Context::Document,
        Context::Toc,
        Context::Dir,
        Context::Results,
        Context::Select,
    ] {
        assert_eq!(resolve(context, "v"), ["user.open_editor"], "{context}");
    }
    assert_eq!(resolve(Context::Cursor, "v"), ["sel.start mode=char"]);
}

/// The sequences `esc` begins in the document.
const ESC: [(&str, &str); 7] = [
    ("u", "search.clear"),
    ("v", "view.column enabled=true"),
    ("/", "prompt.open kind=project"),
    ("f", "prompt.open kind=files"),
    ("t", "prompt.open kind=headings"),
    ("n", "view.goto target=result direction=next"),
    ("p", "view.goto target=result direction=prev"),
];

#[test]
fn a_selection_has_y_and_esc_and_keeps_the_esc_sequences() {
    assert_eq!(
        resolve(Context::Select, "y"),
        ["sel.yank target=selection"]
    );
    // `esc` clears at once, and what follows completes the sequence.
    assert_eq!(resolve(Context::Select, "esc"), ["sel.clear"]);
    for (key, command) in ESC {
        let keys = format!("esc {key}");
        assert_eq!(resolve(Context::Select, &keys), ["sel.clear", command]);
    }
    assert_eq!(
        resolve(Context::Select, "esc j"),
        ["sel.clear", "view.scroll unit=line"]
    );
}

#[test]
fn every_esc_sequence_of_the_document_is_one_of_a_selection() {
    let under = |context| -> Vec<(String, String)> {
        less_layers()
            .effective(context)
            .into_iter()
            .filter(|e| e.notation().starts_with("esc "))
            .map(|e| (e.notation(), e.command))
            .collect()
    };
    assert_eq!(under(Context::Select), under(Context::Document));
}

#[test]
fn the_table_of_contents_folds_and_returns_to_the_document() {
    let table = [
        ("left", "toc.collapse"),
        ("right", "toc.expand"),
        ("enter", "pane.focus name=document"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Toc, keys), [command], "{keys}");
    }
    // The rest is less's own.
    assert_eq!(resolve(Context::Toc, "j"), ["view.scroll unit=line"]);
}

#[test]
fn esc_is_only_a_prefix() {
    let bindings = less_layers().bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("esc")), Lookup::Prefix);
}

#[test]
fn no_unmodified_key_is_bound_to_suspend() {
    let loaded = load("less.toml", include_str!("../profiles/less.toml")).unwrap();
    for e in loaded
        .entries
        .iter()
        .filter(|e| e.command == "term.suspend")
    {
        assert_eq!(e.notation, "ctrl-z");
    }
}

#[test]
fn a_typed_count_resolves_with_g_and_percent() {
    let bindings = less_layers().bindings(Context::Document);
    for (keys, command, count) in [
        ("1 2 0 g", "view.goto target=line value=1", 120),
        ("1 2 0 G", "view.goto target=line", 120),
        ("5 0 %", "view.goto target=percent", 50),
        ("5 0 p", "view.goto target=percent", 50),
    ] {
        let mut resolver = Resolver::new();
        let resolved: Vec<_> = ks(keys)
            .into_iter()
            .flat_map(|k| resolver.feed(&bindings, k))
            .filter_map(|o| match o {
                Outcome::Resolved(r) => Some(r),
                _ => None,
            })
            .collect();
        assert_eq!(resolved.len(), 1, "{keys}");
        assert_eq!(resolved[0].command, command, "{keys}");
        assert_eq!(resolved[0].count, Some(count), "{keys}");
    }
}

#[test]
fn the_directory_pane_enters_goes_up_and_returns_to_the_document() {
    let table = [
        ("enter", "dir.enter"),
        ("l", "dir.enter"),
        ("right", "dir.enter"),
        ("backspace", "dir.up"),
        ("h", "dir.up"),
        ("left", "dir.up"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Dir, keys), [command], "{keys}");
    }
    // The pane's `esc` wins over the document's `esc u`: it returns to
    // the document at once.
    assert_eq!(
        less_layers().bindings(Context::Dir).lookup(&ks("esc")),
        Lookup::Command("pane.focus name=document")
    );
    // Moving falls through to the document.
    assert_eq!(resolve(Context::Dir, "j"), resolve(Context::Document, "j"));
    assert_eq!(
        resolve(Context::Dir, "down"),
        resolve(Context::Document, "down")
    );
}
