# Links to files work in Windows Terminal

As a reader on Windows
I want a ctrl-click on a link to a file to open it
so that links work as they do on Linux.

## Refinement

* **Found 2026-12-25** by the review of the Windows viewer's merge (31f5db72), by reading;
  Windows Terminal's side from its source.
* `hyperlink::file_uri` writes `file://HOST/C%3A%5Crepo%5Cother.md`. Windows Terminal
  takes a URI with a host for `\\HOST\...` and refuses it. It should be
  `file:///C:/repo/other.md`, and for a network path `file://server/share/...`.
* **After windows-open-runs-nothing:** Windows Terminal opens what is clicked and warns
  only for types in `PATHEXT`. So a target whose type runs (`spawn::runs_as_program`) gets
  no hyperlink of ours; the terminal decides about `file:` URIs a document writes itself,
  and whether those are passed on is to be settled in the refinement.

## Acceptance criteria

- [ ] The URI is a pure function of the host, the path and the system: a drive, a network
      path, spaces, `%`, `#`, letters that are not ASCII; Unix paths as before.
- [ ] On Windows a target that would run gets no hyperlink.
- [ ] ⚠️ Andreas: a ctrl-click on a relative link in Windows Terminal opens the file.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). Before 0.2.0.
