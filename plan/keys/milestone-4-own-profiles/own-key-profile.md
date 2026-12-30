# A key profile of my own

As a reader with habits of my own
I want `--keys NAME` to read a profile file that I wrote
so that I am not bound to vi, emacs or less.

## Refinement

* **Decided** (Andreas, 2026-12-30, P135): step A of the release. `--keys` already runs no code for a profile: it chooses one
  of three TOML files built into the program (`PROFILE_NAMES` in `crates/pathlamp-keymap/src/profile.rs`). What is missing is a file of the user's.
* Proposed: `keys/NAME.toml` in the configuration folder, in the format of the shipped files, with the same loader and the same
  reports of file and line. The shipped names are taken: a file called `vi.toml` there is reported and not read.
* The option `keys.profile` is an enum of three names (P52); it becomes a name. A contract change:
  `docs/command-signatures.md`, row `keys.profile`, and `docs/configuration.md`, "Key bindings".
* **Only the user's configuration folder is read**, never a file of the project looked at: a binding runs commands.

## Acceptance criteria

- [ ] `--keys mine`, `keys.profile = "mine"` in a file and `keys.profile name=mine` all give the bindings of `keys/mine.toml`,
      and `keys.effective` names `profile:mine` as their origin.
- [ ] A name with no file, a file that does not parse and a binding that is wrong are reported with file and line; the reader still
      has keys to quit and to open the help with.
- [ ] A name with a path in it (`../x`, `a/b`) is refused.
- [ ] `config.reload` reads the file again, and `keys.lint` takes its name.

## Execution notes

* **Crates:** pathlamp-keymap, pathlamp-config, pathlamp-core, pathlamp.
* **Model:** sonnet.
* **Points:** 3, an estimate of 2026-12-30, before the adjustment against the code.
