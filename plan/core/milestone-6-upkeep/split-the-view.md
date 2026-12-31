# The view is split into parts

As a maintainer
I want `view.rs` in modules with one task each
so that a change to the view can be read and reviewed.

## Refinement

From the backlog, as it stood 2026-12-26:

* **Split the largest files** (refactoring review, 2026-12-05):
  `pathlamp-tui/src/view.rs` (rendering, session sync and a batched
  `apply_config` instead of five relayouts on `config.reload`),
  `pathlamp-core/src/commands/doc.rs` (file reading and named
  handlers), the `Open` slot (documents, directories, search),
  `prompt.rs`, `selection.rs`, `sym.rs`'s candidate lookup; and one
  reconciliation of the key-context stack in pathlamp-tui instead of
  eight `*_applied` flags. Piecewise, by the story that next works in
  each file.

* This story takes `view.rs` (3,129 lines on 2026-12-26). `sym.rs` has a
  story of its own; the other files wait for a story that works in them.

## Acceptance criteria

- [ ] Rendering, session sync and applying the configuration are modules
      of their own.
- [ ] `config.reload` lays the document out once.
- [ ] No other behaviour changes: the suite passes unedited, and random
      sequences give the same screens as `main`.

## Execution notes

* **Crates:** pathlamp-tui.
* **Depends on:** one-place-decided (core 7), which says whether this comes before or after the stories of the place (P139).
* **Model:** opus.
