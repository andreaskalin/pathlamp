# PuTTY is recognised, and a copy there does not claim to have worked

As a reader who logs in with PuTTY
I want a copy to say that PuTTY cannot take it, and what to do instead
so that I do not find the clipboard empty after "copied".

## Refinement

* **Andreas, 2026-12-30** (through the session that led the demos): yes to the story. Not in 0.3; he tries it in a real PuTTY when it is built (his answers, 2026-12-30).
* **Today**, by reading: nothing names PuTTY. Its default `TERM` is `xterm`: 16 colours unless a query raises it, and `osc52` is false because nobody vouched for it, not as a known lack (`crates/pathlamp-term/src/caps.rs`), so a copy over ssh writes OSC 52 and says so.
* **To check first, in PuTTY's own source and a real PuTTY** (all of it from memory): it has no OSC 52; it draws 256 colours, and true colour from 0.71; it does not answer XTVERSION; its answer to DA2 is `CSI > 0 ; 136 ; 0 c`. DA2 is in the first batch of queries already, so nothing new would be asked. ENQ is not used: its answer is configurable and would land in the input.
* **If DA2 tells it apart:** `osc52` is a known lack, as for VTE (`vte_drops_osc52`), and the colour depth is what it draws. What the environment or an option says still wins as it does for the others. Which other programs give the same DA2 answer (KiTTY, the fork of PuTTY, and old xterm) is looked up, and what a wrong guess would cost them.
* **Through tmux or zellij** the answer is the multiplexer's: nothing changes there.
* **If it cannot be told apart safely:** the documentation is the story: `--color 256` or the terminal-type string `xterm-256color`, and the note on copying.
* The refusal is the existing 1004 `clip.osc52_unsupported`; its message says what to do: mark with Shift and the mouse, or `M` and the mouse.

⚠️ Andreas: a try in a real PuTTY, on his Windows laptop; he has said yes.

## Acceptance criteria

- [ ] With PuTTY's answers on a pseudo-terminal: `pathlamp caps` shows no OSC 52 and the right colours; `y` over ssh writes no OSC 52 and says what to do. An override of either wins.
- [ ] Without such an answer, and for xterm of today, everything is as before.
- [ ] `docs/configuration.md` has a part on PuTTY; the lists of terminals name it.
- [ ] Tried in a real PuTTY, with its version noted here.

## Execution notes

* **Crates:** pathlamp-term, pathlamp (the message). One implementer, test-first, and a fresh reviewer.
* **Points:** 2. **Model:** sonnet.
