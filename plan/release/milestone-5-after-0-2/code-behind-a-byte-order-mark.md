# Code behind a byte order mark keeps its indent

As a reader of files that a Windows program wrote
I want the lines of code in them to have their own indent
so that Python and YAML are shown as they are.

## Refinement

* Found on 2026-12-27 by the review of the markdown mends of 0.2.1; `main` and 0.2.0 have it.
* A file starts with a byte order mark and a fence right after it: every line of the code that
  begins with a space is shown with one space less. `container_prefix` in the `code.rs` of
  pathlamp-layout counts the mark as a column that a container takes.
* The patch 0.2.1 mends it, with a test (`code_after_byte_order_mark.rs`, `513bafb2` on
  `patch-021-markdown`): take both over. Look whether the source view (`=`), copying and the
  record of a block's columns count the mark too.

## Acceptance criteria

- [x] A fence, an indented block of code and a `math` fence behind a byte order mark have the
      indent they have without it, in the rendered view and with `render`.
- [x] What is copied from the code of such a block has its indent. (That the first line of a file is copied with the mark is
      [first-line-copied-without-its-mark](first-line-copied-without-its-mark.md).)

## Execution notes

* **Crates:** pathlamp-layout.
* **Split roles** (P100). **Points:** 1. **Model:** sonnet, both.

**Verified 2026-12-27:** 1 red commit proven (10 tests): fences, indented blocks, `math` and code in a list, in both views, in `render` and copied. Full `ci` of the five joined (10daff0e): passed, 12,811 tests.
