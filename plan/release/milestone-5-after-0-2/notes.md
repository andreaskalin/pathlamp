# Notes of release 5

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
