# The check `opened-files` sees the rest of the ways to open a file

As a maintainer of pathlamp
I want the check to find a file opened without a look or read without a limit, however it is written
so that a new place cannot bring back what project-files-looked-at-first closed.

## Refinement

* **Found 2026-12-27** by the second review of tags-and-ignores-in-bounds. The check reads lines, and still misses:
  * `File` and `::open` on two lines, `type F = File`, `build_global()` of the `ignore` crate, and the helper imported under
    another name;
  * a read without a limit written `read(p, !0)` or with a constant that is `u64::MAX`;
  * `regular::open(..)` followed by a read to the end, and `regular::read_all`. There are two such places now:
    `read_text` in `crates/pathlamp-core/src/config_files.rs` (the reader's own configuration) and `match_file` in
    `crates/pathlamp-search/src/tree.rs` (a file that was looked at and was below the limit, and may have grown).
* **To settle:** whether the check goes on by lines with these forms added, or reads the syntax. A check like this finds
  mistakes and not intent: what cannot be found in reason is named in its documentation.

## Acceptance criteria

- [ ] A test of the check for each of the forms above, and the workspace passes it.
- [ ] The two places have a limit, or are exceptions with a reason.

## Execution notes

* **Crates:** xtask, pathlamp-core, pathlamp-search. **Split roles** (P100). After tags-and-ignores-in-bounds.
* **Points:** 2. **Model:** opus.
