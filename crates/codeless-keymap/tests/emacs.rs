//! The shipped emacs profile: what its keys resolve to in each context.

use codeless_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, load, notation, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn emacs_layers() -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile("emacs", profile("emacs").unwrap().layer);
    layers
}

fn resolve(context: Context, keys: &str) -> Vec<String> {
    let bindings = emacs_layers().bindings(context);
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
        ("j", "view.scroll unit=line"),
        ("k", "view.scroll unit=line count=-1"),
        ("down", "view.scroll unit=line"),
        ("ctrl-n", "view.scroll unit=line"),
        ("up", "view.scroll unit=line count=-1"),
        ("ctrl-p", "view.scroll unit=line count=-1"),
        ("d", "view.scroll unit=half_page"),
        ("u", "view.scroll unit=half_page count=-1"),
        ("ctrl-d", "view.scroll unit=half_page"),
        ("ctrl-u", "view.scroll unit=half_page count=-1"),
        ("space", "view.scroll unit=page"),
        ("ctrl-v", "view.scroll unit=page"),
        ("backspace", "view.scroll unit=page count=-1"),
        ("pgup", "view.scroll unit=page count=-1"),
        ("alt-v", "view.scroll unit=page count=-1"),
        ("}", "view.goto target=block direction=next"),
        ("{", "view.goto target=block direction=prev"),
        ("alt-}", "view.goto target=block direction=next"),
        ("alt-{", "view.goto target=block direction=prev"),
        ("]", "view.goto target=heading direction=next"),
        ("[", "view.goto target=heading direction=prev"),
        ("alt-n", "view.goto target=heading direction=next"),
        ("alt-p", "view.goto target=heading direction=prev"),
        ("%", "view.goto target=percent"),
        ("<", "view.goto target=top"),
        (">", "view.goto target=bottom"),
        ("home", "view.goto target=top"),
        ("end", "view.goto target=bottom"),
        ("alt-<", "view.goto target=top"),
        ("alt->", "view.goto target=bottom"),
        ("G", "view.goto target=line"),
        ("alt-g g", "view.goto target=line"),
        ("tab", "view.goto target=link direction=next"),
        ("F", "view.goto target=link direction=prev"),
        ("shift-tab", "view.goto target=link direction=prev"),
        ("/", "prompt.open kind=search direction=forward"),
        ("?", "prompt.open kind=search direction=backward"),
        ("n", "search.next"),
        ("N", "search.prev"),
        ("#", "config.toggle name=view.line_numbers"),
        ("o", "hints.show"),
        ("enter", "view.follow"),
        ("l", "nav.back"),
        ("L", "nav.forward"),
        ("t", "pane.toggle name=toc"),
        ("T", "pane.open name=toc focus=false"),
        ("-", "pane.toggle name=dir"),
        ("ctrl-x d", "pane.toggle name=dir"),
        ("w", "pane.focus direction=next"),
        ("ctrl-x o", "pane.focus direction=next"),
        ("H", "pane.toggle name=history"),
        ("v", "view.column enabled=true"),
        ("V", "sel.start mode=line"),
        ("Y", "sel.yank target=line"),
        ("c", "sel.yank target=location"),
        (":", "prompt.open kind=command"),
        ("alt-x", "prompt.open kind=command"),
        ("ctrl-z", "term.suspend"),
        ("q", "session.close"),
        ("r", "view.redraw"),
        ("ctrl-l", "view.redraw"),
        ("M", "term.mouse toggle=true"),
        ("f1", "help.open"),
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
        (
            "t x",
            "view.goto target=till value=\"\\\"x\\\"\" direction=next",
        ),
        (
            "T x",
            "view.goto target=till value=\"\\\"x\\\"\" direction=prev",
        ),
        ("v", "sel.start mode=char"),
        ("space", "sel.start mode=char"),
        ("V", "sel.start mode=line"),
        ("y", "sel.yank target=selection"),
        ("enter", "sel.yank target=selection"),
        ("q", "view.column enabled=false"),
        ("esc", "view.column enabled=false"),
        ("ctrl-f", "view.goto target=char direction=next"),
        ("ctrl-b", "view.goto target=char direction=prev"),
        ("alt-f", "view.goto target=word direction=next"),
        ("alt-b", "view.goto target=word direction=prev"),
        ("ctrl-a", "view.goto target=line_start"),
        ("ctrl-e", "view.goto target=line_end"),
        ("ctrl-space", "sel.start mode=char"),
        ("alt-w", "sel.yank target=selection"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Cursor, keys), [command], "{keys}");
    }
    // The keys the document scrolls a line with move the cursor a row
    // (P48): the cursor moves and the text stays.
    let rows = [
        ("j", "view.goto target=row direction=next"),
        ("k", "view.goto target=row direction=prev"),
        ("down", "view.goto target=row direction=next"),
        ("up", "view.goto target=row direction=prev"),
        ("ctrl-n", "view.goto target=row direction=next"),
        ("ctrl-p", "view.goto target=row direction=prev"),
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
    assert_eq!(
        resolve(Context::Document, "w"),
        ["pane.focus direction=next"]
    );
}

#[test]
fn a_digit_after_f_is_the_character_to_find_and_zero_is_the_line_start_or_a_counts_digit() {
    assert_eq!(
        resolve(Context::Cursor, "f 3"),
        ["view.goto target=find value=\"\\\"3\\\"\" direction=next"]
    );
    let bindings = emacs_layers().bindings(Context::Cursor);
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
fn unbound_keys_dispatch_nothing() {
    // `ctrl-s` (zellij, XON/XOFF), `ctrl-space` (NUL), a bare `g`
    // (the last line is `G`) and `z` (ctrl-z suspends, P11) are not bound.
    for keys in ["ctrl-s", "ctrl-space", "g", "z"] {
        assert!(resolve(Context::Document, keys).is_empty(), "{keys}");
    }
}

#[test]
fn no_sequence_starts_with_ctrl_c_or_ctrl_h() {
    let loaded = load("emacs.toml", include_str!("../profiles/emacs.toml")).unwrap();
    for e in &loaded.entries {
        let first = e.keys[0];
        assert!(
            !(first == parse("ctrl-c").unwrap()
                || e.keys.len() > 1 && first == parse("ctrl-h").unwrap()),
            "{}",
            notation(&e.keys)
        );
    }
}

#[test]
fn ctrl_x_is_only_a_prefix() {
    let bindings = emacs_layers().bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("ctrl-x")), Lookup::Prefix);
    assert_eq!(bindings.lookup(&ks("alt-g")), Lookup::Prefix);
}

#[test]
fn f_and_slash_open_the_pane_prompts_in_panes() {
    for context in [Context::Toc, Context::Dir, Context::Results] {
        assert_eq!(resolve(context, "f"), ["prompt.open kind=filter"]);
        assert_eq!(resolve(context, "/"), ["prompt.open kind=find"]);
        // The rest falls through to the document.
        assert_eq!(resolve(context, "n"), ["search.next"]);
    }
    assert!(resolve(Context::Document, "f").is_empty());
}

#[test]
fn the_table_of_contents_moves_by_heading_and_folds() {
    let table = [
        ("j", "view.goto target=heading direction=next"),
        ("k", "view.goto target=heading direction=prev"),
        ("tab", "toc.expand"),
        ("shift-tab", "toc.collapse"),
        ("left", "toc.collapse"),
        ("right", "toc.expand"),
        ("enter", "pane.focus name=document"),
        ("esc", "pane.focus name=document"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Toc, keys), [command], "{keys}");
    }
}

#[test]
fn y_yanks_the_selection_in_select_context() {
    assert_eq!(resolve(Context::Select, "y"), ["sel.yank target=selection"]);
    assert_eq!(
        resolve(Context::Select, "alt-w"),
        ["sel.yank target=selection"]
    );
    assert!(resolve(Context::Document, "y").is_empty());
}

#[test]
fn no_unmodified_key_is_bound_to_suspend() {
    let loaded = load("emacs.toml", include_str!("../profiles/emacs.toml")).unwrap();
    for e in loaded
        .entries
        .iter()
        .filter(|e| e.command == "term.suspend")
    {
        assert_eq!(e.notation, "ctrl-z");
    }
}

#[test]
fn a_typed_count_resolves_with_capital_g_and_percent() {
    let bindings = emacs_layers().bindings(Context::Document);
    for (keys, command, count) in [
        ("1 2 0 G", "view.goto target=line", 120),
        ("5 0 %", "view.goto target=percent", 50),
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
        ("esc", "pane.focus name=document"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Dir, keys), [command], "{keys}");
    }
    // Moving falls through to the document.
    assert_eq!(resolve(Context::Dir, "j"), resolve(Context::Document, "j"));
    assert_eq!(
        resolve(Context::Dir, "down"),
        resolve(Context::Document, "down")
    );
}

#[test]
fn esc_in_the_results_context_leaves_the_pane_open() {
    assert_eq!(
        resolve(Context::Results, "esc"),
        ["pane.focus name=document"]
    );
}

#[test]
fn esc_clears_the_search_highlight_in_the_document() {
    assert_eq!(resolve(Context::Document, "esc"), ["search.clear"]);
}

#[test]
fn a_pending_count_swallows_the_first_esc() {
    assert_eq!(resolve(Context::Document, "3 esc"), Vec::<String>::new());
    assert_eq!(resolve(Context::Document, "3 esc esc"), ["search.clear"]);
}

#[test]
fn the_select_context_keeps_the_document_motions_and_esc_ends_the_selection() {
    for keys in ["j", "k", "G", "space", "down"] {
        assert_eq!(
            resolve(Context::Select, keys),
            resolve(Context::Document, keys),
            "{keys}"
        );
        assert!(!resolve(Context::Select, keys).is_empty(), "{keys}");
    }
    assert_eq!(resolve(Context::Select, "esc"), ["sel.clear"]);
}
