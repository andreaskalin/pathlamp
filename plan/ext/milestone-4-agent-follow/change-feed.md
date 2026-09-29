# Change feed

As a reviewer of agent-written code
I want the files an agent is changing collected into a live feed
so that I can see what changed without polling the filesystem myself.

## Refinement

* Adds `user.changes`, returning a `results`-kind document
  (`docs/architecture.md`, Document model — the same document kind
  already used for search result lists) whose entries are recently
  changed files, most recent first: path, change kind (created,
  modified, removed), and a `Location` pointing at the changed range
  where known.
* Watching reuses the existing project-root watcher and ignore rules
  (`codeless-fs`, already built), composed in `codeless-core`, the
  crate where composition across domains happens
  (`docs/architecture.md`, Crates: "Rules"); this story does not add a
  second watcher, and `codeless-ext` does not depend on `codeless-fs`
  directly.
* Each change is also delivered live as a `user.changed` event
  (`events.subscribe patterns=["user.changed"]`), so a client does not
  have to re-poll `user.changes` to follow along.
* Bursts are coalesced: multiple writes to the same path within a short
  debounce window (300ms default, configurable) produce one event for
  that path, carrying the latest state — "the latest wins" per the
  milestone's design note.
* The results document's entries are capped (a configurable count,
  default 200); oldest entries drop off first, so a long agent run does
  not grow the document without bound.
* Out of scope: following the changes (next story) and the hook-driven
  alternative (agent-hook-recipe story); this story only produces the
  feed.

## Acceptance criteria

- [ ] `codeless ctl user.changes` on a project with two just-modified
      files returns a `results` document with two entries, most
      recently changed first.
- [ ] A file write inside the project root produces one `user.changed`
      event carrying that file's path and a `modified` change kind.
- [ ] A file matched by the project's ignore rules produces no event
      and no entry.
- [ ] Ten writes to the same path within the debounce window produce
      exactly one event for that path.
- [ ] With the entry cap set to 2 in configuration, a third change
      evicts the oldest of the previous two from `user.changes`'s
      result.

## Execution notes

* **Crates:** codeless-ext, codeless-core (composes with codeless-fs's
  watcher; codeless-ext itself depends only on codeless-command).
* **Commands:** adds user.changes.
* **Depends on:** ext/milestone-1.
* **Model:** sonnet.
