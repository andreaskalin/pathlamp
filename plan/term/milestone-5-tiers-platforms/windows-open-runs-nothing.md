# Opening a file on Windows never runs the program beside it

As a reader on Windows
I want `user.open_with` to open only what I named
so that a repository I cloned cannot run a program that way.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), and seen the
  same day on GitHub's Windows (run 51742111687, `ShellExecuteW` with `open`): given `thing`,
  Windows runs `thing.pif`, `.com`, `.exe`, `.bat`, `.cmd` or `.lnk` from the same directory,
  also when a file or a folder `thing` is there. So `LICENSE` beside `LICENSE.exe` runs a
  program. `spawn::runs_as_program_on` passes every name without an extension, and folders.
* The same run, what does not run the neighbour:

  | Given | Neighbour run |
  |---|---|
  | `thing`, or `thing.` (a trailing dot) | yes, the six types |
  | `thing` beside `thing.js`, `.vbs`, `.py`, `.scr` | no |
  | `thing\` for a folder | no |
  | `\\?\C:\...\thing`, a file or a folder | no |
  | `notes.txt` beside `notes.txt.exe`, a file or a folder | no |

* **So nothing is refused; the path is given in a form that Windows does not complete.** A
  folder `build` beside `build.js` opens as before. In `spawn::shell_open`, after the path is
  made absolute (`std::path::absolute`: no `/`, `.`, `..` or trailing dots left): a folder
  ends in `\`; a file whose name has no extension as Windows sees it gets the extended form
  (`\\?\C:\...`, `\\?\UNC\server\share\...`); any other file is given as it is, since
  some programs do not take the extended form.
* Windows sees no extension in a name whose last dot is followed by a space
  (`report v1.0 final`), by the documentation of `PathFindExtension`: such a name counts as
  having none.
* The form is a pure function: `spawn::shell_path(path: &str, is_dir: bool) -> String`,
  tested on every system.
* **windows-plain-paths comes after this story:** where the viewer's path has the extended
  form today it happens to be safe, and the plain form would not be.
* **More types in `RUN_BY_OPEN`** (P85's "script and shortcut types"): `.py`, `.pyw`,
  `.pyz`, `.pyc` (the Python launcher; the runner has the association), `.sh` (Git for
  Windows), `.rb`, `.pl`, `.chm`, `.appinstaller`, `.msix`, `.diagcab`. A rule
  `[open_with.py]` opens them. The tests in `tests/spawn_opener.rs` that have `script.py`
  opened change with it. Taken by the orchestrator under P85, reported to Andreas.

## Acceptance criteria

- [x] `shell_path`: a folder; a folder that ends in `\` already; the root of a drive; a file
      with no extension, with a space after its last dot, with an extension, `.gitignore`;
      a network path; a path that has the extended form already.
- [x] On the Windows runner, through `spawn::shell_open`: a file `a`, a file `b v1.0 x`, a
      folder `c` and the name `a.`, each beside a `.cmd` of the same name that writes a
      marker file, leave no marker; the same `.cmd` opened by its own name does (so the test
      can fail).
- [x] The new types are refused with no rule and open with one; `docs/configuration.md`
      is true.

## Execution notes

* **Crates:** pathlamp-platform (`spawn.rs`), pathlamp-core (tests, the description).
  **Split roles** (P100).
* **Points:** 3. **Model:** opus (security). Before 0.2.0.

## As built (2026-12-25)

* `spawn::shell_open` makes the path absolute, asks the file system whether it is a folder,
  and gives `ShellExecuteW` the form `spawn::shell_path` returns. A path that cannot be made
  absolute, or is not valid Unicode, is an error and nothing is opened. The path pathlamp
  reports is unchanged.
* Beyond the criteria: a file's device path (`\\.\...`) is given as it is, not as
  `\\?\UNC\.\...`. Whether Windows completes such a name (`\\.\C:\work\thing`) has not been
  seen. A folder's gets the `\` as any folder's does.
* The extension is found in the text, not with `Path::extension`: `.gitignore` has one, and
  `report v1.0 final` and `a.` have none.
* A folder named like a program type (`three.js`) is still refused with no rule, as before.
* The Windows CI job runs `shell_open_neighbour`. The command's description did not change.

**On Windows (orchestrator, 2026-12-25):** the test failed on the red commit (run
51742871463: the `.cmd` beside five of the six names ran, not the one beside `.gitignore`)
and passes with the fix (run 51743619148), with three cases more: a device path
(`\\.\C:\...`) of a file and of a folder, which Windows refuses with "access denied",
and a folder in the extended form, which opens.

**0.1.0 has the fault,** where a reader on Windows types the path
(`pathlamp run user.open_with path=C:\repo\LICENSE`). The current document's own path has
the extended form there and is safe, by reading. For the release notes of 0.2.0.

**Verified (orchestrator, 2026-12-25):** `xtask red` passed; full `xtask ci` passed on 3def2bd6,
where the day's stories were merged together.
