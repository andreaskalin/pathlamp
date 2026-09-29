//! PLACEHOLDER: a tiny in-code base layer and the `vi`, `emacs` and
//! `less` profiles, so the layer mechanism can be exercised before the
//! profiles exist as data. Keys milestone 2 (profiles) replaces this
//! module with the shipped data files; nothing else should depend on
//! its contents. Commands are plain strings: several do not exist yet.

use codeless_keymap::{Context, Layer, parse};

/// The profile active at the start of a session.
pub(crate) const DEFAULT_PROFILE: &str = "vi";

type Row = (Context, &'static str, &'static str);

fn layer(rows: &[Row]) -> Layer {
    let mut layer = Layer::new();
    for (context, keys, command) in rows {
        let keys: Vec<_> = keys
            .split_whitespace()
            .map(|k| parse(k).expect("placeholder notation is valid"))
            .collect();
        layer
            .bind(*context, &keys, *command)
            .expect("placeholder sequences are not empty");
    }
    layer
}

/// Safe keys only: unmodified printable keys, arrows, paging, home/end,
/// enter, esc and so on.
pub(crate) fn base() -> Layer {
    use Context::{Dir, Document};
    layer(&[
        (Document, "up", "view.scroll unit=line count=-1"),
        (Document, "down", "view.scroll unit=line"),
        (Document, "pgup", "view.scroll unit=page count=-1"),
        (Document, "pgdn", "view.scroll unit=page"),
        (Document, "home", "view.goto target=top"),
        (Document, "end", "view.goto target=bottom"),
        (Document, "f1", "pane.toggle name=help"),
        (Document, "esc", "search.clear"),
        (Document, "q", "session.close"),
        (Dir, "enter", "dir.enter"),
        (Dir, "backspace", "dir.up"),
    ])
}

/// The profile layers, by name. Each binds `ctrl-z` to `term.suspend`
/// and `ctrl-l` to `view.redraw`, which have no unmodified key yet: the
/// base layer takes safe keys only.
pub(crate) fn profiles() -> Vec<(&'static str, Layer)> {
    use Context::Document;
    vec![
        (
            "vi",
            layer(&[
                (Document, "j", "view.scroll unit=line"),
                (Document, "k", "view.scroll unit=line count=-1"),
                (Document, "d", "view.scroll unit=half_page"),
                (Document, "u", "view.scroll unit=half_page count=-1"),
                (Document, "space", "view.scroll unit=page"),
                (Document, "b", "view.scroll unit=page count=-1"),
                (Document, "ctrl-f", "view.scroll unit=page"),
                (Document, "ctrl-b", "view.scroll unit=page count=-1"),
                (Document, "g g", "view.goto target=line value=1"),
                (Document, "G", "view.goto target=line"),
                (Document, "%", "view.goto target=percent"),
                (Document, "}", "view.goto target=block direction=next"),
                (Document, "{", "view.goto target=block direction=prev"),
                (Document, "] ]", "view.goto target=heading direction=next"),
                (Document, "[ [", "view.goto target=heading direction=prev"),
                (Document, "/", "prompt.open kind=search direction=forward"),
                (Document, "?", "prompt.open kind=search direction=backward"),
                (Document, "n", "search.next"),
                (Document, "N", "search.prev"),
                (Document, "enter", "view.follow"),
                (Document, "tab", "view.goto target=link direction=next"),
                (Document, "H", "nav.back"),
                (Document, "L", "nav.forward"),
                (Document, "t", "pane.toggle name=toc"),
                (Document, "-", "pane.toggle name=dir"),
                (Document, "ctrl-d", "view.scroll unit=half_page"),
                (Document, "ctrl-u", "view.scroll unit=half_page count=-1"),
                (Document, "ctrl-l", "view.redraw"),
                (Document, "ctrl-z", "term.suspend"),
            ]),
        ),
        (
            "emacs",
            layer(&[
                (Document, "n", "view.scroll unit=line"),
                (Document, "p", "view.scroll unit=line count=-1"),
                (Document, "d", "view.scroll unit=half_page"),
                (Document, "u", "view.scroll unit=half_page count=-1"),
                (Document, "space", "view.scroll unit=page"),
                (Document, "/", "prompt.open kind=search direction=forward"),
                (Document, "enter", "view.follow"),
                (Document, "o", "hints.show"),
                (Document, "l", "nav.back"),
                (Document, "r", "nav.forward"),
                (Document, "ctrl-n", "view.scroll unit=line"),
                (Document, "ctrl-p", "view.scroll unit=line count=-1"),
                (Document, "ctrl-v", "view.scroll unit=page"),
                (Document, "alt-}", "view.goto target=block direction=next"),
                (Document, "alt-{", "view.goto target=block direction=prev"),
                (Document, "alt-n", "view.goto target=heading direction=next"),
                (Document, "alt-p", "view.goto target=heading direction=prev"),
                (Document, "alt-v", "view.scroll unit=page count=-1"),
                (
                    Document,
                    "ctrl-s",
                    "prompt.open kind=search direction=forward",
                ),
                (Document, "ctrl-c t", "pane.toggle name=toc"),
                (Document, "ctrl-l", "view.redraw"),
                (Document, "ctrl-z", "term.suspend"),
            ]),
        ),
        (
            "less",
            layer(&[
                (Document, "j", "view.scroll unit=line"),
                (Document, "k", "view.scroll unit=line count=-1"),
                (Document, "e", "view.scroll unit=line"),
                (Document, "y", "view.scroll unit=line count=-1"),
                (Document, "d", "view.scroll unit=half_page"),
                (Document, "u", "view.scroll unit=half_page count=-1"),
                (Document, "f", "view.scroll unit=page"),
                (Document, "b", "view.scroll unit=page count=-1"),
                (Document, "space", "view.scroll unit=page"),
                (Document, "ctrl-f", "view.scroll unit=page"),
                (Document, "ctrl-b", "view.scroll unit=page count=-1"),
                (Document, "g", "view.goto target=line value=1"),
                (Document, "G", "view.goto target=line"),
                (Document, "%", "view.goto target=percent"),
                (Document, "/", "prompt.open kind=search direction=forward"),
                (Document, "?", "prompt.open kind=search direction=backward"),
                (Document, "n", "search.next"),
                (Document, "N", "search.prev"),
                (Document, "enter", "view.scroll unit=line"),
                (Document, "ctrl-l", "view.redraw"),
                (Document, "ctrl-z", "term.suspend"),
            ]),
        ),
    ]
}
