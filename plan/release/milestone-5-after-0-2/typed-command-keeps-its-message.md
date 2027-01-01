# A command typed at the prompt keeps its message

As a reader who types a command
I want to see what it says
so that I know that it was done.

## Refinement

* Found 2026-12-30 by the review of enter-on-an-image-says-what-it-is (markdown 6), and tried; older than that story.
* The viewer clears the message line after a key whose last command said nothing (`FrontEnd::keys_ran`, pathlamp-tui `front_end.rs`). For a typed command the last one is `prompt.accept`, so the message of the command itself is cleared before it is drawn.
* Seen with `:view.follow` on a link to the network ("copied: …" is missing; the copy is made), with `:view.follow` on an image, and with `:sel.yank target=line` ("copied N bytes" is missing). The keys for the same commands show it.
* What a typed command says stays as after its key: until the next key. Its errors are shown today and stay so. Which messages a search or another prompt leaves is not changed.
* Not tried: the question of `nav.external_open = "ask"` after a typed command. It is to be tried first; if it is lost too, that is the worst of it.

## Acceptance criteria

- [x] `:view.follow` on an external link, with each value of `nav.external_open`, shows what `enter` shows.
- [x] `:view.follow` on an image, and `:sel.yank target=line`, show what their keys show.
- [x] The next key clears it; a typed command that says nothing leaves no older message.
- [x] The error of a typed command is shown as before.

## Execution notes

* **Crates:** pathlamp-tui.
* **Depends on:** nothing; the image part on enter-on-an-image-says-what-it-is.
* **Commands:** none new.
* **Points:** 1.
* **One implementer**, test-first (P129).
* **Model:** sonnet.

## Verification

* 2026-12-31. Red `6737b000c`. Reviewed: errors, commands that say nothing, typed commands that open a prompt, and lines fed by a script are as before.
