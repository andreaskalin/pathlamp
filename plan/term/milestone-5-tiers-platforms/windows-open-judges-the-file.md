# `user.open_with` judges the file Windows opens, not only its typed name

As a reader on Windows
I want a file that would run to be refused whatever name it is called by
so that a script or a link cannot get round the list.

## Refinement

* **Found 2026-12-25** by the opus security review of windows-no-file-hyperlinks, by reading.
  It is on `main` already; the longer types of that story widen it.
* A short name hides a long type: `EVIL~1.THE` for `evil.theme`, `X~1.SET` for
  `.settingcontent-ms`. The path the caller gives is judged as typed. **Judge the canonical
  path too**, and refuse when either would run: a symbolic link `note.txt` to `x.js` is caught
  the same way. What a rule names is decided by the typed name, as today.
* A stream hides a type the other way: `notes:evil.js` is judged as `notes`. Each part of the
  name between the `:` is judged, and one that would run is enough.
* More types: `.wsb`, `.vsto`, `.ppkg`, `.msu`, `.themepack`, `.deskthemepack`, `.diagcfg`.
  Not Office files with macros: Office asks itself.
* The command's description and `docs/command-signatures.md` speak of programs, scripts and
  shortcuts only: say also what contacts a server and what is mounted. The orchestrator edits
  the contract.
* `docs/configuration.md` says of `nav.external_command` that nothing in a URL can be read as
  shell syntax: not true when the reader makes the program `cmd /c start`. Say so.

## Acceptance criteria

- [x] With the judgement of Windows as a parameter, on Linux: a symbolic link to a type that runs
      is refused; the new types are, and a type that runs on either side of a `:`.
- [x] On the Windows runner: the short name of a `.theme` file is refused (skipped, and said so,
      where the volume has no short names).
- [x] The descriptions are true.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). Before 0.2.0 (security).

## As built (2026-12-25)

* Where Windows cannot say which file a name leads to (some RAM disks), the file is not opened
  without a rule: 1003 `fs.unreadable`. Off Windows nothing is judged, as before.
* Left as it is: between the judgement and the opening, somebody who can write in the directory
  could point a link elsewhere. A cloned repository cannot.

**Verified (orchestrator, 2026-12-25):** on GitHub's Windows the short name of a `.theme` file was
opened on the red commit (run 51818301908) and is refused now (run 51818857423). `xtask red`
passed, 4 of 4; full `xtask ci` passed on 78206360.
