# What 0.2.2 left behind is read by 0.3, and 0.3 is no slower

As a user of 0.2.2
I want to install 0.3 over it and go on
so that my settings and marks are as I left them.

## Refinement

* **Found 2026-12-31** when asked what stands before 0.3 and is in no story. Nothing tests 0.3 on files that 0.2.2 wrote.
* **To do:** the released 0.2.2 (from crates.io, or built from its tag), with a HOME and XDG folders of its own, writes what it can: a configuration with every section of its reference, a user profile and theme, the state (marks, history, places) and an index cache. The program from `main` then opens it all.
* **Settled:** a setting that means something else now, or is no longer there, is told of in `CHANGELOG.md`, with what to write instead. What 0.3 cannot read it leaves alone and says so; it never deletes it. Going back to 0.2.2 after 0.3 is tried too, and only written down.
* Compared with 0.2.2 on this machine, release builds: start-up of an empty file, of a markdown of 1 MB and of a source file of 1 MB, and the memory at rest. Slower or larger by more than a fifth gets its cause written here.

## Acceptance criteria

- [x] With what 0.2.2 wrote, 0.3 starts without an error, and the settings, marks and places are as they were; a test holds the files as fixtures.
- [x] What has changed for a user's own configuration stands in `CHANGELOG.md`.
- [x] The table of start-up times and memory is written here.

## As measured

2026-12-31, release builds with the default features: 0.2.2 (`f3203e121`) and `main` (`7cbc804c0`). A
pseudo-terminal of 80 by 24 that answers the terminal queries, no configuration, the two programs run by
run in turn, 21 runs each, under `nice -n 19` with other work on the machine (load 7 to 15). Median / least.

| File | What | 0.2.2 | `main` | `main` / 0.2.2 |
|---|---|---|---|---|
| empty | first frame, ms | 22.0 / 16.3 | 21.6 / 17.3 | 0.98 |
| empty | first frame, `q`, exit, ms | 123.8 / 118.2 | 123.3 / 119.5 | 1.00 |
| empty | resident at rest, MB | 26.3 / 26.0 | 29.0 / 28.7 | 1.10 |
| markdown, 1 MB | first frame, ms | 236.2 / 199.6 | 44.8 / 31.3 | 0.19 |
| markdown, 1 MB | first frame, `q`, exit, ms | 348.6 / 309.8 | 148.8 / 134.8 | 0.43 |
| markdown, 1 MB | resident at rest, MB | 188.5 / 188.0 | 119.2 / 118.9 | 0.63 |
| Rust, 1 MB | first frame, ms | 135.6 / 67.2 | 79.1 / 30.9 | 0.58 |
| Rust, 1 MB | first frame, `q`, exit, ms | 247.4 / 175.9 | 189.3 / 132.5 | 0.77 |
| Rust, 1 MB | resident at rest, MB | 282.7 / 282.6 | 261.3 / 261.1 | 0.92 |

Nothing is worse by more than a fifth. The first frame of the large markdown shows the text as written in
`main`; the rendered view (timed to the first code frame on the screen, a run of its own) comes after
123.9 / 109.0 ms, in 0.2.2 after 196.8 / 185.0 ms. The resident memory of the empty file is 2.7 MB higher;
the binary is larger (43.8 MB against 33.3 MB).

## Execution notes

* **Crates:** pathlamp (tests), others only for a fault that is found.
* **Points:** 2. **Model:** sonnet.

**Verified 2026-12-31:** `crates/pathlamp/tests/upgrade_from_0_2_2.rs`, 5 tests; no fault of the upgrade was found, so there is no red commit. The rest of 0.2.2's files were tried by hand, but for sending to a pane and starting the editor. Going back to 0.2.2: bookmarks, visited files and
history that 0.3 wrote are read; settings that are new in 0.3 are told of line by line and the rest applies. A damaged state file is written over, by 0.2.2 too: damaged-state-is-kept.
