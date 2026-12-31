# Notes of release 5

## For the release of 0.3

`CHANGELOG.md` names a known fault that remains in 0.2.2: a table with one very wide cell takes gigabytes. The section for 0.3 says that it is mended,
and after the release so do the notice GHSA-9rq2-mxqr-fxr7 and the notes of 0.2.2 on GitHub (an added line; what is there stays).
`pathlamp-draw` is a new crate: Andreas publishes it by hand first (`docs/releasing.md`).

The section for 0.3 in `CHANGELOG.md` lacks much that is new for a user (the record view, for one; seen 2026-12-31). Before the release it is gone through against the ticked stories since 0.2.2.

## For the changelog

`CHANGELOG.md` may get a section for 0.2.0 too: a viewer on Windows; `E` opens the
editor (P117); `/` takes a regular expression, and `/^$` finds empty lines; bookmarks and search
history of 0.1.x on Windows are not found again; a configuration under `HOME\.config` there moves to
`%APPDATA%\pathlamp`; more file types are refused by `user.open_with` there, and a link or a short
name to one; links to files are no longer the terminal's there (P115); the fault in 0.1.0 that
windows-open-runs-nothing mended.

`.editorconfig` (editorconfig-in-bounded-time): sections begin to hold that pathlamp passed over, such as
`[src/*/x.rs]`, `[?/x]`, `[!a]` (which was for `a` itself) and `[part-{1..3}]`; and `[\]`, which was for every
file, is for none.
