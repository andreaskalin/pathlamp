# `n` keeps the direction of the search, and Enter on an empty line repeats it

As a reader used to `less` and vim
I want `n` and an empty `/` to do what they do there
so that my fingers are right.

## Refinement

* **Decided (P108, Andreas 2026-12-24):** as `less` and vim.
* After `?pattern` Enter, `n` goes to the match before and `N` to the one
  after; today `n` always goes forward. `search.next` goes on in the direction
  of the last accepted search and `search.prev` against it; a search by command
  has its `direction` too.
* Enter on an empty `/` or `?` line repeats the last accepted search of the
  document, from the cursor, in the direction of the prompt, which is then the
  direction of `n`; today it cancels. With no search before, it says so as `n`
  does, and closes the prompt. Backspace on an empty line and Escape are as
  before.
* To find out: what `n` does while a search is typed or by command in
  progress; a count; the `less` profile; what the status line says of the
  direction; whether the last pattern of another document counts (in vim it
  does; here a search belongs to its document).

## Acceptance criteria

- [ ] `n` and `N`, with and without a count, after `/` and after `?`, and after
      `search.start direction=backward` and `search.accept`.
- [ ] Enter on an empty line as above, by key and by `prompt.accept`: the
      match, the history entry, the highlights, `n` afterwards.
- [ ] The descriptions of `search.next`, `search.prev`, `prompt.accept`, the
      help sheet and the user guide say it.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After
  command-prompt-keeps-column. Reviewed before its merge.
* **Points:** 3. **Model:** sonnet (writer), opus (implementer).

## Settled by the orchestrator (2026-12-24)

* While a search is typed `n` is text, and `search.next` by command does what
  it does today. A count works as today, in the new direction. The `less`
  profile is the same. The status line says nothing new.
* A search still belongs to its document: `n` and an empty line in a document
  with no search of its own say so, though `less` and vim carry the pattern
  over. That would be a story of its own.
* An empty line after `/` makes the direction forward and after `?` backward,
  for `n` afterwards too, as in `less` and vim. `n` and `N` never change it.
