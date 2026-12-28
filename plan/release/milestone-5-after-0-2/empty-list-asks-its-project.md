# A name in an empty list is looked up in the list's project

As a reader with files of two projects open
I want `g d` in a list that found nothing to search the project I asked in
so that I do not get another project's answer.

## Refinement

* **Found 2026-12-26** by the second review of callers-list-fills-itself; older, proved on `main`. In
  project A `:sym.callers name=main` gives "no callers of main"; project B is indexed; then
  `:sym.references name=helper`, `g d` or `g r` in that list answers from B.
* `root_here` in `crates/pathlamp-core/src/commands/sym.rs`: a line with no link falls back to the
  project indexed last, not to the one the list was made for (`Open::project_of`), as
  `project_in_list` there does. The two should be one.
* **With it, the words of a list whose provider was cancelled:** an empty one says "no callers of X
  yet: an external index is still asked" when nobody asks any more
  (`crates/pathlamp-core/src/commands/sym/calls.rs`). Say that it was not answered.
* **Settled 2026-12-28, when the tests were written:** an empty list says "no callers of X: an external index has not answered" (`not answered` is what a test looks for) once the provider's
  job was cancelled or has failed. The list that is open says so too: the viewer fills a list in again only when the provider has answered (`list_waited` in
  `crates/pathlamp-tui/src/indexing.rs`); it does so after a cancel and a failure as well, without asking the provider again.
* A list from a search in a subfolder keeps the root of the project that the folder lies in already (`base_of` in `search_tree.rs`), so that one way to find a list's project is enough.

## Acceptance criteria

- [x] In a list with no entries, and on a notice line of one with entries, the four commands
      (`sym.definition`, `sym.references`, `sym.callers`, `sym.callees`) ask in the project the list
      was made for, also when another was indexed after it.
- [x] A line that links to a file asks in the project of that file, as now.
- [x] The same from the list of a search in a subfolder: in the project of that folder.
- [x] A list whose provider's job was cancelled, or failed, does not say that it is still asked; nor does the one that is open then.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui. **Split roles** (P100). After callers-list-fills-itself.
* **Points:** 2. **Model:** sonnet, both.

**Verified 2026-12-28:** the red commits are proven. There is one way to find a list's project (`project_in_list`), at the root of what is recorded: the list of a file's matching lines recorded its folder. An empty list says
"an external index has not answered" after a cancel, a failure and an error, open too; the provider is not asked again. `ci` at ddfd6917: passed, 13,501 tests, four stories together.
Accepted: under `pathlamp run` a provider that fails still gives plain "no callers of X"; the list of a script's repeated question that was cancelled may still say "still asked".
