# View follows the session

As a user of the viewer or a script on a headless session
I want what the view shows to be the session's current document
so that `doc.open` over a socket changes the screen, and there is one
holder of the open document, not two.

## Refinement

* `docs/decisions.md`, P1 and P3: the session holds the current
  location; the client shows the current document at it. Today
  `codeless_tui::view::open_file` parses the file itself and the
  session's `doc.open` is a separate thing. After this story the
  client opens files with `doc.open`, and the view is derived from the
  session.
* After every dispatched command the loop compares the location's
  generation (from `session-state`) with the one it last showed. If it
  changed, the view lays out the current document and puts its top and
  cursor at the location. If it did not, the view is untouched.
* `ViewState::open` stays as the layout step; `open_file` is replaced
  by a call to `doc.open` and a re-sync. `codeless FILE` and
  `codeless render` take the same path.
* The client moves its own cursor (scroll, `view.cursor`) and, once
  `nav.update` exists, reports it; `nav.update` is owned by nav 1. In
  this story the cursor and top line are read from the location when
  the generation changes, and nothing is reported back yet.
* With no current document the view shows an empty document, not an
  error.
* Out of scope: history, `nav.*`, directories as documents.

## Acceptance criteria

- [x] On a virtual client, `doc.open path=a.md` followed by
      `view.render` shows `a.md`; a second `doc.open path=b.md` shows
      `b.md`.
- [x] `doc.open` of an already open path shows that document again at
      the location's top.
- [x] A command that does not change the generation (`view.scroll`)
      does not reset the top line.
- [x] `doc.close` of the current document shows the new current
      document, or an empty view when none remains.
- [x] `codeless FILE` and `codeless render FILE` output is
      byte-identical to before this story, checked with the existing
      viewer and render tests.
- [x] The view holds no document of its own: opening a file only
      through `doc.open` is enough for every `view.*` command to work.

## Execution notes

* **Crates:** codeless-tui, codeless (the callers of `open_file`).
* **Commands:** none new; changes what `view.*` shows.
* **Depends on:** session-state.
* **Model:** sonnet.
