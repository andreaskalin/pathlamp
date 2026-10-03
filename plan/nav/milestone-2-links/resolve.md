# Link resolution

As an implementer of a later story
I want a single function that turns a link target string into a path,
an existence check, and an optional anchor or line
so that following a link, checking for broken links and detecting
implicit links all resolve targets the same way.

## Refinement

* This story creates `codeless-fs` (workspace member, `deny` and CI
  wiring); `codeless-fs` has no workspace dependencies.
* `fs.resolve { target: String, from: Path }` returns `{ path,
  exists: bool, anchor: Option<String>, pos: Option<Pos>,
  outside_root: bool }`. Layer 1: a pure query, no session state.
* Resolution order for a relative `target`: relative to `from`'s
  directory first; if nothing exists there, relative to the project
  root — the nearest ancestor of `from` containing `.git`, else
  `CODELESS_ROOT` if the environment sets it, else the process's
  current directory (the directory codeless was started in). Nothing
  in the code sets `CODELESS_ROOT` yet; this story only reads it.
  The resolver takes the fallback root as an argument, so the pure
  function does no environment access; the command reads it.
* Target suffix grammar, checked in order: `#L<digits>` is a line
  number (`file.md#L10` → `pos.line = 10`); other `#<text>` is a
  markdown heading slug anchor (`file.md#usage` → `anchor =
  "usage"`); `:<digits>` or `:<digits>:<digits>` is `line[:col]`
  (`file.rs:12:5` → `pos = {line: 12, col: 5}`). At most one of
  `anchor` / `pos.line` is set.
* `target` is percent-decoded before matching, so a target containing
  `%20` matches a file with a literal space in its name. Decoding is
  a few lines of code or a small dependency; a dependency is recorded
  in `THIRD-PARTY.md`.
* `anchor` is returned as text only. Whether a heading with that slug
  exists is not checked here (`link-check` does it, using
  `codeless-markdown`'s outline in core).
* Symbolic links are followed for existence checks and for computing
  `outside_root` (a link inside the root pointing outside it through
  a symlink is reported as outside), but `path` stays the target
  string as resolved, not a canonicalised form.
* `outside_root` is `true` when the resolved path is not inside the
  project root; the target is still resolved and returned, per the
  design notes — it is not an error. Likewise a `target` matching
  nothing anywhere returns `exists = false`, not an error.
* A Windows drive prefix (`C:\`) is not mistaken for a `:line`
  suffix; Windows itself is not tested in phase 2.
* Out of scope: opening the target, or deciding its kind — `follow`
  and `target-kinds`.

## Acceptance criteria

- [ ] `fs.resolve target="architecture.md" from="docs/README.md"`
      resolves against the document's own directory when a match
      exists there.
- [ ] `fs.resolve target="docs/architecture.md" from="src/main.rs"`
      resolves against the project root when no directory-relative
      candidate exists.
- [ ] `fs.resolve target="file.md#L10"` reports `pos.line = 10` and
      no anchor; `fs.resolve target="file.md#usage"` reports `anchor
      = "usage"` and no `pos.line`.
- [ ] `fs.resolve target="file.rs:12:5"` reports `pos = {line: 12,
      col: 5}`, and `target="a%20b.md"` resolves against a file
      literally named `a b.md`.
- [ ] `fs.resolve` on a target outside the project root sets
      `outside_root = true` and still returns the resolved path.
- [ ] `fs.resolve` on a target matching nothing returns `exists =
      false`, not an error.

## Execution notes

* **Crates:** codeless-fs (new), codeless-core.
* **Commands:** fs.resolve.
* **Depends on:** nav/milestone-1 (the `nav` command module it
  registers beside).
* **Model:** sonnet.
