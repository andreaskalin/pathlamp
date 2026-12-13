//! The shipped vi profile: what its keys resolve to in each context.

use pathlamp_keymap::{
    Context, Key, Layers, Lookup, Outcome, Resolver, base, load, parse, profile,
};

fn ks(s: &str) -> Vec<Key> {
    s.split_whitespace().map(|k| parse(k).unwrap()).collect()
}

fn vi_layers() -> Layers {
    let mut layers = Layers::new(base().layer);
    layers.set_profile("vi", profile("vi").unwrap().layer);
    layers
}

fn resolve(context: Context, keys: &str) -> Vec<String> {
    let bindings = vi_layers().bindings(context);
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
        ("d", "view.scroll unit=half_page"),
        ("u", "view.scroll unit=half_page count=-1"),
        ("ctrl-d", "view.scroll unit=half_page"),
        ("ctrl-u", "view.scroll unit=half_page count=-1"),
        ("space", "view.scroll unit=page"),
        ("b", "view.scroll unit=page count=-1"),
        ("ctrl-f", "view.scroll unit=page"),
        ("ctrl-b", "view.scroll unit=page count=-1"),
        ("}", "view.goto target=block direction=next"),
        ("{", "view.goto target=block direction=prev"),
        ("] ]", "view.goto target=heading direction=next"),
        ("[ [", "view.goto target=heading direction=prev"),
        ("%", "view.goto target=percent"),
        ("g g", "view.goto target=line value=1"),
        ("G", "view.goto target=line"),
        ("tab", "view.goto target=link direction=next"),
        ("F", "view.goto target=link direction=prev"),
        ("shift-tab", "view.goto target=link direction=prev"),
        ("/", "prompt.open kind=search direction=forward"),
        ("?", "prompt.open kind=search direction=backward"),
        ("n", "search.next"),
        ("N", "search.prev"),
        ("#", "config.toggle name=view.line_numbers"),
        ("f", "hints.show"),
        ("enter", "view.follow"),
        ("H", "nav.back"),
        ("L", "nav.forward"),
        ("ctrl-o", "nav.back"),
        ("t", "pane.toggle name=toc"),
        ("T", "pane.open name=toc focus=false"),
        ("-", "pane.toggle name=dir"),
        ("w", "pane.focus direction=next"),
        ("ctrl-w w", "pane.focus direction=next"),
        ("g h", "pane.toggle name=history"),
        ("g ?", "help.open"),
        ("v", "view.column enabled=true"),
        ("V", "sel.start mode=line"),
        ("Y", "sel.yank target=line"),
        ("g y", "sel.yank target=location"),
        (":", "prompt.open kind=command"),
        ("ctrl-z", "term.suspend"),
        ("q", "session.close"),
        ("Z Z", "session.close"),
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
    // Outside the mode the keys are the document's again.
    assert_eq!(
        resolve(Context::Document, "w"),
        ["pane.focus direction=next"]
    );
    assert_eq!(resolve(Context::Select, "w"), ["pane.focus direction=next"]);
}

#[test]
fn a_digit_after_f_is_the_character_to_find_and_zero_is_the_line_start_or_a_counts_digit() {
    assert_eq!(
        resolve(Context::Cursor, "f 3"),
        ["view.goto target=find value=\"\\\"3\\\"\" direction=next"]
    );
    let bindings = vi_layers().bindings(Context::Cursor);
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
fn g_is_only_a_prefix() {
    let bindings = vi_layers().bindings(Context::Document);
    assert_eq!(bindings.lookup(&ks("g")), Lookup::Prefix);
}

#[test]
fn f_and_slash_open_the_pane_prompts_in_panes() {
    for context in [Context::Toc, Context::Dir, Context::Results] {
        assert_eq!(resolve(context, "f"), ["prompt.open kind=filter"]);
        assert_eq!(resolve(context, "/"), ["prompt.open kind=find"]);
        // The rest falls through to the document.
        assert_eq!(resolve(context, "d"), ["view.scroll unit=half_page"]);
    }
    assert_eq!(resolve(Context::Dir, "j"), ["view.scroll unit=line"]);
}

#[test]
fn the_table_of_contents_moves_by_heading_and_folds() {
    let table = [
        ("j", "view.goto target=heading direction=next"),
        ("k", "view.goto target=heading direction=prev"),
        ("h", "toc.collapse"),
        ("l", "toc.expand"),
        ("left", "toc.collapse"),
        ("right", "toc.expand"),
        ("enter", "pane.focus name=document"),
        ("esc", "pane.focus name=document"),
    ];
    for (keys, command) in table {
        assert_eq!(resolve(Context::Toc, keys), [command], "{keys}");
    }
    // The arrows still move the document line by line.
    assert_eq!(resolve(Context::Toc, "down"), ["view.scroll unit=line"]);
}

#[test]
fn y_yanks_the_selection_in_select_context() {
    assert_eq!(resolve(Context::Select, "y"), ["sel.yank target=selection"]);
    assert!(resolve(Context::Document, "y").is_empty());
}

#[test]
fn no_unmodified_key_is_bound_to_suspend() {
    let loaded = load("vi.toml", include_str!("../profiles/vi.toml")).unwrap();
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
    let bindings = vi_layers().bindings(Context::Document);
    for (keys, command, count) in [
        ("1 2 0 G", "view.goto target=line", 120),
        ("1 2 0 g g", "view.goto target=line value=1", 120),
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
    for keys in ["j", "k", "g g", "G", "space", "down"] {
        assert_eq!(
            resolve(Context::Select, keys),
            resolve(Context::Document, keys),
            "{keys}"
        );
        assert!(!resolve(Context::Select, keys).is_empty(), "{keys}");
    }
    assert_eq!(resolve(Context::Select, "esc"), ["sel.clear"]);
}
