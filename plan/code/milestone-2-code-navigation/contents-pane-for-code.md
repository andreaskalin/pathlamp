# The contents pane for code

As a reader
I want the contents pane to list a source file's definitions, and
`] ]` and `[ [` to step through them
so that I move through code the way I move through a markdown file:
glance at the structure, jump to a function, step to the next one.

## Refinement

* The pane already draws what `doc.outline` gives (`crates/
  codeless-tui/src/toc.rs`, `Toc::load`, called when the view follows
  the session to a new document in `view.rs`). With `source-outline`,
  a source document's `doc.outline` has entries with `level` 1, so the
  pane lists them flat, one name per row, selection following the
  cursor line as for headings. `kind` is not drawn: the names suffice,
  and the row is narrow. Collapsing has nothing to fold at level 1 and
  stays as it is.
* **Reloading on `sym.upgraded`.** The outline of a freshly opened
  source document is empty (`complete: false`) until its highlighting
  job finishes. The client subscribes to `sym.upgraded` in process, as
  `tokens.rs` subscribes to `doc.progressed`, wakes the loop the same
  way, and on an event whose `query.path` is the document shown calls
  `Toc::load` again and redraws. Nothing else is reloaded. While
  `complete` is false the pane shows no rows and no notice: a file's
  outline appears within the time its colours do.
* **The motion.** `view.goto target=heading` finds headings in the
  layout by their `heading.N` class (`motion.rs`, `heading_starts`); a
  source document has none. In a `source` document the motion steps
  the entries of the outline the client holds (`Toc`'s entries, their
  `location.pos.line`), `count` entries by `direction`; at the last
  one nothing happens, as for headings; with no entries, the same
  error as a markdown file with no headings. The markdown path is not
  touched. The `toc` context's `j`/`k`, which are this motion, then
  work in the pane for code too.
* No new key: `t`, `T`, `] ]`, `[ [`, `h`/`l`, `esc` in the pane are
  as they are in every profile. `pane.filter` and `pane.find` work on
  the names as they do on headings.
* Stability: a markdown document's pane, heading motion and snapshots
  are unchanged; the document area's painting of tokens is unchanged;
  the pane's width and frame are unchanged; a `text` document still
  has an empty pane.
* Terminal walkthrough, before the demo: `codeless
  crates/codeless-core/src/commands/doc.rs`; `t` opens the pane with
  the file's functions; `j` three times moves the document to the
  fourth; `esc`; `] ]` lands on the next definition's line, `[ [`
  back; `/` in the pane finds `outline`; then `codeless README.md`,
  and the pane shows headings as before.

## State 2026-10-12: built on its branch, not merged

Branch `contents-pane-for-code` (worktree `../codeless-wt/contents-pane`),
two commits on top of source-outline. Verified by the orchestrator:
`cargo xtask ci` passes, the red commit is red (1 of 1), the
implementer's stress run was 10 of 10 (the orchestrator's own was
still to run). **Not merged because four mutants survive**, each a
missing test or redundant code, to settle first:

* `motion.rs:320`, the guard `Some(line) == view.cursor_source_line()`
  replaced by false: with nowhere to go the cursor must stay on its
  row. It shows only on a continuation row of a wrapped definition
  line: a test at a narrow width with the cursor on the second row of
  the last definition, then `next`.
* `motion.rs:370`, `||` to `&&` in `outline_target`: nothing tests
  `view.goto target=block` in a source document (it must step blocks,
  not the outline).
* `toc.rs:225`, `&&` to `||` in `refresh`: the `shown.is_some()` half
  is redundant unless an event has no path; write the comparison so
  that there is one condition.
* `toc.rs:236`, `listen` replaced by nothing: no test needs the
  thread that wakes the loop on `sym.upgraded`. First find out whether
  it is needed at all: the job is collected on the main thread, and
  `refresh` runs in `dispatched` in that same turn. If nothing can
  show a difference, remove the thread; else a PTY test that opens a
  long file, presses `t` at once and waits for the pane to fill with
  no further key.

Rulings on what the implementer found (kept):

* With the cursor above the first definition nothing is selected in
  the pane, as with text above a markdown file's first heading; the
  first criterion's "the selection on the first" holds once the
  cursor is on it.
* Heading motion at the last entry, or with none, is no error today,
  in markdown either; the tests demand the same no-op in a source
  document. The criterion's "the same error" is wrong as written.
* The fixture has no name with `dis`; the filter test uses an inline
  source, the find test `ea`.
* The less profile binds no heading motion and no `toc` keys; vi and
  emacs have the key tests.
* A reload of the outline clears a filter typed in the pane.
* **No outline without colour**: story outline-without-colour.

Seen in the terminal by the implementer, for the demo: `] ]` and `j`
in the pane put the definition on the top row, as for headings;
methods are flat among functions, with several `new` and nothing
saying whose; a long name is cut at the pane's edge; on a 20 000-line
file the pane fills after about 8 s (debug build) and keys stay
responsive meanwhile; `prev` from a continuation row of a wrapped
definition goes to the definition before, not to its own start.

## Acceptance criteria

- [ ] On the virtual client, `doc.open` of the Rust fixture of
      `scope-symbols`, then `pane.open name=toc`, after the job (a
      test waits for `sym.upgraded`): `view.render` shows the fixture's
      definitions in the pane, one per row, in source order, the
      selection on the first; before the job finishes the pane is
      empty and the document area is drawn as before.
- [ ] `view.goto target=heading direction=next` in the fixture moves
      the cursor line to the second definition's line and the pane's
      selection with it; `count=2` more lands on the fourth; `prev`
      goes back; `next` at the last definition changes nothing and
      returns the same error as in a markdown file with one heading at
      the end.
- [ ] `keys.feed keys="] ]"` and `"[ ["` in the vi profile dispatch
      those commands in a source document (one test per profile for
      the key that maps to the command; emacs `]`/`[`).
- [ ] `pane.filter text=dis name=toc` narrows the rows to the
      definitions whose name contains `dis`; `pane.find` steps between
      them.
- [ ] Stability: every existing snapshot of the contents pane and of
      heading motion in markdown passes untouched; a `text` document's
      pane is empty; `view.render` of a source document with the pane
      closed is byte-for-byte what it was before this story.
- [ ] Property test: for any outline of generated entries with
      distinct lines, stepping `next` from the top `n` times then
      `prev` `n` times returns to the top, and never passes the last
      entry.

## Execution notes

* **Crates:** codeless-tui (`toc.rs`, `motion.rs`, `view.rs`, the
  subscription beside `tokens.rs`).
* **Commands:** view.goto target=heading (extended to source
  documents); none new.
* **Depends on:** source-outline.
* **Model:** sonnet.
