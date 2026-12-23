# Standard input is not mistaken for a file named -

As a reader in a directory that has a file or directory named `-`
I want `-` to mean standard input in every command
so that they agree.

## Refinement

* **Found 2026-12-23** by the review of stdin-read-on-loop; older.
* `resolve_lenient` turns `-` into `<cwd>/-` when that exists. With standard
  input open, `doc.info path=-` and `doc.close path=-` say `<cwd>/-` is not
  open, and `sym.definition` at a position reads the file (or gives 1003 "Is
  a directory").
* With a directory `-`, `mark.jump` to closed standard input opens an empty
  listing under the path `-`, which `doc.open -` then shows until more
  arrives.
* The file itself is named `./-`, as for other programs.

## Acceptance criteria

- [ ] With a file, and with a directory, named `-` in the working
      directory: `doc.info`, `doc.close`, `sym.definition` at a position
      and `mark.jump` mean standard input by `-`, as without it.
- [ ] `./-` opens the file or the directory.

## Execution notes

* **Crates:** pathlamp-core; black-box test in pathlamp (its own working
  directory). **Split roles** (P100).
* **Points:** 2. **Model:** sonnet.
