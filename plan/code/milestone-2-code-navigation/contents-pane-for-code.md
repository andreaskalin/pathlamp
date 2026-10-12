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
