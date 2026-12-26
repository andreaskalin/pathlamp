# Reading an Emacs `TAGS` file

As a reader whose project has a `TAGS` file made by `etags`
I want it used as a `tags` file is
so that I need no other tool.

## Refinement

* **Andreas, 2026-12-25 (P116):** with the language servers; both moved
  from 0.4 to 0.5 on 2026-12-26 (P118).
* `docs/configuration.md` ("Tags files") says that the format is not read. It has a section per
  file (a form feed, `file,size`), and lines `text DEL name SOH line,offset`; the name may be
  missing and is then taken from the text. It is not sorted, so it is read whole: a limit on
  its size as for an unsorted `tags` file, and the hostile cases of tags-provider. `include`
  sections are not followed.
* The same provider and rules as for `tags`: definitions only, checked against the file, inside
  the project, `stale` told, never a path on another server, nothing generated. `tags` comes
  first where both are there.

## Acceptance criteria

- [ ] `sym.definition` and `sym.search` answer from a `TAGS` file made by `etags`, with and
      without explicit names, and say `source: tags`.
- [ ] Property test: arbitrary bytes, a huge line and a wrong size neither hang nor panic.
- [ ] `docs/configuration.md` says what is read.

## Execution notes

* **Crates:** pathlamp-index, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** sonnet.
