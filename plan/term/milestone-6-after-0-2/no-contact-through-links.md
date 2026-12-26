# A link on the disk does not lead a listing to somebody's server

As a reader on Windows
I want a project's links to shares looked at only when I open them
so that listing a directory reaches nobody's server.

## Refinement

* **Found 2026-12-25** with windows-no-uninvited-contact. A symbolic link or a junction in a
  project may lead to `\\evil\share`: listing its directory asks what it is
  (`pathlamp-fs/src/list.rs`), and `.git`, `.editorconfig` or `tags` may be one. Its text looks
  local, so the rule on the text does not see it.
* Hard to deliver: git on Windows writes a link as a text file unless `core.symlinks` is on;
  an unpacked archive may hold one.
* Read where a link leads (`read_link`) before following it, component by component.

## Acceptance criteria

- [ ] A listing shows such a link as a link, without following it; a document path through one
      is not looked at unless the reader opens it.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-fs. **Split roles** (P100).
* **Points:** 3. **Model:** opus.
