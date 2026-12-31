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

The criteria that hold are those under "Adjusted" below.

## Execution notes

* **Crates:** pathlamp-tui.
* **Part 1 is this story, part 2 is [following-the-session-apart](following-the-session-apart.md).** The draft of one-place-decided would rather
  move `follow` before its own work; that story decides.
* **Depends on:** one-place-decided (core 7), which says whether this comes before or after the stories of the place (P139).
* **Model:** opus.

## Adjusted (2026-12-31, against the code)

* **Read.** `crates/pathlamp-tui/src/view.rs` has 3,926 lines, not 3,129. Main parts: `DocView` l. 298–1430, `ViewState` ~l. 1492–2400, `follow` l. 2473 to ~3095 (one function of about 620 lines: it follows the session), `reweave` l. 3100, `follow_config` l. 3193–3226, rendering ~l. 3240–3560, the `view.*` commands l. 3564–3690.
* `follow_config` asks `config.get` six times, and each setter lays the document out by itself (`set_join_lines` 2321, `set_tab_width` 2334, `set_line_numbers` 2353, `set_wrap_lines` 2366, `set_code_line_numbers` 2383). A `config.reload` that changes four options lays out four times.
* There are now six `*_applied` flags in `ViewState`, and `applied`/`applied_pick` in `PromptState`.
* view-works-out-its-rows (core 7) rewrites `follow` and the fields of the place. Moving them first would be work done twice. So the story is split.

**Part 1, rendering and options apart (3 points, before core 7).**

- [ ] The rendering functions are in a module of their own, and so is what follows the options. `view.rs` loses them; no test is edited except its `use` lines.
- [ ] A change of several options in one turn lays the document out once (a test counts the layouts; red first).
- [ ] The place on the screen after such a change is the one the separate changes gave.

**Part 2, following the session apart (3 points, after view-works-out-its-rows).**

- [ ] `follow` is split by what it follows (document, location, search, prompt, options), each part a function that can be read on one screen or two.
- [ ] The `*_applied` flags are one record of what was last taken from the session, compared in one place.
- [ ] Random command sequences give the same screens as `main` (the walk of core 7's one-walk-through-the-viewer).

* If view-works-out-its-rows already leaves `follow` in parts, part 2 shrinks to the flags, or is closed.
* **Crates:** pathlamp-tui. **Split roles:** part 1 no; part 2 yes (the main loop's turn). **Model:** opus for both (cross-cutting change).
* **Parallel:** nothing else in pathlamp-tui beside it. The test oracle `crates/pathlamp-tui/src/window_tests/oracle/view.rs` stays as it is.
