# Terminal queries

As a user on a remote machine
I want codeless to ask my terminal what it supports and upgrade
smoothly when the answer arrives
so that I get the best rendering my actual terminal allows, even
through a multiplexer that answers slowly.

## Refinement

* One query batch, sent once, after the first frame has already
  rendered from `env-caps`'s `Caps`: DA1, DA2, XTVERSION, kitty `CSI ?
  u`, DECRQM for synchronised output (2026) and any OSC colour queries
  in use (10, 11, 4). DA1 is the fence: its reply marks "no more
  replies are coming for this batch".
* A hard deadline of 1000 ms, configurable, after which whatever
  replied is used and whatever did not keeps its environment-derived
  value. `--no-query` skips the batch entirely and keeps
  `env-caps`'s values.
* Replies are read and parsed continuously, not just during the
  query window: a reply that arrives after the deadline, or after the
  UI has moved on, is still parsed and discarded, never handed to the
  key-input path as if it were typed text. Input is drained
  (non-blockingly, briefly) before the process exits, so a trailing
  reply cannot leak into the shell after codeless quits.
* Through zellij, colour queries are forwarded to the real host and
  take a full network round trip — zellij issue 5606 reports 20 to
  40 ms per query and stalls (`[V]`). The batch must not serialise
  these one at a time; they go out together and are matched to
  replies by content, not by send order.
* A negative XTGETTCAP reply for `RGB` or `Tc` must not be read as "no
  true colour": zellij answers negatively for almost everything
  (`[V]` `grid.rs`), so XTGETTCAP is not used as a truecolor signal at
  all here; colour depth comes from the detection order in
  `colour-detection`, not from this query.
* This story owns sending the batch, matching replies and applying a
  timeout; it does not decide what any individual field becomes —
  that is `colour-detection` and `background-detection`, both of
  which call into this engine for their specific queries.

## Acceptance criteria

- [ ] Harness test: feeding DA1's reply immediately upgrades `Caps`
      before the 1000 ms deadline.
- [ ] Harness test: feeding no reply at all leaves `Caps` exactly as
      `env-caps` produced it, once the deadline passes.
- [ ] Harness test: replies fed one byte at a time (fragmented,
      simulating a slow link) are still parsed correctly.
- [ ] Harness test: a reply fed after the deadline is parsed and
      discarded, and never appears as a keystroke in the running
      session.
- [ ] `--no-query` skips the batch: harness test shows no query bytes
      written to the PTY when the flag is set.
- [ ] Harness test: input is drained on exit — bytes written to the
      PTY master immediately before quitting do not appear on the
      shell's stdin after codeless exits.

## Execution notes

* **Crates:** codeless-term.
* **Commands:** term.caps (query results now included; `--no-query`
  flag on the CLI).
* **Depends on:** term/milestone-1.
* **Model:** opus.
