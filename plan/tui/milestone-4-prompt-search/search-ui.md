# Search prompt

As a reader
I want the view to jump to the first match as I type a search
so that I can see whether I have found the right thing before I
commit to it.

## Refinement

* `prompt.open kind=search direction=forward|backward` opens the `/`
  or `?` prompt, reusing the same open/accept/abort machinery as the
  command prompt but starting a search session
  (`search.start`, `search/milestone-1`) instead of parsing a command
  line.
* Every `prompt.edit` while this prompt is open also calls
  `search.update pattern=<current text>`, which moves the view to the
  first match incrementally.
  Search session semantics — smart case, wrapping, an invalid pattern
  keeping the last valid one in effect — are `search/milestone-1`'s;
  this story only wires the prompt's text to `search.update`.
* `prompt.accept` calls `search.accept`, which keeps the new location
  as a jump (pushes history, per `nav`'s browser semantics).
  `prompt.abort` calls `search.abort`, which restores the location and
  view exactly as they were before the search started
  (`search/milestone-1`'s own guarantee, property-tested there).
* Matches in the current viewport are highlighted using
  `search.matches`, mapped from source ranges to screen cells through
  the layout position map — the same mapping selection will reuse in
  milestone 5.
* `n`/`N` (vi) and repeated `ctrl-s`/`ctrl-r` (emacs) call
  `search.next`/`search.prev` directly; they do not reopen the prompt,
  since the prompt is only open during pattern entry
  (`research/web-and-navigator-ux.md`, B4).
* Out of scope: the options (`mode`, `case`, `word`) — `search/
  milestone-1` owns the session's option handling; this story only
  needs a pattern string to flow from typing to `search.update`.

## Acceptance criteria

- [ ] `dispatch("prompt.open", {kind:"search", direction:"forward"})`
      then `prompt.edit action=insert text="markless"` one character
      at a time each triggers `search.update`, and `view.info`'s top
      line changes to bring the first match into view before the full
      pattern is typed, if an earlier prefix already matches.
- [ ] `keys.feed keys="/"`, typed characters, `keys.feed keys="enter"`
      leaves the document at the accepted match and pushes a history
      entry, verified via `nav.history`.
- [ ] `keys.feed keys="/"`, typed characters, `keys.feed keys="esc"`
      restores the exact pre-search location and view via `view.info`,
      matching `search.abort`'s own guarantee.
- [ ] `view.render` highlights every match in the visible range
      distinctly from unmatched text, checked against `search.matches`
      for that range, in an insta snapshot.
- [ ] `keys.feed keys="/"` with a pane focused dispatches
      `prompt.open kind=find`; with the document focused it dispatches
      `prompt.open kind=search direction=forward`. (Moved from tui 3's
      pane-filter; `f` likewise opens `prompt.open kind=filter` in a
      pane.)
- [ ] `keys.feed keys="n"` after a completed search calls `search.next`,
      observed as a changed cursor location without reopening the
      prompt (no `prompt.open` call recorded).

## Execution notes

* **Crates:** codeless-core (wiring `prompt.edit` to `search.update`),
  codeless-tui (match highlighting).
* **Commands:** none new (prompt.open/accept/abort extended with
  kind=search; calls search.start/update/accept/abort/next/prev,
  search.matches).
* **Depends on:** command-prompt; search/milestone-1.
* **Model:** sonnet.
