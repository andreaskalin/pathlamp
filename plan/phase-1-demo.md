# Phase 1 demo: checklist for the real chain

Closes tui/milestone-1 and term/milestone-1 (both marked ⚠️: only
Andreas can run these). Run on kitty → et → zellij → bash, as usual.
Tick each box here; failures go in the notes at the bottom.

## Build

```
cd ~/devel/codeless        # on the machine you view from
cargo build --release -p codeless
alias cl=target/release/codeless
```

On a remote host reached through et, build there (or copy the binary;
`cargo build --release --target x86_64-unknown-linux-musl -p codeless`
gives a static one).

## 1. Looks like markless (tui 1)

- [x] `cl idea-review.md` opens full screen. Headings keep their `#`
      and have colours (H1 cyan, bold, underlined; H2 green; H3
      yellow), two blank lines above, one below.
- [x] Lists show `•`, nested `◦`; task items `☐`/`☑`.
- [x] `cl fixtures/markdown/blocks.md`: code blocks are framed
      `┌ lang ─┐ … └─┘`; quotes have a `│` bar.
- [x] The status line at the bottom shows the path, `line/total` and a
      percent.
- Known and expected: tables show one cell per line (tables are
  markdown/milestone-3, phase 3); no syntax highlighting (phase 3).

## 2. Moving (tui 1; vi profile is the default)

- [x] `j` / `k` move the current (bold) line; the view scrolls before
      it reaches the edge.
- [x] `space` / `b` page; `d` / `u` half page; `ctrl-f` / `ctrl-b`.
- [x] `g g` top, `G` bottom, `50 %` middle, `41 G` line 41.
- [x] `}` / `{` jump by block (paragraph, list, code block), not by
      blank line.
- [x] `] ]` / `[ [` jump by heading; at the last heading `] ]` stays.
- [x] Typing `2` shows `2` in the status line until the motion.
- [x] `ctrl-l` redraws.
- Known: after typing a count, `q` does not quit until `esc` (the
  count is applied to `session.close`, which takes none).

## 3. Terminal lifecycle (term 1 checklist)

- [x] Ctrl-Z suspends; the shell prompt is normal; `fg` resumes with a
      correct screen.
- [x] Resizing the kitty window redraws correctly (text re-wraps).
- [x] Detaching and reattaching zellij leaves a correct screen.
- [x] Dropping and restoring the network (et reconnect) leaves a
      correct screen and no stray characters.
- [x] After `q`, after `kill -TERM <pid>` from another pane, the shell
      prompt behaves normally: echo on, cursor visible, no mouse
      reporting. (The forced-panic check needs a debug build:
      `cargo run -p codeless -- --debug-panic`.)
- [x] Running `cl` as the direct command of a zellij pane
      (`zellij run -- …/codeless idea-review.md`), Ctrl-Z does nothing
      instead of freezing the pane (the refusal message arrives with
      milestone 2's messages). Inferred from research; this is its
      first check on a real zellij.

## 4. Safety

- [x] `cl fixtures/hostile/escape-sequences.txt` shows `^[` forms and
      replacement characters; the window title, colours and cursor
      are not changed by the file.
- [x] `cl idea-review.md | head` prints plain text (no escape codes)
      and exits.

## Notes

(Write failures and impressions here; they feed the phase-1 review.)
