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

- [x] The pure function: a drive, a network path, a long path, reserved names, names that
      end in a dot or a space, and paths of other systems left as they are.
- [x] On the Windows runner the viewer's bar, `doc.info`, a copied path and the path an
      editor gets are in the plain form.
- [x] Nothing outside pathlamp-platform calls `std::fs::canonicalize` in product code, and
      a check keeps it so.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core, pathlamp-fs, pathlamp-index,
  pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After windows-viewer.

## As built (2026-12-25)

* `pathlamp_platform::paths` has `canonicalize` and its rule `plain_on`, and two more, each
  with the system as a parameter in its `_on` form:
  * `below(path, dir)` is `strip_prefix` that on Windows does not regard the extended
    prefix, since `aux.md` keeps it in a project that has lost it. A rest with `..` is
    outside there. It is used where a file is compared with its project: what may
    be read under the root (the symbol providers, `tags`), `outside_root` of `fs.resolve`,
    and the paths shown relative to the root.
  * `join(dir, path)` gives the form `canonicalize` would, for a file that is gone and for
    the paths git, a link and a search give with `/`: Rust's own `join` turned those into
    `\` only while the directory had the extended form.
* A path on Windows that is not valid Unicode keeps the extended form, and so counts as
  outside a project that has the plain one. pathlamp cannot open such a file anyway.
* A share's root keeps its last backslash and is plain too (`\\server\share\`).
* Found on the way, on every system: with `PATHLAMP_ROOT` a symbolic link, the files visited
  were kept under the link and looked for under its target, so `nav.visited` was empty.
* `cargo xtask canonicalize-grep`, a step of `ci` after `temp-grep`, finds the standard
  library's function in product code.
* The Windows CI job runs `canonical_paths` and `windows_paths`.

**After the review (2026-12-25).** A path made from a plain root by a listing, a walk or
`Path::join` was plain too, where only the extended form names the file: `a.` was read as `a`.

* `paths::literal(dir)` is the form to read a directory in (extended on Windows), and
  `paths::plain(path)` the canonical form of what is found there. A walk and a listing use
  them, so every path they give is as `canonicalize` gives it.
* The tree watcher keeps its paths in the extended form, since `notify` gives them to
  Windows as they are, and tells its changes in the canonical one. A directory with a long
  path ended its walk before.
* With that, a file with a long path has one spelling: its symbols are no longer doubled, and
  a change to it is known for the open document.
* A typed path (`resolve_path`) and `dir.expand path=` go through `paths::join`.
  `dir.expand` remembers the path as it is listed: on every system, `path=sub/` was forgotten
  when the directory was listed afresh.
* `fs.resolve` does not look up `X:` alone, the current directory of that drive: on a drive
  made with `subst` a file was outside its project.
* The other joins of the same kind go through the same helpers: the file finder (in a project
  with a long path it opened nothing), relative presets, a repeated search, path completion,
  the configuration directory, the ignored directory a search adds, and the order of
  definitions. `dir.up` and `dir.sibling` give the directory its canonical form in the core;
  pathlamp-nav is unchanged.
* `paths::typed(dir, path)` is a relative path as typed, but the extended one where Windows
  would read it otherwise: a typed `con` that is nowhere is not found, not the console.
* The Windows CI job runs `windows_names` of pathlamp-fs, pathlamp-core and pathlamp-tui.

**For the release notes of 0.2.0:** bookmarks and the histories of searches and visited files
are kept by a key made of the root's text, which on Windows is another one now. What 0.1.0
kept there is not found again and is not moved: 0.1.0 had no viewer on Windows.

**On Windows (orchestrator, 2026-12-25):** the writer's tests failed on the red commits (run
51749439029) and passed with the first implementation (run 51751459209). An opus review then
found five faults, all on Windows; their tests failed at a2a16d8e (run 51752983009) and pass
at c10ed207, with those for the places found after them (run 51754289429, 61 tests). Older
tests that compare with `std::fs::canonicalize`, `tests/dir.rs` in pathlamp-core for one,
expect the extended form and fail on Windows; its CI job does not run them.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
