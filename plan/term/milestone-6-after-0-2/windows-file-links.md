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

* **Moved to after 0.2.0 (Andreas, 2026-12-25, P115).** The branch `file-links` (local) has the
  tests, an implementation that passes on Windows (run 51811941573) and `config-file` merged in;
  an opus security review said not to merge. Its findings:
  1. Windows Terminal up to 1.24 decodes `%C3%A5` byte by byte, so a link to a name with `å`
     opens another file (microsoft/terminal#20803, mended in 1.25.3131).
  2. A document's own URI is judged after decoding and `..`, and written as it was spelled
     (`x%2Fy/../LICENSE`): write the URI of the judged path.
  3. Types missing from `RUN_BY_OPEN`: taken by windows-no-file-hyperlinks.
  4. A short name hides a long extension that runs (`SETTIN~1.SET`).
  5. A click on a folder opens Explorer, which draws icons that may lie on a server.
  6. The cost: links times directory entries, 10,000 links in `render` about 26 to 134 s.
  7. The Greek final sigma in the comparison of names; the answer goes stale.
  A test that opens URIs with `ShellExecuteW` on the runner would settle the rest.
* **Ideas (Andreas):** ask in a dialog before a file is opened by its program, or an option.

## Acceptance criteria

- [ ] The URI is a pure function of the host, the path and the system: a drive, a network
      path, spaces, `%`, `#`, letters that are not ASCII; Unix paths as before.
- [ ] On Windows a target that would run gets no hyperlink.
- [ ] ⚠️ Andreas: a ctrl-click on a relative link in Windows Terminal opens the file.

## Execution notes

* **Crates:** pathlamp-term, pathlamp-tui. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). After 0.2.0.
