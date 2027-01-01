# git and the watch look through no link to somebody's server

As a reader on Windows
I want git not started where `.git` leads to a share, and a watched path not followed when it becomes a link to one
so that neither reaches somebody's server.

## Refinement

* Split from no-contact-through-links on 2026-12-31; `Sight::leads` comes from there.
* **Where:** `pathlamp-core/src/git.rs` (`.git` is looked at, then git is started; `is_plain`), `git_blame.rs`, `pathlamp-fs/src/tree_watch.rs` (`is_dir`), `watch.rs` (`stamp_of` and the reload).

## Acceptance criteria

- [x] git is not started where `.git` leads away: the error that there is no repository, with the reason.
- [x] A watched directory or an open file that is replaced by such a link is not followed, and the reader is told as when a file is gone.
- [x] `docs/configuration.md` says that links inside `.git` are git's own matter.

## Execution notes

* **Depends on:** no-contact-through-links, and the branch with the ignore rules (release 5), which changes `tree_watch.rs`.
* **Crates:** pathlamp-fs, pathlamp-core. **Not on GitHub before the version with it is released.**
* **Points:** 3. **Model:** opus (security).
