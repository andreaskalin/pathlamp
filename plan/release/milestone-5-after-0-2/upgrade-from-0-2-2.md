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

- [ ] With what 0.2.2 wrote, 0.3 starts without an error, and the settings, marks and places are as they were; a test holds the files as fixtures.
- [ ] What has changed for a user's own configuration stands in `CHANGELOG.md`.
- [ ] The table of start-up times and memory is written here.

## Execution notes

* **Crates:** pathlamp (tests), others only for a fault that is found.
* **Points:** 2. **Model:** sonnet.
