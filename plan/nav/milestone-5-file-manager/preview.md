# Preview of the entry under the cursor

As a reader
I want to see the start of the file under my cursor without opening
it
so that I can scan a directory the way Midnight Commander's preview
pane lets me, without losing my place in the listing.

## Refinement

* New command `dir.preview {}`, in the `dir` namespace, operating on
  the open `directory` document: model data for a client to draw, not
  rendered output — the parsed first screen of the entry under the
  cursor, per the milestone's design note.
* "First screen" means a bounded number of blocks are parsed, not the
  whole file — enough for a client to draw an initial view, cheaply,
  even for a very large file. The full document is only fully parsed
  if the entry is actually opened (`nav.follow`, `dir.enter`).
* Because parsing can exceed a frame, `dir.preview` returns a job at
  once (`{"job": "j..", "state": "running"}`, per
  `docs/command-api.md`'s Jobs section), with the parsed preview
  delivered by a `dir.preview_finished` event, following the
  past-tense event-naming convention already used for
  `search.finished`.
* Debounced: moving the cursor rapidly must not queue a preview job
  per keystroke; only the entry the cursor rests on after a short
  pause is parsed. The pause length is a config option, not a
  hard-coded value — no research source gives one.
* An entry classified as binary (`fs.classify`, milestone 3) produces
  a preview result reporting its classification instead of parsed
  blocks, reusing the shape `target-kinds` (milestone 2) already
  established for binary link targets, rather than inventing a second
  format for the same situation.
* Out of scope: rendering the preview on screen — a client concern.

## Acceptance criteria

- [ ] `dir.preview` with the cursor on a markdown file entry returns a
      job; the following `dir.preview_finished` event carries that
      file's first-screen blocks.
- [ ] `dir.preview` with the cursor on a binary file's entry returns a
      result reporting its classification instead of parsed blocks.
- [ ] Calling `dir.preview` for two different entries in quick
      succession results in only the later entry being parsed once
      the debounce interval has passed (observed by counting parse
      calls in a test double, not real elapsed time).
- [ ] The preview never contains more blocks than the configured
      first-screen limit, verified against a file much longer than
      that limit.
- [ ] `codeless ctl dir.preview --wait` returns the preview for the
      entry under the cursor, exercising the feature through the
      command line.

## Execution notes

* **Crates:** codeless-nav, codeless-fs, codeless-core.
* **Commands:** dir.preview.
* **Depends on:** directory-document, cursor-memory, classify
  (nav/milestone-3).
* **Model:** sonnet.
