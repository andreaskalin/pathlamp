# On Windows a link to a file is opened by pathlamp, not by the terminal

As a reader on Windows
I want a click in the terminal to run nothing and reach nobody
so that I can read a document I do not trust.

## Refinement

* **Decided by Andreas, 2026-12-25 (P115):** no clickable file links (OSC 8) on Windows in
  0.2.0. Opening a file inside pathlamp is what matters; web links are a bonus.
* Today `main` writes `file:` URIs there: its own in a form that Windows Terminal refuses, and
  a document's own (`file:///C:/x.hta`) as they are, which a ctrl-click opens. Both go.
* On Windows only `http`, `https` and `mailto` become hyperlinks; a target that is a file, or a
  `file:` URI, is text in the link's style. In the viewer and in `pathlamp render`. Following it
  with a key, a hint or pathlamp's own mouse click is as before. Off Windows nothing changes,
  byte for byte. The system is a parameter, so that Linux tests it.
* **More types that `user.open_with` refuses without a rule** (`spawn::RUN_BY_OPEN`, P85; the
  review of windows-file-links): `.library-ms`, `.searchconnector-ms`, `.search-ms`, `.website`,
  `.theme`, `.rdp` (they contact a server), `.pyzw`, `.rbw`, `.appx`, `.appxbundle`,
  `.msixbundle`, `.jnlp`, `.xll`, `.iso`, `.img`, `.vhd`, `.vhdx`.

## Acceptance criteria

- [x] On Windows, by the system as a parameter: no `file:` URI is written, for a relative and an
      absolute target, a folder, and a document's own in any case and spelling; web links are.
- [x] On the Windows runner the viewer and `pathlamp render` write none.
- [x] The new types are refused with no rule and open with one. A type with a `-` cannot be
      named by a rule (an extension there is letters and digits), as `.appref-ms` before: it is
      always refused.
- [x] `docs/terminal-setup.md` and `docs/configuration.md` say it.

## Execution notes

* **Crates:** pathlamp-term (`hyperlink.rs`), pathlamp-platform. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), opus (implementer). Before 0.2.0.

## As built (2026-12-25)

* `hyperlink::wire_on(os, uri)` is the only way to a hyperlink, and refuses `file:` on Windows.
* The refusal of a type with a `-` no longer advises a rule that the configuration refuses.
* **Windows Terminal finds written-out `file://` text by itself** (`experimental.detectURLs`, on
  by default; read in its source): a click on such text is the terminal's, whatever we write.
  `docs/terminal-setup.md` says how to turn it off.
* The orchestrator corrected a premise in `windows_links`: a link on the cursor's line is bold.

**Verified (orchestrator, 2026-12-25):** on GitHub's Windows the tests that no `file:` link is
written failed on the red commit (run 51816888280) and pass (run 51817269941). An opus security
review could not get a `file:` link through; what it found about `user.open_with` is
windows-open-judges-the-file. `xtask red` passed; full `xtask ci` passed on 85c986ce.
