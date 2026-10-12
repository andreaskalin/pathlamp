# Outline of a source file

As a reader
I want the functions, types and other definitions of a source file
listed as its outline, through the same command that lists a markdown
file's headings
so that the contents pane and scripts see an outline whatever kind of
file is open, and the viewer pays for it once, in the highlighting it
already does.

## Refinement

* **Rewritten 2026-10-12 (P50).** The first version parsed the file
  with a tree-sitter grammar inside the command. Now the symbols come
  from the scope tier (`scope-symbols`), and in a session from the
  highlighting job, so that no command blocks the main loop for the
  extraction.
* **The job carries the symbols.** `highlight_chunks` in
  `crates/codeless-core/src/highlight.rs` collects each chunk's
  symbols as it collects its tokens; the chunks arrive in viewport
  order, so the worker gathers them and sorts by position at the end.
  The job's result gains `symbols` (definitions and references, as
  `Location`s in the document's path). `doc.progressed` is unchanged:
  the same fields, the same tokens, so `codeless render --color` and
  the viewer's painting do not notice.
* **The main loop stores them.** A worker never touches the session,
  so the symbols reach it where the main loop collects the job's
  outcome (`Jobs::collect`): the job gains a completion hook, run on
  the main thread with the result, which the highlighting module uses
  to put the symbols into a store keyed by path and revision (a new
  state slot, or part of `Open`'s per-document state) and to publish
  `sym.upgraded` with `command: "sym.outline"`, `query: {path}` and
  the full `sym.outline` result. A cancelled job (the document closed
  or highlighted again) stores nothing; a new revision empties the
  entry, so `complete` is false again until the new job finishes.
* **`sym.outline path?`** (`docs/command-signatures.md`): for an open
  document, the store: `symbols` (definitions only, in source order),
  `source` (`scopes`, or `none` for a language without a rule file),
  `complete`. For a path that is not open: read, parse with
  `codeless_source::parse` (the long-line threshold as `doc.parse`),
  detect the language, run the highlighter with rules over the whole
  file in the calling thread, `complete: true`. This is the `codeless
  run` path. `sym.outline` is layer 1 with a twist: an open document
  is answered from the session, so the viewer never parses twice.
* **`doc.outline`** on a `source` document gives the same definitions
  as headings: `level` the symbol's level (1 throughout here), `slug`
  the name made unique within the document as heading slugs are
  (`name`, `name-1`, …), `text` the name, `location`, and `kind`;
  plus `complete`. For a markdown document the result is as before,
  with `complete: true`. `doc.outline` with no `path` on a `source`
  document no longer parses the current document as markdown
  (`markdown_of`): that was a markdown-only shortcut.
* A `source` document with no language, or one without a rule file,
  has `symbols: []`, `source: none`, `complete: true` as soon as the
  job finishes (which is at once for a language the highlighter does
  not know). Guarded lines yield no symbols.
* The cost is recorded in "As built": the highlighting job's total on
  the 20 000-line fixture of `source-highlighting` with and without
  the extraction, and `sym.outline path=` on a 2 000-line Rust file,
  release build.
* Out of scope: the pane and the motion (`contents-pane-for-code`),
  user rule files, references beyond storing them (`find-references`
  reads them), nesting.

## Adjusted 2026-10-12 (orchestrator, against the code as built)

* **There is no `doc.reload`.** A file document never gets a new
  revision today (reloading is markdown 5, live documents); only a
  directory document does (`Open::replace_directory`). The third
  criterion's first half reads: the store answers only for the
  revision it was filled for (a test on the store with an entry of
  another revision gives `complete: false` and nothing), and an entry
  is dropped when its document is closed. No reload command is added
  here. The second half (closing while the job runs) stands.
* scope-symbols as built: `SyntectHighlighter::new()` has no rules;
  the session's highlighter becomes `.with_rules(shipped_rules())`.
  `Checkpointed::highlight_lines` gives each line's symbols beside its
  spans. A rule file finds no constants and no path calls yet
  (`rule-neighbours`).
* Measured there: the rules cost about 3% of a highlighting pass
  (782 ms to 802 ms on 14 770 lines of Rust, release). Measure the
  job again here all the same.

## Rulings on the red tests (orchestrator, 2026-10-12)

The tests were written first by one agent (split roles); these are the
readings they fix, and those left to the implementer.

* An open `source` document's outline is `complete: false` until a
  highlighting job for it has been collected, also when no client has
  started one. `doc.open` starts none; the client does. A session
  nobody highlights in (`serve --headless` with only `ctl` clients)
  therefore never completes: a limit, recorded for the handoff.
* `path=` naming an open `source` document is answered from the
  session, for `doc.outline` as for `sym.outline`.
* A symbol's slug is its name as written (`Point`, not `point`), made
  unique with `-1`, `-2`.
* A finished highlighting job fills the store and publishes
  `sym.upgraded` wherever the job is collected, `job.status` included.
* `sym.upgraded`'s data is `{command, query: {path}, result}`.
* Left to the implementer, with these defaults: a `text` document's
  `doc.outline` is as it was (parsed as markdown); `sym.outline` of a
  markdown, directory, results or help document is `symbols: []`,
  `source: "none"`, `complete: true`; a cold `path=` keeps the path as
  given; an entry of `sym.outline` has no `role` (they are all
  definitions).
* The seam: `Session::hold_highlighting(hook)` (hidden from the
  documentation): every highlighting job's worker calls the hook once,
  on its own thread, before it highlights anything. The store's API is
  fixed by its unit tests in `crates/codeless-core/src/symbols.rs`.

## Acceptance criteria

- [x] `codeless run doc.outline path=fixture.rs` on the Rust fixture
      of `scope-symbols` returns its definitions as headings in source
      order, `level` 1, `kind` set, unique slugs, `location.pos` at
      each name, `complete: true`; `codeless run sym.outline
      path=fixture.rs` returns the same definitions as `Symbol`s with
      `source: "scopes"`. A test checks the two agree entry by entry.
- [x] In a session, right after `doc.open` of the fixture and before
      its highlighting job has finished (the job held by a test
      highlighter that waits), `doc.outline` returns `headings: []`
      and `complete: false`; after the job finishes, `sym.upgraded`
      was published once with `command: "sym.outline"`, the path and
      the full result, and `doc.outline` returns the definitions with
      `complete: true`.
- [x] `doc.reload` of the open fixture (a new revision) makes
      `complete` false until the new job finishes; closing the
      document while its job runs stores nothing and publishes no
      `sym.upgraded`.
- [x] `doc.outline` of a markdown fixture returns exactly what it
      returned before plus `complete: true` (the existing outline
      tests pass with that one addition); `doc.progressed` events of
      the highlighting job are unchanged (the existing render and
      viewer tests pass untouched).
- [x] A `.txt` fixture and a `source` document in a language without
      a rule file return `headings: []`, `complete: true`, and
      `sym.outline` says `source: "none"`; a guarded line holding a
      definition yields no symbol.
- [x] Property test: for any fixture and any viewport, the symbols the
      job stores equal those `sym.outline path=` extracts cold for the
      same file (chunk order does not matter).

## Execution notes

* **Crates:** codeless-core (`highlight.rs`, `jobs/`, `commands/doc.rs`,
  a new `commands/sym.rs`), codeless-highlight (as `scope-symbols`
  left it).
* **Commands:** sym.outline (new); doc.outline (gains `kind` entries
  and `complete` for `source` documents). Event `sym.upgraded` (new).
* **Depends on:** scope-symbols.
* **Model:** opus. Split roles: the main loop's job collection is
  touched (one agent writes the `red:` commits, the orchestrator
  checks them, a second implements).

## As built (2026-10-12)

* Split roles: the tests (26, in `symbols.rs`, `tests/source_outline
  .rs`, `source_outline_props.rs`, `crates/codeless/tests/run_outline
  .rs`) were written first by one agent and checked red; a second
  implemented without changing them. The orchestrator changed only the
  fixture's counts in them, after rule-neighbours added a constant and
  a path call to it.
* **The job's result carries the number of symbols, not the symbols**
  (the orchestrator's ruling, against the first refinement): with the
  list in the result, collecting a 20 000-line file's job took 17 to
  31 ms on the main thread and `job.finished` carried thousands of
  entries; with the count it is about 1 ms. The worker hands the typed
  symbols to a hook.
* `Jobs::when_done(number, hook)` (`jobs/mod.rs`): the hook runs on
  the main thread in `Jobs::apply`, wherever a job is collected
  (`job.status` too), only for a job that ends `done`, before its
  `finished` events. The store (`symbols.rs`, one revision's symbols
  per path) lives in the `Highlights` slot; an entry goes when its
  document is closed or a newer revision is stored.
* `commands/sym.rs`: `sym.outline`. `doc.outline` shares its `asked()`.
  The session's highlighter has the shipped rules.
  `Session::hold_highlighting` is the tests' seam.
* Rulings of the implementer, kept: `sym.upgraded` is published for
  every `source` document whose job is collected, also one with no
  rule file (empty, `source: "none"`); it comes before `job.finished`;
  an open document with nothing stored yet says the `source` it will
  have; slugs are made unique against every slug handed out
  (`run`, `run-1`, `run` gives `run`, `run-1`, `run-2`).
* **Limit:** nothing starts the job but a client that paints colour;
  story outline-without-colour.
* Measured (release): the job on 20 000 lines of Rust takes 1.15 to
  1.29 s with or without the rules; `sym.outline` of that open
  document 0.7 ms; `codeless run sym.outline path=` on 2 000 lines
  0.15 s.
* Stress 10 of 10. Mutants on the diff: 54; three survivors on one
  guard in `doc.outline` (a text file read as markdown), two killed by
  a test and one equivalent (a markdown document parsed again gives
  the same); two that loop. Tried by the orchestrator on real files
  through `codeless run`.

