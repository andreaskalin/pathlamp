# Paths on Windows are written as people write them

As a reader on Windows
I want to see `C:\Users\me\doc.md`
so that I can read a path, copy it and give it to another program.

## Refinement

* **Found 2026-12-24** in the first run of the viewer on GitHub's Windows: the bar at the
  top and the status line show `\\?\C:\Users\...`, the extended form that
  `std::fs::canonicalize` gives there. Some programs do not take it, so an editor, an
  opener or a copied path may fail, not only look odd.
* It is called in several crates (core, fs, index, tui). One function in
  pathlamp-platform takes its place everywhere: the plain form where it names the same
  file, else the extended one (a path over 260 characters, a reserved name, a name that
  ends in a dot or a space). A network path is `\\server\share`, not `\\?\UNC\...`.
* **After windows-open-runs-nothing**: Windows completes a plain path without an extension
  to a program beside it, and the extended form is what prevents that today.
* **Settled 2026-12-25:** `pathlamp_platform::paths::canonicalize(path)` is
  `std::fs::canonicalize` with its result in the plain form, and
  `pathlamp_platform::paths::plain_on(os, path: &str) -> String` the pure rule. pathlamp-fs may
  depend on pathlamp-platform for it (`docs/architecture.md`). A path that is not valid
  Unicode is left as it is. Git for Windows takes either form (windows-programs-found).
* The rule is a pure function of the text and is tested on every system.

## Acceptance criteria

- [ ] The pure function: a drive, a network path, a long path, reserved names, names that
      end in a dot or a space, and paths of other systems left as they are.
- [ ] On the Windows runner the viewer's bar, `doc.info`, a copied path and the path an
      editor gets are in the plain form.
- [ ] Nothing outside pathlamp-platform calls `std::fs::canonicalize` in product code, and
      a check keeps it so.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core, pathlamp-fs, pathlamp-index,
  pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After windows-viewer.
