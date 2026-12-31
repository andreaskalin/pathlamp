# Ctrl-Z does not stop the program that holds the copy

As a reader who copies and then stops pathlamp
I want to paste elsewhere while it is stopped
so that a copy is a copy.

## Refinement

* **Found 2026-12-31** by a review, seen with a stand-in for `xclip`: it is in pathlamp's process group, so a suspend stops it too, and closing the terminal ends it. Older.
* **Direction:** a process group of its own, as `spawn.rs` gives (`crates/pathlamp-platform/src/clipboard.rs`).

## Acceptance criteria

- [ ] A clipboard program that stays behind runs on after Ctrl-Z, and after pathlamp has ended.
- [ ] One that hangs is still ended at its time limit, with what it started.

## Execution notes

* **Crates:** pathlamp-platform
* **Depends on:** nothing
* **Points:** 1. **Model:** opus (signals)
