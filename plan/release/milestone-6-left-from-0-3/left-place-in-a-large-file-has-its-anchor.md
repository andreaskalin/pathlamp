# A place left in a large file has the anchor of its own line

As a script author
I want the anchor in `nav.history` to be of the line it stands with
so that I can find the place again.

## Refinement

* **Found 2026-12-31** by the same comparison, seen: open a file over 256 KiB, move to line 6003, go to another file: the entry has line 6003 and the snippet of line 1. The exchange of the text gives the entry an anchor, and a move
  updates the position alone. No wrong jump was found. The stories of one place (core 7) may mend it.

## Acceptance criteria

- [ ] The entry has the anchor of its line, or none, in a large file and after a reload.

## Execution notes

* **Crates:** pathlamp-core
* **Depends on:** one-place-decided
* **Points:** 1. **Model:** sonnet
