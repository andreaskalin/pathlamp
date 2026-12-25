# A path with two slashes before it is the same document on musl

As a reader with the static Linux binary
I want `//home/me/a.md` and `/home/me/a.md` to be one document
so that its bookmarks and history are found however I name it.

## Refinement

* **Found 2026-12-25** by the `linux-musl` job on `main` (run 51809613940):
  `a_followed_link_to_another_server_opens_the_file_there` in pathlamp-core's
  `other_server`. musl's `realpath` keeps two slashes at the start of a path, glibc's makes
  them one. `paths::canonicalize` gives a document its identity, so the two were two.
* Mended there, so the test is unchanged. A pure cleanup on Unix; Windows is as before.

## Acceptance criteria

- [x] On Unix a canonical path begins with one slash, also when it is not UTF-8.
- [x] `other_server` passes on `x86_64-unknown-linux-musl`.

## Execution notes

* **Crates:** pathlamp-platform. By the orchestrator, one agent.
* **Points:** 1. **Model:** opus. Before 0.2.0.

**Verified (orchestrator, 2026-12-25):** `other_server` passes on a musl build here; `xtask red`
passed; full `xtask ci` passed on 85c986ce.
