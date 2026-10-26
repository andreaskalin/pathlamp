# File finder

As a keyboard user
I want to open a file by typing a few characters of its name
so that I can jump to `docs/architecture.md` by typing `arch` instead
of navigating the directory tree.

## Refinement

* `prompt.open kind=files` reuses the command prompt's
  machinery from `tui/milestone-4` (`prompt.edit` for typing,
  `prompt.accept`/`prompt.abort` for opening or cancelling) rather than
  a new overlay; this story adds a candidate list rendered beneath the
  prompt and up/down movement within it.
* Each `prompt.edit` while this prompt is open calls `search.files
  pattern=<current text>` (`search/milestone-3`, already catalogued,
  "incremental; as a job over the walked list") and replaces the
  candidate list with the result, ordered by score, best first.
* Matched characters are highlighted in each candidate using the match
  positions `search.files` returns, so the reader can see why a result
  scored where it did, the same courtesy fzf and Vimium give
  (`research/web-and-navigator-ux.md`, B2, B5).
* Up/down (or the equivalent `prompt.edit` motion actions bound to a
  "move selection" variant) move a selection cursor within the
  candidate list without touching the typed text; `prompt.accept` opens
  the selected candidate — `doc.open` at that path — rather than
  whatever was literally typed.
* An empty candidate list on `prompt.accept` is a no-op that keeps the
  prompt open, not an error — there is nothing to open yet.
* Out of scope: the walking, scoring and result cap themselves
  (`search/milestone-3`'s `fuzzy-matcher` and `file-finder` stories);
  this story is the prompt and the list only.

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * The prompt lives in the client, not in core: `crates/codeless-tui/src/prompt.rs`
    holds `PromptKind`, `PromptState` (the line with `tui-input`, one
    history ring per kind, `origin` for `prompt.abort`, `candidates`
    for `tab`, `applied` for the key context), `prompt.open`,
    `prompt.edit` (`Action`), `prompt.accept`, `prompt.abort`,
    `mirror` (hands `ViewState.prompt: PromptLine` what to draw),
    `apply`/`release` (the `prompt` context on the key stack) and
    `draw` (the prompt row, the message above it, the candidates above
    that in columns, `candidate_rows`, four rows at most). The
    `files` and `headings` values of `kind` are parsed and answer 1004
    `prompt.kind_unsupported`. The story's "codeless-core (prompt.open
    extended)" is stale: nothing of this is in core.
  * `search.files pattern= path? refresh= limit=` (search 3,
    file-finder): `matches[] {path, score, positions}` ranked, `root`,
    `files`, `complete`, and `job` with `state` while the walk runs;
    `positions` are character indices into `path`.
  * Re-asking when a job's events arrive: `indexing.rs::reask` and
    `listen` (`subscribe_in_process("sym.*")`); the loop turns when a
    collected progress wakes it (`jobs/mod.rs::wake`), and
    `front_end.rs::dispatched` runs every module's `refresh`.
  * `status::clean` replaces control and bidi characters one for one,
    so a position into the original text is a position into the
    cleaned one. Snapshot tests: `insta::assert_snapshot!` in
    `crates/codeless-tui/tests/` (`hints.rs`, `history_pane.rs`).
  * `nav.goto path= line=` opens the file if it is not open and jumps,
    a history entry (`commands/nav.rs`); `doc.open` is not a jump.
* **What changes.**
  * `PromptKind::Files` in a new `prompt/finder.rs` (the headings kind
    joins it in the next story). `prompt.open kind=files` records the
    origin as the command prompt does, dispatches `search.files
    pattern="" refresh=true limit=<rows>` (a fresh list each time the
    finder opens; `rows` is the list's height, below), keeps the
    answer's `matches` and `root`, selects the first, and if `complete`
    is false remembers the `job` and listens for its `search.progressed`
    and `search.finished` (a subscription to `search.*` once, as
    `results.rs` of results-view has one: share it); on each such
    event the finder asks again with the current line. Every
    `prompt.edit` that changes the line asks `search.files pattern=<line>
    limit=<rows>` (no `refresh`) and selects the first again. The
    message slot shows `walking: N files` while `complete` is false.
  * **Selection** (question 11): `prompt.edit action=select
    direction=next|prev` moves the selection, clamped at the ends, and
    is an error 1002 `prompt.no_list` in a prompt without a list. A
    new key context `pick`, pushed above `prompt` while a `files` or
    `headings` prompt is open (`apply`/`release` extended; the stack is
    `... prompt pick`), falling through to `prompt`, binds `up`/`down`
    and the aliases `ctrl-p`/`ctrl-n` to it in all three profiles;
    `tab` keeps completing nothing useful here and is left to
    `prompt`'s row (no harm: `prompt.complete` of a path finds no
    command). The context joins `codeless_keymap::Context::ALL` and
    `name`/`fallback`, the profiles, `docs/configuration.md`'s list of
    contexts (the architecture's list is the orchestrator's).
  * **Drawing**: `PromptLine` gains `list: Vec<Candidate {text,
    positions}>` and `selected`; `draw` shows the list above the
    prompt row (and above the message), one candidate per row, the
    selected row in the reversed style of the status row, the matched
    characters in the style the search highlight uses
    (`search_marks.rs`'s class), the text through `clean` and cut on
    the right with the ellipsis when too wide. `rows` is a third of the
    screen's rows, at least 1, at most 10; the list shows the first
    `rows` matches, so `limit=rows`.
  * **Accept** (question 13): `nav.goto path=<root>/<path>` of the
    selected match: a jump, history pushed, the view follows; the
    prompt closes and its origin is dropped. With an empty list the
    prompt stays open and the message says `no file matches`; nothing
    else happens. **Abort**: closes and puts back the origin as the
    command prompt does (nothing has moved, so this is the same view).
  * **Keys** (question 10): vi and emacs `g f`, less `esc f` →
    `prompt.open kind=files`; labels (`search` group: "find file",
    "select next", "select previous").
* **Files touched:** `crates/codeless-tui/src/prompt.rs` (the kind,
  `select`, `PromptLine`, `draw`, `apply`/`release`),
  `prompt/finder.rs` (new), `results.rs` (the shared `search.*`
  subscription) or a `finder` listener of its own, `front_end.rs`
  (the refresh), `crates/codeless-keymap/src/context.rs` (`pick`),
  `profiles/{vi,emacs,less,labels}.toml`, `docs/configuration.md`
  (the context, the keys), tests `crates/codeless-tui/tests/file_finder.rs`
  with an insta snapshot of the list, `crates/codeless-keymap` tests
  of the new context.
* **Split roles:** none.
* **Points 5 → 6**: the key context and the `select` action are new to
  the story.
* **Model:** sonnet.

## Acceptance criteria

- [x] On the virtual client viewing a file of a throwaway project
      (`docs/architecture.md`, `docs/command-api.md`, `src/main.rs`),
      `prompt.open kind=files` dispatches `search.files` with
      `refresh=true` (seen on the bus as a job start, or through a
      `job.list` that shows the walk) and, once its `search.finished`
      is collected, `view.render` lists the three files above the
      prompt row with the first selected; `prompt.edit action=insert
      text=arch` narrows the list to `docs/architecture.md` first,
      ranked as `search.files` ranks.
- [x] The rendered row of `docs/architecture.md` for `arch` has the
      matched cells (`a`, `r`, `c`, `h` of `architecture`) in the
      highlight style and no others, and the selected row reversed:
      an insta snapshot of the styled rows; a path with a control
      character shows U+FFFD in its place with the positions still
      aligned.
- [x] `prompt.edit action=select direction=next` then `prompt.accept`
      makes the second-ranked file current (`doc.info`), a history
      entry pushed (`nav.history` one longer), and closes the prompt;
      `select` at the last row stays there; `select` in the command
      prompt is 1002 `prompt.no_list`.
- [x] `prompt.abort` leaves `doc.info` and `view.info` as before the
      finder opened; `prompt.accept` with a line that matches nothing
      leaves the prompt open, the message `no file matches`, and
      `doc.info` unchanged.
- [x] While the walk is not complete the list grows without a key
      being pressed: after each `search.progressed` of the finder's job
      is collected, `view.render` lists more files, and the message
      says `walking: N files`.
- [x] `keys.feed keys="g f"` (vi) dispatches `prompt.open kind=files`;
      with the finder open, `keys.feed keys=down` dispatches
      `prompt.edit action=select direction=next` and `keys.feed
      keys=up` with the command prompt open still dispatches
      `prompt.edit action=history direction=back`; `keys.lint` passes.

## Execution notes

* **Crates:** codeless-tui (the finder prompt, the list, the keys),
  codeless-keymap (the `pick` context).
* **Commands:** `prompt.open` (`kind=files`), `prompt.edit`
  (`action=select`); calls `search.files` and `nav.goto`; no new
  command.
* **Depends on:** tui/milestone-4 (command-prompt, line-editor),
  results-view (the `search.*` subscription); search/milestone-3
  (fuzzy-matcher, file-finder).
* **Model:** sonnet.

## As built

* `prompt/finder.rs` holds the finder: `Finder` (the list, root,
  selection, walk and scoring jobs), `open`, `sync` (every edit that
  changes the line asks `search.files` again), `select`, `accept` and
  `refresh`, which takes the finder's own `search.*` subscription (an
  `Events` slot, not shared with `results.rs`: each subscriber gets its
  own receiver) and asks again on the walk's `search.progressed` and
  `search.finished`. A list scored by a job (answer with no matches and
  a job that is not the walk) is kept until that job's `search.finished`
  brings its result. `PromptKind::Files` has its own history ring.
* `prompt.edit action=select direction=next|prev`: `next` and `prev`
  are aliases of `forward` and `back` of `direction`; 1002
  `prompt.no_list` in any prompt that is not a finder.
* `PromptLine` gained `list` and `selected`; `draw_list` draws the list
  above the message, first row on top, selected row in the `status`
  style, matched characters with the reverse attribute turned the other
  way round from their row's, text through `clean`, cut with the
  ellipsis. `rows(height)` is a third of the screen, 1 to 10.
* Key context `pick` (after `prompt` in `Context::ALL`, falls through to
  `prompt`), pushed by `apply` above `prompt` while a files prompt is
  open; `up`, `down`, `ctrl-p`, `ctrl-n` in the three profiles; `g f`
  (vi, emacs) and `esc f` (less); labels "find file", "select next",
  "select previous".
* `prompt.accept` with an empty list returns the error 1002
  `prompt.no_match` ("no file matches") rather than `Ok`: the prompt
  stays open either way, and an error is what keeps the message on the
  status line after a key (a success clears it).
* `prompt.abort` and `reanchor_origin` treat a files prompt like the
  command prompt: the origin recorded at open is put back.
* `Context::ALL` has 11 entries now: `tests/ask.rs` of codeless-keymap
  lists them and was updated.
