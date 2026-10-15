# Reload in the viewer

As a reader
I want the viewer to keep showing the section I was reading when the
file is rewritten under it, and to tell me that it reloaded
so that watching an agent rewrite a file costs me nothing.

Written 2026-10-15 when markdown 5 was adjusted against the code: the
milestone demo ("open a file, scroll to a section, let another process
rewrite the file with lines inserted above; the view stays on the same
section") had no story that proved it on the screen.

## Refinement

* Nearly everything is there once reload and re-anchor are merged:
  `doc.reload` replaces the document in place and raises the
  generation, re-anchor moves the current location's `pos` and
  `view.top_line` to the same text, and `view::follow`
  (`crates/codeless-tui/src/view.rs`) shows the current document at
  that line with that top line whenever the generation changed. The
  stores keyed by revision ask again by themselves: the highlighting
  job (`tokens.rs`), the implicit links (`implicit.rs`), the table of
  contents (`toc.rs`). This story is the end-to-end proof and the
  edges:
  1. *The demo test*, on the virtual client as
     `crates/codeless-tui/tests/implicit_links_viewer.rs` drives the
     loop: open a markdown file longer than the screen, `view.goto` to
     a heading in its middle, rewrite the file with twenty lines
     inserted above the heading, post the `doc.reload` the watcher
     would post (`Event::Command`), turn the loop, and `render_screen`
     shows the same heading at the same row with the new line number
     in the status line. The same with a `source` file and a line in
     its middle. The real watcher is tested in reload; here the event
     is posted, so the test never waits on the filesystem.
  2. *What `follow` keeps on a new revision of the same document.*
     Today `identity` is `(id, revision)`, so a reload is "another
     document" to `follow`: block modes, the selection, the column
     cursor and an open question are cleared. For a reload the
     document is the same: block modes (keyed by block id) are kept
     where the id still exists; the selection is cleared (its offsets
     are of the old revision); the column cursor, if on, is placed at
     the re-anchored `pos` and stays on; the hints end as at every
     layout; a question is kept. `follow` learns "same id, other
     revision".
  3. *The message.* The status line says `reloaded` after a reload
     (through `keys_ran`'s path or a `doc.reloaded` subscription as
     `implicit.rs` subscribes to `doc.finished`), and names the stage
     when the place was found by heading or by line (`reloaded; place
     found by heading`), so a reader knows the cursor may have moved.
     The watcher's reload of a file that is gone returns `1001` to
     nobody (`reply: None`): the viewer subscribes to nothing for it,
     and the document simply stays; when the file comes back it
     reloads. No message for that (it would flash on every atomic
     save that the debounce did not cover).
  4. *The prompt.* A reload while the prompt is open or a search is
     live does not close them: the search matches of the old revision
     are gone (`Open::highlights` checks the revision); `search.next`
     searches the new text from the re-anchored cursor.
* No key, no command, no option.

## Acceptance criteria

- [x] On the virtual client, a markdown file longer than the screen
      scrolled to a heading in its middle, after a rewrite that inserts
      lines above the heading and a posted `doc.reload`: the next frame
      shows the same heading at the same row, `view.info` reports the
      new top line, and `nav.history` is unchanged in length.
- [x] The same with a `source` file and the cursor on a line in its
      middle: the frame shows the same line's text, with its new line
      number in the gutter.
- [x] After a reload, a code block's `BlockMode` set with `view.wrap`
      is kept when the block's id still exists; the selection is
      cleared; a column cursor that was on is on at the re-anchored
      position.
- [x] The status line shows `reloaded` after a reload, and names the
      stage when the place was found by heading or by line.
- [x] A reload while the prompt is open leaves the prompt open with
      its text, and `search.next` afterwards finds the next match in
      the new text.

## Execution notes

* **Crates:** codeless-tui (`view.rs`: `follow` on the same id at
  another revision; `front_end.rs` or a new `reload.rs`: the message),
  tests in `crates/codeless-tui/tests/reload_viewer.rs`.
* **Commands:** none.
* **Depends on:** reload, re-anchor.
* **Model:** sonnet.
* **Points:** 2.
* **Split roles:** no. The front end reacts in `dispatched`; the main
  loop is not changed.

## As built

* `view::follow`: a document with the same id at another revision is a
  reload, not another document. Block modes stay for the block ids the
  new text still has (ids are index paths, so a block inserted above a
  code block moves its id, and the mode stays with the id); the
  selection ends; the column cursor stays on and is placed again at the
  re-anchored `pos`; a question stays; the hints end as at every layout.
* `crates/codeless-tui/src/reload.rs`: subscribes to `doc.reloaded`
  (in `Viewing::open`, as `implicit` does) and `refresh`, called in
  `dispatched`, sets the status message for a reload of the current
  document: `reloaded`, or `reloaded; place found by heading` /
  `by line`. A failed reload (file gone) publishes nothing and says
  nothing. The loop is not changed.
* The stage is not exposed by the session (`re_anchor_location` drops
  it; the location keeps only the anchor of the place in the old text).
  The client reads it off the new text: the anchor's snippet on the
  place's line (or the nearest non-blank line above when it is blank)
  means found by text; else the place on the line of the heading with
  the anchor's slug (`doc.outline`, markdown only) means heading; else
  line. It is an inference: a snippet that occurs on the landing line by
  chance after a line-number fallback reads as found by text.
* Tests: `crates/codeless-tui/tests/reload_viewer.rs` (ten, on the
  virtual client, the event posted with no reply, the frame read
  without turning further) and four unit tests in `reload.rs`.
* Gaps found, not fixed (they are in codeless-core, out of this
  story): `Open::reload` does not re-anchor a live search. With the
  search prompt open across a reload, `prompt.abort` puts the cursor on
  the line the search began at in the old text, and `prompt.accept`
  goes to the match line of the old text. The prompt itself stays open
  with its text, which is what the criterion asks, and `search.next`
  after the prompt is closed searches the new text. The command prompt's
  `prompt.abort` (`Origin.position` in `prompt.rs`) restores the
  position recorded before the reload too.
* `docs/configuration.md` ("Files that change") says what the viewer
  does.

Verified by the orchestrator (2026-10-15): red check, `cargo xtask
ci`, `reload_viewer` 20 of 20 pinned to one CPU beside a busy loop,
mutants 27, none missed. The tests replace the watcher's poster (a test
correction after red), so one rewrite is one reload. Open for Andreas:
whether core should report the stage that found the place, which the
status line now infers; and a live search across a reload.

