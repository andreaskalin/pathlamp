# An image file is opened only from the project

As a reader of files that others wrote
I want a document to open no file outside its project
so that opening a text tells nobody anything and reads nothing I did not mean.

## Refinement

* Split from images-in-the-terminal on 2026-12-28, when it was checked against the code: 5 points had become 24.
* **What is new:** a link is opened when the reader follows it, an image when the document is opened. The rule for links takes absolute paths, `..` and symlinks, and an automounter may contact the host in `/net/host/x.png`.
* **The rule (P126; Andreas, 2026-12-28):** the root is the nearest directory above the document with a `.git`, else the document's own. If the document is below the working directory, that is the root instead when it is not `/` nor the home directory and no `.git` was found.
  **Stricter 2026-12-29 (the orchestrator):** a `.git` in the home directory, above it or at the top of a disk does not count: with dotfiles in git each downloaded document would else have all of the home for its project.
  For the same reason a document that lies in such a directory itself (`~/a.md`, `/README.md`) shows only the images that lie right beside it, in no folder below.
* The path as written has to be under the root before anything is looked at. Then links are followed one step at a time, and a step that leaves the root refuses the file, also when a later one comes back. Regular files only, read with a limit, by what pathlamp-platform has.
* `/x.png` is looked for under the root only. A `?query` and a `#fragment` (`x.png#gh-dark-mode-only`) are taken off when there is no file with the name as written. `file:` and addresses on the network are refused. Windows: a path on a server, a device name and a stream are refused.
* It runs on a worker, never in the loop.
* The size: WebP is added to what pathlamp-fs reads from a header, and the turn that EXIF gives a photograph counts, so its sides are not swapped. `nav.follow` and `dir.preview` have the same sizes from it.

## Acceptance criteria

- [ ] A path out by `..`, by an absolute path and by a symlink (of the file, of a directory, in two steps), a pipe, a socket, a device and a directory are refused; and for a path that is out as written, nothing is looked at: a test with a file system that records.
- [ ] Ordinary documents show theirs: beside the document, in `../img` of the same repository, with `/img/x.png` and `x.png?raw=true`.
- [ ] PNG, JPEG, GIF and WebP give the size that a decoder gives, with every turn of EXIF; a damaged header gives none: a property.

## Execution notes

* **Crates:** pathlamp-fs, pathlamp-platform.
* **Depends on:** nothing.
* **Commands:** none new.
* **Points:** 4.
* **One implementer**, test-first (P129).
* **Model:** sonnet: the rule is decided and written here. The review is by opus, since it is a boundary of safety.
