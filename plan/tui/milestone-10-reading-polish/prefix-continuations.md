# After a prefix, the status line lists what can follow

As a user who pressed `g` and forgot the rest
I want to see the keys that can follow
so that I can finish the sequence without opening help.

## Refinement

* What is left of the hint line (Andreas, 2026-10-05: "a toggleable
  which-key line"). After a prefix the key space is hierarchical, so
  a list fits; at rest it does not, and the key sheet covers that.
* While a key sequence is pending, the status line's message slot
  shows its continuations with their labels (`key-labels`):
  `g: g top · h history · ? help · y yank location`. Costs no rows.
  Cut at a whole entry when the line is short.
* Option `tui.prefix_hints` (boolean, on by default), with
  `config.toggle`.

## Acceptance criteria

- [ ] `keys.feed keys="g"` in the vi profile shows the continuations
      of `g` in the status line; the next key or `esc` removes them.
- [ ] At 40 columns the list is cut at a whole entry.
- [ ] With `tui.prefix_hints` off nothing is shown.

## Execution notes

* **Crates:** pathlamp-tui (status.rs), pathlamp-core (the option).
* **Commands:** none new.
* **Depends on:** tui/milestone-9 key-labels.
* **Model:** sonnet.

## Adjusted (2026-12-31, against the code)

* **Read.** The labels exist (`crates/pathlamp-keymap/profiles/labels.toml`), and `keys.effective` gives them. The status line shows only the pending key (**seen**: `g`).
* **Stale:** the story's example. Counted from `keys.effective`, all on one line:

  | Prefix | Entries | Columns |
  |---|---|---|
  | vi, `g` | 11 | 163 |
  | less, `esc` | 7 | 110 |
  | emacs, `g` | 5 | 79 |
  | emacs, `ctrl-x` | 4 | 79 |

  The others (`m`, `'`, `` ` ``, `Z`, `[`, `]`, `-`, `ctrl-w`, `alt-g`) have one entry each. So the list does not fit on the status line with the path beside it.
* **Place:** rows above the status line, as the prompt shows its candidates (`candidate_rows`, `crates/pathlamp-tui/src/prompt.rs:1324`). It covers the document and moves nothing. A message keeps its place.
* **Default.** Neither less nor vim shows this list; vim shows only the pending keys, as we do. By that rule it would be off. But it was wished for so that keys can be found, so I propose on, after half a second: `g g` typed quickly shows nothing.
* **The delay** needs a deadline in the loop. `runtime.rs:650` has one for keys (`key_deadline`), but a prefix sets none (`Outcome::Pending { timeout: None }`, `crates/pathlamp-keymap/src/sequence.rs`). A deadline of its own that only draws is needed; it must not end the pending keys.

Acceptance criteria (replace):

- [ ] A prefix pending for half a second shows what can follow, each `key label`, in the order of the label table, in at most three rows above the status line.
- [ ] A key typed before that shows no list. The next key, `esc` or a click elsewhere takes it away. The document does not move.
- [ ] An entry is never cut; what has no room is counted (`+4`).
- [ ] A key that takes any character says so: `m` shows `a-z set mark`.
- [ ] A user binding without a label shows its command.
- [ ] With the option `view.prefix_hints` off nothing is shown.
- [ ] A script asks with `keys.effective prefix="g"`.

* **Crates:** core (the parameter, the deadline), pathlamp-tui, config. **Contract:** `prefix?` in the row of `keys.effective`.
* **Split roles:** only if the deadline is built (it touches the main loop). To avoid that, build it without a delay first. **Points:** 3 (was 2). **Model:** sonnet; opus reviews the deadline.
