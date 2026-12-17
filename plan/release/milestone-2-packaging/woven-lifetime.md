# A woven document lives only while it is shown

As a reader with several large markdown files open
I want the copies with found links woven in to be freed when unused
so that memory and the main loop stay as they were before.

## Refinement

* **Found 2026-12-17** by the day's second review:
  1. Each `Links` entry (`crates/pathlamp-core/src/links.rs`, about line
     84) holds a woven copy of its document until `doc.close`, even
     after `nav.implicit_links` is turned off. Clear the woven copies
     when the option goes off.
  2. When a later job's `done` hook replaces an entry (about line 241),
     the old woven `Arc` may be the last reference and is freed on the
     main thread (about 1.6 ms for 3.5 MiB in release, what
     weave-links-within-a-frame's `drop_aside` avoids in the view).
     Drop it off the loop (the job's thread, or a drop aside in core).
* The review found no wrong revision or path; the `woven.id ==
  document.id` filter (`session.rs`, about line 264) adds nothing:
  remove it or say why it stays.

## Acceptance criteria

- [x] Turning the option off frees the woven copies (a test through the
      session: `current_woven` is `None` and the entry holds none), red
      first.
- [x] A replaced woven document is not freed on the main thread (a
      test with a drop probe), red first.

## Execution notes

* **Crates:** pathlamp-core. **Split roles** (P100).
* **Points:** 2. **Model:** sonnet (writer), sonnet (implementer).

## As built (2026-12-17)

* `links.rs`: `drop_aside(aside, doc)` hands a woven document to the
  `aside` hook, or to a thread named "drop" (in place if the spawn
  fails). Used where an entry's woven `Arc` is let go: the job's `done`
  hook (now `HashMap::insert`, the old entry's `woven` taken after the
  store lock is released), `Links::store`, `close`, and the new
  `Links::release_woven`, which takes `woven` out of every entry and
  keeps `found`.
* The option going off: `config.set`, `config.toggle` (now registered
  with a context) and `config.reload` call `release_woven_when_off`
  (`commands/config.rs`), which releases when `nav.implicit_links` is
  off.
* The `woven.id == document.id` filter in `Session::current_woven` is
  removed: no reachable case (the entry is keyed by path and checked by
  revision, and a reload changes the revision).
* No unit tests of the implementer's own; the writer's two tests pass
  (5 runs each), as do `pathlamp-core` and `pathlamp-tui`, fmt and
  clippy `-D warnings` on `pathlamp-core`.
* Orchestrator, 2026-12-17: `xtask red` showed 6526ecd5 red; `ci
  --affected` passed. Merged.
