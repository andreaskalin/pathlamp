# A new pipe is known from the old one in a static build too

As a reader with the static (musl) build of pathlamp who opens a named pipe again after it was made anew
I want the new pipe to be read
so that I do not get the text of the old one.

## Refinement

* **Found 2026-12-28** by GitHub's job linux-musl (run 52295386138): `a_new_pipe_by_the_name_of_one_that_has_ended_is_read_when_that_is_closed` in `crates/pathlamp-core/tests/pipe_commands.rs` failed, one of 13,806. Older; a fault of the product, not of the test.
* **Cause, checked:** a file system gives the inode of a removed file to the next one made (ext4 does so each time here), so `Identity` in `crates/pathlamp-platform/src/fs.rs` also has the time the file was made, from `Metadata::created()`. Rust's library
  has no such time under musl ("creation time is not available on this platform currently"; under glibc it has). There device and inode are all that is left, and a new pipe that got the old one's inode is taken for the old one. It passes when the inode is another.
* **Settled (orchestrator):** on Linux the platform crate asks `statx` itself (`libc`, a dependency already), for a path (links followed) and for standard input's descriptor, and takes device, inode and time of birth from that one answer. Without an answer,
  what `Metadata` gives, as now. The functions of the platform crate may take a path in place of `Metadata`; it has no stable interface. No new dependency.
* **Built 2026-12-28 otherwise than settled, taken:** `libc` declares `statx` for musl only behind an unstable switch, so the platform crate makes the system call itself, with the kernel's structure of 256 bytes (held against `linux/stat.h`, and by a guard against `Metadata`).
* Whatever has no time of birth (some file systems) stays as today.

## Acceptance criteria

- [x] Under `x86_64-unknown-linux-musl`, two pipes made one after the other by the same name, with the same inode, have different identities (the test makes pipes until the inode comes again, some times at most, and says so when it never does).
- [x] The test named above passes 200 times in a row under musl, on ext4.
- [x] Under glibc and on macOS all is as before; one pipe has one identity by all its names, and as standard input.

## Execution notes

* **Crates:** pathlamp-platform, pathlamp-core (`stream.rs`). **Split roles** (P100). Red under the target musl: `xtask red` runs glibc, where the test passes, so the orchestrator proves it with `cargo test --target x86_64-unknown-linux-musl` at the red commit.
* **Points:** 1. **Model:** sonnet, both.

## Verified

Merged 2026-12-28 (1fb949497). Red proven by hand under musl: 61e42411, 769099e1. The test passes 200 times of 200 under `x86_64-unknown-linux-musl`. `identity_at` and `stdin_identity` in `crates/pathlamp-platform/src/fs.rs` ask the system call `statx` themselves, for the library does not tell under musl when a file was made. Under macOS nothing is changed; GitHub's next run shows it. Full `ci`: 13,976 passed, 0 failed.
