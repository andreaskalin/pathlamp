# Results view

As a reviewer of agent-written code
I want project search results on screen as they are found, and to
step from one match straight to the next without going back to the
list
so that I can read every place a name or a pattern appears without
losing my place.

## Refinement

* Starting `search.tree` (`search/milestone-2`) makes its `results`
  document the client's current document, the same way `dir.open`
  makes a directory current — `search/milestone-2` does not state this
  itself, so this story states it explicitly.
* The client subscribes to `search.progressed` and `search.finished`
  for the running job's id and triggers a redraw on each event, so
  matches appear as they stream in rather than only once the search
  finishes. A result cap being reached (`search/milestone-2`'s
  `search-budget` story) shows as a message, not a silent truncation.
* "Open one" is the same link-follow already built in
  `tui/milestone-2`: the reader moves focus to a match link and
  follows it, which pushes history, so `nav.back` returns to the
  results document at the same scroll position it had.
* "Step to the next result" is `view.goto target=result
  direction=next|prev`, answered from the client's own bookkeeping of
  the active results document and the index last followed — not by
  re-displaying the list — then calling `nav.follow` on the next
  match's link id, exactly as an ordinary follow would.
* `view.goto target=result` with no active results document (nothing
  searched yet, or the results document was closed) returns error
  1002, matching every other `view.goto` target's behaviour on an
  impossible motion.
* Out of scope: the search scopes and options themselves
  (`search/milestone-2`) and the fuzzy finders (this milestone's other
  two stories, which use the prompt, not this document view).

## Adjusted (2026-10-19, against the code)

* **What exists and is reused.**
  * The results document is current from the moment `search.tree`
    returns its handle (tree-search), and grows in place: `Open::reload`
    one revision per batch, the generation raised, `view::follow`
    laying it out again in the loop's turn, the cursor kept. Following
    a match is `view.goto target=link` then `view.follow`
    (`codeless-tui/src/link.rs`), which reports the view with
    `nav.update` and calls `nav.follow`, so `nav.back` returns to the
    list at the same place. The first three bullets of the refinement
    are built; the "feeding events" criteria are stale: a test runs a
    real search on a throwaway tree.
  * The one `results` document has the id `results:search.tree`
    (P60), and `doc.blocks path=` takes it (results-document as built);
    `doc.links path=` on an open document should answer from the
    session as `doc.outline path=` does (`commands/doc.rs::Asked`): the
    implementer verifies, and if it reads the disk, makes it answer the
    open `results` document (a small change in `doc.rs`, same code
    path). A match line's link target is `<absolute path>:<line>:<col>`
    with `%` as `%25`; a file line's is the path alone.
  * `view.goto` targets are `motion.rs::Target`; `link` (tui 2) is
    the model of a client-side target, with its own module.
  * In-process events: `indexing.rs::listen`/`refresh`/`reask`
    (`subscribe_in_process("sym.*")` once, a refresh in every turn)
    is the pattern; `search.progressed` carries `{job, progress
    {files, matches, batch}}`, `search.finished` the job's `Status`
    with `command`, `state` and `result` (`capped`, `matches`, `files`
    once search-budget lands).
  * The prompt: `prompt.rs` (`PromptKind`, `PromptState` with one
    history ring per kind, `mirror`, `refused`, `close`) and
    `prompt/search.rs` (the kinds that are not the command line).
    `prompt.accept` of the command prompt shows a failure on the status
    line and keeps the prompt open: the project prompt does the same
    for -32602 `search.invalid_pattern`.
* **What changes.**
  * **A prompt that starts a project search** (question 9):
    `prompt.open kind=project`, lead `*`, in `prompt/search.rs` beside
    `find` and `filter`; it records nothing to put back, since nothing
    moves until the line is accepted. `prompt.accept` runs
    `search.tree pattern=<line>` with no other parameter (so `subtree`
    of the current document's project, or of the project the last
    search searched when its results are current); the handle is
    returned; a refused pattern stays on the status line with the
    prompt open; an empty line closes the prompt. The line joins the
    kind's own ring (`projects`), recalled with `up`/`down` as the
    other prompts recall theirs. `prompt.abort` closes it.
    `search.history`'s per-project list is not consulted here (the
    ring is the client's, as search-history noted); a recall from it
    is backlog.
  * **The status line** (question 12): a new `codeless-tui/src/results.rs`
    subscribes once to `search.*` in-process (as `indexing::listen`),
    and its `refresh`, called from `front_end.rs::dispatched` beside
    the others, turns the last event of a `search.tree` job into the
    message: `searching: 12 files, 40 matches` while it runs, then
    `40 matches in 12 files`, `capped at 5000 matches` when
    `result.capped`, `search cancelled`. The message gives way to any
    later one as messages do.
  * **The step** `view.goto target=result direction=next|prev
    count=1` (new `Target::Result` in `motion.rs`, answered by
    `results.rs`): the client keeps the target of the match last
    followed (`view.follow` records it when the current document is
    `results:search.tree` and the focused link's target has a line;
    the step records its own). The step reads the match links of
    `results:search.tree` (those whose target ends in `:line:col`, in
    document order), finds the recorded target among them, takes the
    one `count` further on or back (`next` with nothing recorded is
    the first match, `prev` the last), and calls `nav.goto` with the
    path (`%25` made `%` again), `line` and `col`: a jump, history
    pushed, the matched file current, the results document never
    current in between. Beyond the last (or first) match, and with no
    results document open, it is 1002 `view.no_result` with a message
    that says which. A new search replaces the document and its
    links; a recorded target that is no longer among them is treated
    as nothing recorded.
  * **Keys** (question 10): vi and emacs `g /` → `prompt.open
    kind=project`, `g n` / `g p` → `view.goto target=result
    direction=next|prev`; less `esc /`, `esc n` / `esc p`; labels in
    `profiles/labels.toml` (`search` group: "search project", "next
    result", "previous result"); `docs/configuration.md` names the new
    keys where it describes the profiles, if it does.
  * **The cap** needs no drawing: the document ends with the notice
    line (results-document); the status message says `capped`.
* **Files touched:** `crates/codeless-tui/src/results.rs` (new),
  `motion.rs` (`Target::Result`), `link.rs` (recording the followed
  match), `prompt.rs` and `prompt/search.rs` (`kind=project`, the
  ring), `front_end.rs` (`results::listen`, `results::refresh`),
  `lib.rs` (the module), `crates/codeless-keymap/profiles/{vi,emacs,less,labels}.toml`,
  `docs/configuration.md`, tests `crates/codeless-tui/tests/results_view.rs`
  and `project_prompt.rs` (a throwaway tree with three files matching
  `fn main`, as `search_tree_document.rs` makes one; waits on bus
  events, never on time).
* **Split roles:** none (no sanitising, no source mapping, no main
  loop; the subscription follows `indexing.rs`).
* **Points 5 → 7**: the prompt kind and the status line are new to the
  story; the step is as planned; the streaming is already built.
* **Model:** opus (four modules of the client, events and the prompt
  in one story).

## Acceptance criteria

- [x] `prompt.open kind=project`, `prompt.edit action=insert text="fn
      main"`, `prompt.accept` on the virtual client starts a
      `search.tree` job (its handle is `prompt.accept`'s result;
      `job.list` shows it), `doc.info` reports `results:search.tree`
      current at once, and after the job's `search.finished` is
      collected `view.render` shows the three matches under their two
      file lines; `prompt.accept` of an empty line closes the prompt
      and starts nothing; a `search.tree` refusal (made to happen in
      the test by a `path` that does not exist, through the command)
      leaves the prompt open with the message on the status line.
- [x] While the job runs the status line says `searching: N files, M
      matches` after a `search.progressed` is collected; after
      `search.finished` it says `3 matches in 2 files`; a search whose
      `result.capped` is true says `capped at N matches`; a cancelled
      one `search cancelled` (tested with the loop's turn after each
      event, as `reask_after_indexing.rs` waits).
- [x] `view.goto target=link direction=next` to the first match line
      and `view.follow` make the matched file current at its line and
      column; `nav.back` returns to `results:search.tree` with the top
      line and cursor it had.
- [x] After following the first of three matches, `view.goto
      target=result direction=next` makes the second match's file
      current at its line and column (`doc.info`, `view.info`), with
      `doc.info` never reporting the results document in between (a
      bus subscriber sees no `doc.opened`/`nav.*` event of it, and the
      history gains exactly one entry); `direction=prev` goes back to
      the first; `count=2` skips one; `next` at the last match is 1002
      `view.no_result`.
- [x] `view.goto target=result direction=next` with no project search
      run is 1002 `view.no_result`; with the results document open but
      no match followed it goes to the first match.
- [x] `keys.feed keys="g /"` (vi) dispatches `prompt.open
      kind=project`; `keys.feed keys="g n"` dispatches `view.goto
      target=result direction=next`; `keys.lint` passes with the new
      labels, for all three profiles.

## As built (2026-10-26)

* **The prompt.** `prompt.open kind=project` (lead `*`) in
  `prompt/search.rs`; `prompt.accept` runs `search.tree pattern=<line>`
  and keeps the `prompt.accept` row's empty result: the handle is not
  returned (the row says `—`; the job is in `job.list`, as the test
  checks). P75 settled it: `prompt.accept` of a project prompt answers
  `{job}`, the handle `job.list` shows, and the first criterion is
  met. A refused search cannot be made from the prompt's line
  alone (the pattern is plain text and the root is never checked
  without `path`), so the refusal is tested on a registry with a
  stand-in `search.tree` that refuses with 1001
  `search.root_not_found`.
* **The status line.** `results.rs` subscribes to `search.*` when it is
  registered (from `motion::register`), not in `Viewing::open`, so no
  search is missed and no `listen` is needed: the job wakes the loop
  for its own events. A project search's progress is told from a file
  name search's by its `matches`. Counts of one are singular (`1 match
  in 1 file`); a failed search says `search failed: <message>`. The
  `searching` and `cancelled` messages are tested with events
  published on the bus followed by a turn: a real search of three
  files cannot be caught running.
* **The step.** `view.goto target=result` answers with `nav.goto`'s
  location (the view lays out the file only in the loop's next turn),
  where the other targets answer `{top, line}`. `doc.links path=`
  answers an open `results` document from the session (`doc.rs`). No
  `nav.*` event exists on the bus today, so "no event of the list" is
  checked with the history: one entry gained, right after the first
  match's file.
* **Keys.** As question 10. The vi key sheet now has 51 entries
  against a budget of 48 (`help/sheet.rs`), so its last group,
  Session, is cut from the first screen: eleven help tests fail (one
  in `codeless/tests/run.rs`, six in `codeless-core/tests/help.rs`,
  four in `codeless-tui/tests/help.rs`, among them the 80x24 and 80x26
  fits and the 80x24 drawing). Raising the budget to 51 does not make
  the sheet fit those screens again. Left for Andreas.

## Execution notes

* **Crates:** codeless-tui (the prompt kind, the status line, the
  step, the keys); codeless-core only if `doc.links path=` must learn
  the open results document.
* **Commands:** `prompt.open` (`kind=project`), `view.goto`
  (`target=result`); no new command.
* **Depends on:** tui/milestone-1 (document-view), tui/milestone-2
  (link-focus, back-and-forward), tui/milestone-4 (command-prompt);
  search/milestone-2 (tree-search, results-document, search-budget).
* **Model:** opus.
