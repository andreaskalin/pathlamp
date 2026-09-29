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

## Acceptance criteria

- [ ] After `dispatch("search.tree", {pattern:"fn main", scope:
      "subtree", path:"crates"})`, `doc.info` reports the current
      document's kind as `results` once the first `search.progressed`
      event arrives, without a further command.
- [ ] Feeding two more `search.progressed` events and polling
      `view.render` between them shows the additional matches each
      time, proving redraw follows the event stream.
- [ ] Following a match link changes `doc.info` to the matched file;
      `nav.back` returns to the results document at the exact scroll
      position recorded when the follow happened.
- [ ] `dispatch("view.goto", {target:"result", direction:"next"})`
      after following the first of three matches changes `doc.info` to
      the second match's file and line, without `doc.info` ever
      reporting the results document as current in between.
- [ ] `dispatch("view.goto", {target:"result", direction:"next"})` with
      no search ever run returns error 1002.

## Execution notes

* **Crates:** codeless-core (`view.goto` extended with `target=result`;
  event subscription wiring), codeless-tui (results-document rendering,
  active-result bookkeeping).
* **Commands:** view.goto (extended with target=result).
* **Depends on:** tui/milestone-1 (document-view), tui/milestone-2
  (link-focus, back-and-forward); search/milestone-2 (results-document,
  tree-search).
* **Model:** sonnet.
