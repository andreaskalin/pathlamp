# Copying through the terminal

As a user on a remote machine
I want to copy text on a remote host and have it land in my local
clipboard
so that I can pull a snippet from a file I'm viewing over ssh straight
into a local editor or chat window.

## Refinement

* `clip.copy text="…"` (layer 1) emits `ESC ] 52 ; c ; <base64> ESC \`
  — always with the explicit `c` selection parameter. mosh drops an
  empty selection parameter, so never omit it, even when the terminal
  in use does not require it.
* Size cap at about 74 KB of text (the xterm convention of 100 000
  bytes per sequence, base64-decoded is roughly 74 994 bytes). Above
  the cap, `clip.copy` reports an error (code 1003, not permitted) by
  default rather than silently truncating; a `truncate=true` parameter
  opts into truncating instead, with the result stating how much was
  sent.
* The payload must be valid UTF-8: codeless documents already are
  (sanitised on read), but any text passed to `clip.copy` from a
  script is validated the same way, so a caller cannot smuggle
  arbitrary bytes into the escape sequence.
* zellij decodes and re-emits OSC 52 to the host terminal; if the
  remote zellij configuration sets `copy_command`, that command runs
  *on the remote host* instead of reaching the local clipboard and is
  therefore useless over et or ssh. This is not something codeless
  can detect or fix; it is recorded in user-facing documentation
  (setup docs, not this story's code) as a known trap.
* Only one clipboard path may write at a time. This story only emits
  OSC 52; deciding whether OSC 52 or the native clipboard is used for
  a given `clip.copy` call is `clipboard-policy`'s job, not this
  story's — this story implements the OSC 52 mechanism in isolation
  and is exercised directly through the `clipboard = osc52` policy
  value.
* Out of scope: reading the clipboard (OSC 52 read is disabled by
  default in zellij since 0.45.0, `[V]`, and is not attempted here).

## Acceptance criteria

- [x] `clip.copy text="hello"` writes `ESC ] 52 ; c ; <base64("hello")>
      ESC \` to the terminal, verified byte-for-byte by the harness.
- [x] `clip.copy` with 70 KB of text writes it in one OSC 52 sequence
      without truncation.
- [x] `clip.copy` with text above the 74 KB cap and no `truncate`
      parameter returns error code 1003 and writes nothing to the
      terminal.
- [x] `clip.copy` with text above the cap and `truncate=true` writes a
      truncated payload and reports the number of bytes actually
      sent.
- [x] `clip.copy` is reachable through `codeless ctl clip.copy
      text=hello` against a headless session.
- [x] The selection parameter in the emitted sequence is always `c`,
      verified by the harness for both short and near-cap-size text.

## Execution notes

* **Crates:** codeless-term, codeless-platform (clipboard), codeless-core
  (command registration).
* **Commands:** clip.copy.
* **Depends on:** term/milestone-2.
* **Model:** sonnet.
