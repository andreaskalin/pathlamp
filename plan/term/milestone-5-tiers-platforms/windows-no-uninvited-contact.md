# Showing a document contacts no server that it names

As a reader on Windows
I want a document I only look at to reach nobody's server
so that it cannot learn that I read it, or get a hash of my password.

## Refinement

* **Found 2026-12-25** by the test writer of windows-file-links, then followed through the
  code. Windows contacts `evil` when a program looks at `\\evil\share\x.md` in any way, and may
  send the user's NTLM hash. The viewer does so by itself: the detection of implicit links
  (`nav.implicit_links`, on by default) asks whether each path written in the text exists, at
  opening and at each new revision, up to 10,000 of them. Not tried on Windows; seen on Linux
  with `/net/evil/...` in a log of the system calls.
* **Where the text decides the path, and the reader has not asked for it:**
  * `pathlamp_fs::resolve`, called by `links.rs` (`check`), by `doc.links check=true`
    (`resolve_link`, `has_heading`). `outside_root` comes after the look, not before.
  * the file column of a project's `tags` file: `pathlamp-index/src/tags.rs` (`read_under`),
    core's `providers/mod.rs` (`located`, `read_under`) and `providers/tags.rs`.
* **Forms:** `\\evil\share\x`, `//evil/share/x`, either percent-encoded, `\\evil@SSL@443\...`,
  `\\?\UNC\evil\...`, `\\.\UNC\...`, `\\?\GLOBALROOT\...`, `\\.\pipe\x`.
* **The rule** is a pure function in `pathlamp_platform::paths`, with the system as a
  parameter: whether a path is on another server than the base. It reads the text only,
  takes `/` and `\` alike and ignores case. Of the `\\?\` and `\\.\` paths only a drive, and the
  base's own server, are not. Off Windows it is never so: an automounter (`/net`) sends no
  password by itself, and is left as it is.
* **Applied in two places.** (1) `pathlamp_fs::resolve`, after decoding and joining, before the
  first look: such a path is given back with `exists` false, `outside_root` true and a mark that
  it was not looked at. That is the default; `nav.follow`, the copied path of a link, the
  command line, and the commands `fs.resolve` and `nav.goto` use a variant for a target the
  reader has asked for. (2) One "canonical path under this root" helper in pathlamp-platform,
  the rule first, then the look, then `paths::below`, for the `tags` reads.
* **For the reader:** a path to another server in the text is no implicit link; an explicit
  link is a link, and is opened when followed. A document on `\\corp\docs` keeps its links to
  `\\corp\...`; another spelling of the same server is another server.
* **Contract** (the orchestrator): `doc.links check=true` gives such a link `unchecked: true`
  and no `broken`.
* Not here: links on the disk that lead to a share (no-contact-through-links).

## As built (2026-12-25)

* The rule is `paths::other_server_on`. It also stops a device path that leaves its drive or
  its server with `..`, the NT form `\??\`, and what it cannot tell from the text.
* `pathlamp_fs::resolve` asks for the text; `resolve_in` takes `Ask::Reader` from `nav.follow`
  and `fs.resolve` (so also the copied path of a link, and the command line). The target as
  written and the joined path are both tried, before anything is looked at.
* `Sight::canonical_under` is the helper for the `tags` reads.
* The project root's server counts as the reader's own, as the document's does: a name not
  found beside the document is looked for under a root on a share. So does a mapped drive.
* A generated document has no directory. The session keeps the `Origin` of each: the project
  it was made for, whose server is the document's own, or the reader, who named the files of
  the command line (`results:args`), which are looked at anywhere. With neither, the server
  is that of the directory pathlamp was started in.
* `sym.*` on a line of a results list takes no project root from a file that is unchecked.

## Acceptance criteria

- [x] The rule, tested for every form above, for a base on a drive, on the same server and on
      another one, and off Windows.
- [x] No file system call is made for such a path, shown with a look that records or fails:
      implicit links, `doc.links` with and without `check`, a heading in such a target, a
      `tags` file with a pattern and with a line number.
- [x] On the Windows runner: a document with every form, opened in the viewer, printed and
      asked for its links, makes no connection to a listener that the paths name
      (`\\127.0.0.1@<port>\...` or another way that shows one); the control, a followed link,
      does, or the test says that it could not show one.
- [x] A followed explicit link is opened as before, and `docs/` say what is not looked at.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-fs, pathlamp-index, pathlamp-core. **Split roles**
  (P100). Opus review before the merge.
* **Points:** 5. **Model:** opus (security). Before 0.2.0, and before windows-file-links.

**Verified (orchestrator, 2026-12-25):** on GitHub's Windows the viewer connected to every
form of path but `@port`, up to 16 times each, on the red commits (run 51803124663), and to
none with the fix (run 51808867470, 70 tests); the control, a followed link, is seen. The
`@port` form could not be shown, since the WebClient service does not run there; the rule
refuses it. An opus security review could not break the rule. `xtask red` passed; full
`xtask ci` passed on 78ae031b.
