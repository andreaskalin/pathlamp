# Enter on a hit in piped input goes to the line

As a reader of `git log | pathlamp`
I want to filter its lines, press Enter on one and be at that line
so that a results list works for standard input as for a file.

## Refinement

* **Found 2026-12-23** by the implementer of file-named-dash; older.
* The links of a results document made from standard input are `-:LINE`, and
  `nav.follow` takes them for a file's name. `search.filter_lines` on
  standard input, then `nav.follow` on a hit: 1001 `nav.no_target`, "the
  target `-:3` does not exist". With a file or directory named `-` in the
  working directory that would be opened (from reading).
* A link to `-` in a markdown document is to the file, and stays so: the
  results document's links are the generated ones.

## Acceptance criteria

- [ ] `nav.follow`, a hint and Enter on a hit of `search.filter_lines` over
      standard input, open or closed since, go to that line of it, also with
      a file and with a directory named `-` beside.
- [ ] The preview of such a hit shows it. Other results documents (symbols,
      references) with a hit in standard input do the same, where there are
      any.

## Execution notes

* **Crates:** pathlamp-core, pathlamp-tui (test). **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
