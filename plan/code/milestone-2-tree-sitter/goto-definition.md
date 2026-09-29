# Go to definition

As a reader
I want to jump to where a name under my cursor is defined
so that I can follow code the way I follow a markdown link, with one
command.

## Refinement

* New command `sym.definition`, in the `sym` namespace. Unlike
  `sym.outline`/`sym.search`, it is session-aware (layer 2, like
  `nav.follow`): it takes a `name` and uses the session's currently
  open document and cursor position as ranking context, so the same
  query returns different candidate order depending on where it was
  asked from.
* Candidates come from `sym.search` against the project index, then
  ranked by the milestone's rule: same file first, then same
  directory, then files the current file imports (matched by name,
  since there is no import resolution at this tier), then everything
  else. Ties within a rank keep source order.
* "One candidate is followed at once": when ranking yields a single
  unambiguous top candidate, `sym.definition` behaves like
  `nav.follow` — it moves the session there and records it in history,
  so `nav.back` returns to where the reader was. The result still
  includes the full ranked `candidates` list.
* When more than one candidate ties for the top rank, the session does
  not move; the result returns the ranked `candidates` list only, with
  `followed: false` (a picker widget is a later track's concern; this
  command only returns the ranked data it needs).
* A single candidate is "followed at once" even with no currently open
  document (e.g. `codeless run sym.definition name=dispatch`) —
  ranking context only breaks ties, it is not required to work at all.

## Acceptance criteria

- [ ] `codeless ctl sym.definition name=dispatch --wait` on a fixture
      with exactly one `dispatch` definition returns `followed: true`
      and moves the session there, confirmed by a following
      `nav.back` returning to the prior location.
- [ ] With two same-named candidates in different directories, and the
      currently open document in one of those directories, the
      candidate in that directory ranks first.
- [ ] With two candidates tied at the same rank (same directory as
      each other, neither the current file's directory), the command
      returns `followed: false` and both candidates, in source order.
- [ ] A candidate in a file the current file imports (by name) ranks
      above an unrelated file, and below one in the same directory.
- [ ] `codeless run sym.definition name=dispatch` (no open session
      document) still returns results, ranked without file-proximity
      context (same-file/same-directory ranks collapse to "the rest").
- [ ] A name with no definition anywhere in the index returns error
      code 1001 (not found), per `docs/command-api.md`, rather than an
      empty success result.

## Execution notes

* **Crates:** codeless-index, codeless-core.
* **Commands:** sym.definition (new).
* **Depends on:** symbol-index, grammar-set.
* **Model:** sonnet.
