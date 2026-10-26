# Heading finder

As a reader
I want to jump to a heading in the current document by typing part of
its text
so that I can reach a section of a long document without opening the
table of contents pane first.

## Refinement

* `prompt.open kind=headings` reuses exactly the prompt and
  candidate-list machinery `file-finder-ui` builds in this same
  milestone — typing, the ranked and highlighted candidate list,
  up/down selection — with `search.headings` (`search/milestone-3`,
  already catalogued) in place of `search.files`.
* `search.headings` matches over the current document's outline
  (`doc.outline`), not the project tree, so this finder needs no
  project walk and no job: it can answer from a single document's
  already-parsed headings.
* `prompt.accept` calls `view.goto target=heading` at the selected
  heading's location (a jump within the current document, pushing
  history like any other jump, `tui/milestone-1`'s `motions` story) —
  it does not open a different document.
* With no document open, or a document with no headings, the prompt
  still opens but shows an empty candidate list rather than refusing
  to open — consistent with the file finder's own empty-list handling.
* Out of scope: matching across every open document, or every document
  in the project — `search.headings`' own scope is the current
  document only (`search/milestone-3`).

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.** Everything file-finder-ui builds:
  `prompt/finder.rs`, the list in `PromptLine`, `prompt.edit
  action=select`, the `pick` context, the drawing. `search.headings
  pattern=` (search 3, heading-finder) answers `{headings: [{level,
  slug, text, location {path, pos}, kind?, score, positions}],
  complete}` for the current document, every heading in document
  order for the empty pattern, an empty list for a document with no
  outline and for no document, and `complete: false` for a `source`
  document whose definitions are still being extracted, after which
  `sym.upgraded` is published (the contents pane reloads on it,
  `toc.rs::refresh`). `nav.goto path= line=` is a jump within the
  current document too (a history entry). The story's "codeless-core
  (prompt.open extended)" is stale, as in file-finder-ui.
* **What the story got wrong.** `view.goto target=heading` steps by
  direction and pushes no history (it is a client motion); the jump
  is `nav.goto` with the current document's path and the heading's
  line (question 13), which pushes history and which the view follows.
* **What changes.** `PromptKind::Headings` in `prompt/finder.rs`:
  opening dispatches `search.headings pattern=""` and lists every
  heading, the text drawn as `search.headings` gives it (no indent by
  level: the positions index the text; the level may be shown as a
  dimmed `##` prefix before the text, which keeps the positions
  aligned), the heading the reading position is under selected first
  when the pattern is empty (as the contents pane selects it), else
  the first match; each edit asks again; `complete: false` listens for
  `sym.upgraded` once and asks again. Accept: `nav.goto path=<current>
  line=<heading line>`; a `kind` is not needed. Abort: as the file
  finder. Keys (question 10): vi and emacs `g t`, less `esc t` →
  `prompt.open kind=headings`; label "find heading". No preview while
  moving the selection (the document does not move until accept);
  that is a possible later story, not this one.
* **Files touched:** `crates/codeless-tui/src/prompt/finder.rs`,
  `prompt.rs` (the kind in `PromptKind`, the lead), `toc.rs` or
  `finder.rs` (the `sym.upgraded` re-ask), `profiles/{vi,emacs,less,labels}.toml`,
  `docs/configuration.md` (the key), tests
  `crates/codeless-tui/tests/heading_finder.rs`.
* **Split roles:** none.
* **Points:** 3, unchanged.
* **Model:** sonnet.

## Acceptance criteria

- [x] On the virtual client viewing a markdown fixture whose headings
      include `Design stances` and `Milestones`, `prompt.open
      kind=headings` lists every heading above the prompt row;
      `prompt.edit action=insert text=stances` leaves `Design stances`
      first with the matched cells in the highlight style, as
      `search.headings` reports the positions (insta snapshot).
- [x] `prompt.accept` with `Design stances` selected makes its line
      the cursor line (`view.info`), `nav.history` is one entry longer,
      and `nav.back` returns to the line the finder was opened from.
- [x] On a plain-text document, and on a `source` document whose
      definitions are not extracted yet, the finder opens with an
      empty list and no error; for the `source` document, once
      `sym.upgraded` is collected the list holds its definitions
      without a key being pressed.
- [x] `prompt.abort` leaves `view.info` (top line, cursor) as it was
      before the finder opened, also after the selection was moved.
- [x] `keys.feed keys="g t"` (vi) dispatches `prompt.open
      kind=headings`; `keys.lint` passes with the new label.

## Execution notes

* **Crates:** codeless-tui (the headings kind of the finder, the key).
* **Commands:** `prompt.open` (`kind=headings`); calls
  `search.headings` and `nav.goto`; no new command.
* **Depends on:** file-finder-ui; search/milestone-3
  (heading-finder).
* **Model:** sonnet.

## As built

* `PromptKind::Headings` (lead `#`, own history ring) in
  `prompt/finder.rs`: `open` asks `search.headings pattern=""` and
  selects the heading the reading position is under (the last at or
  before the cursor's source line, else the first); `sync` asks again on
  every edit and selects the first match, or the heading under the
  reading position again when the line is empty. `accept` is `nav.goto
  path= line=` with the heading's own location; an empty list refuses
  with 1002 `prompt.no_match` ("no heading matches"), the prompt staying
  open. Abort and the `pick` context are the file finder's
  (`PromptKind::is_finder`, `keeps_origin`).
* `sym.upgraded` has its own subscription in the finder (`Upgrades`);
  an open heading finder asks again on it, the selection staying on its
  row. No `complete` flag is kept: the question is cheap.
* The level is not drawn (the positions index the text).
* `draw_list` scrolls a list longer than its rows to keep the selected
  row in the middle, as the contents pane does. It was needed because a
  document's headings are all listed, not at most the rows. (The file
  finder's question asks for `rows(height)` matches while the drawing
  has `rows(height - 1)` rows, one fewer at some heights; the scrolling
  keeps its selection visible too.)
* Keys: `g t` (vi, emacs), `esc t` (less), label "find heading";
  `docs/configuration.md`. The test `the_heading_kind_is_not_open_yet`
  of `command_prompt.rs` is gone: every kind is open.
* Tests: `tests/heading_finder.rs`, at 60x15 so that the list has 4
  rows. The source-document test cannot hold the extraction back, so it
  waits for the list to fill without a key; it does not prove that the
  `sym.upgraded` path ran when the job was quicker than the first
  question.
