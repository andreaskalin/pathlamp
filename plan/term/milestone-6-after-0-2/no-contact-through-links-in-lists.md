# Listing a directory looks through no link to somebody's server

As a reader on Windows
I want a listing to show a link to a share as a link
so that moving about in a directory reaches nobody's server.

## Refinement

* Split from no-contact-through-links on 2026-12-31; `Sight::leads` comes from there.
* **Where:** the `stat` of a listing (`pathlamp-fs/src/list.rs`: `dir.*`, `fs.list`, `fs.stat`), the preview (`preview.rs`), `dir.sibling` (`dir.rs`, `opens`), Tab in a prompt (`prompt.rs`).
* Such an entry has the kind `symlink`, is not like a directory, and its `error` (the field exists; no contract change) says where it leads, sanitised, and that it is not looked at until it is opened. The preview shows the same; `dir.sibling` passes over it; Tab takes it for no directory.
* `dir.enter` asks whether it is a directory after it has resolved the path, for the reader asked for that.
* Only links are looked at: a directory of 10,000 entries costs nothing more.

## Acceptance criteria

- [x] A listing shows such a link as a link that says where it leads, without following it; the preview, the next file and Tab do not follow it.
- [x] Enter on it opens it, as before. Links that stay on this computer are as before.
- [x] A listing makes one more look for each link and none for other entries (counted).

## Execution notes

* **Depends on:** no-contact-through-links, and the branch with the ignore rules (ignore-rules-as-git-reads-them, release 5), which changes `list.rs`.
* **Crates:** pathlamp-fs, pathlamp-core. **Not on GitHub before the version with it is released.**
* **Points:** 3. **Model:** opus (security).
