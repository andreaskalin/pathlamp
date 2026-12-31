# A long line of JSON is formatted in less memory

As a reader who has raised `format.max_line` to see a large file in one line
I want its rows in a memory that is in proportion to the file
so that the viewer does not end for want of memory.

## Refinement

* **Found 2026-12-28** while a demo was tried: a JSON file of 90 MB in one line, with `--set format.max_line=200000000`, takes over 4 GB, the limit of the probe, and the viewer ends after some 3 s ("memory allocation of 385875968 bytes failed"). With the default (64 KiB) such a file is shown as written, and nothing happens.
  A file of 47 MB with lines of some 300 bytes is formatted in a few tenths of a second.
* **Known limit, documented in part:** a line is one block, laid out whole (`crates/pathlamp-core/src/format.rs`); `docs/configuration.md` names the pause, not the memory.
* **To measure first:** what takes the memory (the lines of the layout, their units, the plan), for each MB of the line. Then either the block is cut into pieces, as a long line of text and a table are, or the option gets a highest value and the documentation says the memory. If it is more than 3 points it is split.

## Acceptance criteria

- [ ] The measurement is in this file, and what follows from it is settled.
- [ ] A value of `format.max_line` that the viewer accepts does not make it end for want of memory with 4 GB, for a file of 100 MB in one line.

## Execution notes

* **Crates:** pathlamp-layout, pathlamp-core. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
