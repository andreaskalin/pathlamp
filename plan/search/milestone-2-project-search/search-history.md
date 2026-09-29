# Search history

As a reader
I want my recent project-search queries remembered per project
so that I can repeat a search without retyping it.

## Refinement

* Every `search.tree` call that actually starts a job appends an
  entry to a per-project history list: pattern, scope and its
  scope-specific parameters, `mode`/`case`/`word`/`ignore`, and a
  timestamp.
* Stored in the XDG state directory, keyed by project root (the
  nearest ancestor containing `.git`, else the start directory — the
  same definition the navigation track uses), for example
  `$XDG_STATE_HOME/codeless/<project-hash>/search-history.json`.
* Consecutive identical queries (same pattern and options) collapse to
  one entry with an updated timestamp, mirroring the de-duplication in
  navigation history.
* A capped size, default 200 entries, oldest evicted first; the cap is
  a `config` option, not hard-coded.
* `search.history` returns the stored list, newest first. It starts
  no job.
* `search.recall index=N` starts a new `search.tree` job using history
  entry N's full stored parameters, as if they had been typed again,
  and returns the same job handle `search.tree` would.
* Out of scope: filtering or searching the history list itself.

## Acceptance criteria

- [ ] After two `search.tree` calls with different patterns,
      `search.history` returns both, newest first.
- [ ] Two consecutive identical `search.tree` calls collapse to one
      history entry.
- [ ] History persists across a fresh session on the same project root
      (a second server process against the same root sees the earlier
      entries).
- [ ] `search.recall index=0` starts a job whose scope and options
      match the most recent history entry exactly.
- [ ] `search.recall` with an index beyond the list returns error
      1001.
- [ ] The cap evicts the oldest entry once more than the configured
      maximum have been recorded.

## Execution notes

* **Crates:** codeless-search (history file I/O)
* **Commands:** `search.history`, `search.recall`; `search.tree`
  (records each query)
* **Depends on:** tree-search, scopes
* **Model:** sonnet
