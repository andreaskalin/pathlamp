# Terminal set-up

This guide tells you what to set, and where, so that clipboard and
colour work in codeless over your own chain of programs. It is
organised by layer: kitty, ssh and et, zellij, tmux, mosh. For how
codeless uses each setting, see [configuration.md](configuration.md)
(sections "Clipboard", "Hyperlinks", "Colour", "Mouse").

Every claim about a version, a default or a limit comes from
[research/terminal-compatibility.md](research/terminal-compatibility.md),
and keeps its mark there: **[V]** verified from a primary source,
**[I]** inferred from reading source, not tested, **[U]** could not be
verified. A claim marked unverified here is unverified there too.

Terms used below: a *multiplexer* (tmux, zellij) is a program that
runs inside your terminal and shows several panes in it. *OSC 52* is
the escape sequence a program writes to ask the terminal to set the
clipboard; it travels in the normal output, so it works over a remote
connection. *OSC 8* is the escape sequence that makes text a clickable
link. *Truecolour* means 24-bit colour.

## The chain this guide is built for

The project is built and tested for this chain:

    kitty  ->  et  ->  zellij  ->  bash  ->  codeless

kitty is your terminal on your own machine. et (Eternal Terminal) is
the connection to the remote host. zellij runs on the remote host.
codeless runs in a pane. Other chains are covered by the same
sections: take the layers you have.

## Check what codeless sees

Before you change anything, ask codeless. Run these in the pane where
you will read files.

    codeless caps
    codeless ctl clip.policy

`codeless caps` prints one line per capability, as `name: value
(source)`. The source says where the value came from: `env` (from
`TERM`, `COLORTERM` and other variables), `override` (a flag or an
option), `default` or `query` (the terminal's own reply). Look at four
lines:

* `color:` the colour depth (`none`, `16`, `256` or `rgb`).
* `osc52:` whether a copy can go by OSC 52.
* `osc8:` whether links are written as hyperlinks.
* `mouse:` whether the terminal reports the mouse.

`codeless ctl clip.policy` needs a running viewer in the same session.
It prints the policy and the mechanism a copy will use now, for
example `{"mechanism":"osc52+native","policy":"auto"}`. Test it with a
copy and paste:

    codeless ctl clip.copy text=hello

If `hello` does not arrive in your clipboard, go to the section of the
layer that is in your chain.

## What survives the chain

Y works, C needs configuration, P partial, N no. This is copied from
the "Compatibility matrix" of the research (columns kitty, et in
kitty, tmux 3.7, zellij 0.45, mosh 1.4.0), not restated from memory.
If a cell is unclear, read the research.

| Feature | kitty | et in kitty | tmux 3.7 | zellij 0.45 | mosh 1.4.0 |
|---|---|---|---|---|---|
| Truecolour | Y | Y (`COLORTERM` not forwarded) | C (`RGB` feature) | Y | Y |
| OSC 52 write | Y | Y | C (`set-clipboard on`) | Y | P (`c` only) |
| OSC 8 hyperlinks | Y | Y | C/Y | Y | N (master only) |
| SGR mouse | Y | Y | Y (`mouse on`) | Y | Y |

Two things the table does not say. First, codeless itself writes no
OSC 8 inside tmux, because it cannot tell whether tmux passes them on
([configuration.md](configuration.md), "Hyperlinks"). Second, a chain
is as good as its weakest layer: take the lowest cell in a column per
row.

## kitty

Nothing to set for clipboard writes. kitty's default `clipboard_control`
allows a program to write the clipboard, and asks you before a program
reads it. The exact defaults of kitty 0.49 are unverified [U], so this
guide states the behaviour and no default value. codeless never reads
the clipboard, so the question is never asked.

Colour: kitty sets `TERM=xterm-kitty`. codeless knows that name and
uses truecolour, with or without `COLORTERM` (research, section 5).
Hyperlinks (OSC 8) work in kitty. `file://` links to files on a remote
host will not open on your machine [I].

## ssh and et

Both pass the terminal's byte stream through without change, so there
is nothing to set for OSC 52 or OSC 8 [V: research, sections 0 and 4].

**Colour.** et forwards `TERM`, and uses `xterm-256color` if it is
unset. It does not forward `COLORTERM` (no forwarding found in the et
7.0.0 source files read) [V for the files read]. So on the remote host
codeless decides colour from `TERM`. With kitty, `TERM=xterm-kitty`
arrives and `codeless caps` shows `color: rgb (env)`. If your terminal
sends another name, you may see `color: 256 (env)`. To get truecolour
anyway, do one of these:

    codeless --color=rgb FILE
    export COLORTERM=truecolor     # in .bashrc on the remote host

Both are safe: the flag is for one run, the variable is for your own
shell. Use them only if your terminal does truecolour.

**Clipboard.** On the remote host, codeless's `auto` policy treats a
Unix session with no `DISPLAY` or `WAYLAND_DISPLAY` as remote, and then
copies by OSC 52. This also covers et and mosh, which are not known to
set `SSH_CONNECTION` [U: whether et sets it is still to be checked on a
real et session]. If `clip.policy` shows another mechanism than
`osc52`, name it: `codeless --set clipboard=osc52`, or `clipboard =
"osc52"` in your configuration file.

**Mouse.** codeless asks the terminal for modes 1000, 1002 and 1006
only, never 1003, because 1003 reports every movement and floods a
slow link (research, section 3).

## zellij

Run **zellij 0.45.1 or later** on the remote host. Reasons:

* Focus events on attach were fixed in 0.45.1 (#5527) [V]. This
  matters when you reattach to a session after a dropped connection.
* Kitty graphics arrived in 0.45.0 (PR #5428) [V]. codeless does not
  show images yet; this is for later.
* Zellij fixed fragmented input on slow ssh connections in 0.45.0
  (#5320) [V].

The smoke tests of this project run with zellij 0.45.1.

**Leave `copy_command` unset** in the zellij configuration on the
remote host. If it is set, zellij runs that command on the remote host,
and the text never reaches your clipboard. Unset, zellij passes OSC 52
on to your terminal [V]. codeless cannot detect this setting.

**Clipboard read** is off by default since zellij 0.45.0
(`dangerously_enable_paste_buffer_read`) [V]. codeless never reads the
clipboard, so leave it off.

**What codeless does inside zellij.** A copy goes two ways
(`osc52+native`): OSC 52 to your terminal, and the native clipboard
program on the remote host if a display is set there. The reason: a
pane gets the environment of the moment the session was started, not
of the terminal attached now, so codeless cannot know where you sit
([configuration.md](configuration.md), "Clipboard"). Over et with no
display on the remote host, the copy is OSC 52 alone.

**Mouse.** zellij forwards the mouse to a pane that asks for it, with
pane-relative coordinates [V]. zellij uses `Ctrl` with the wheel for
resizing panes, so codeless never binds it. The key `M` in codeless
releases the mouse, so that zellij's own selection (and
`copy_on_select`) can be used; press `M` again to take it back. Holding
`Shift` while you drag gives kitty's own selection, but across the
whole zellij screen, frames and other panes included [I].

**Hyperlinks.** zellij's `osc8_hyperlinks` is true by default on the
main branch, but its documentation page said false; set it, so the
installed version cannot surprise you [V].

A minimal `config.kdl` fragment for the remote host
(`~/.config/zellij/config.kdl`):

<!-- config.kdl -->
```kdl
// Pass hyperlinks (OSC 8) through to the terminal.
osc8_hyperlinks true
// copy_command is not set on purpose: zellij then copies by OSC 52,
// to the terminal you sit at.
```

## tmux

Put this in `~/.tmux.conf` on the machine where tmux runs:

<!-- tmux.conf -->
```
# Pass a program's OSC 52 on to the outer terminal. The default,
# "external", discards it when it comes from a program in a pane.
set -s set-clipboard on
# Tell tmux that the outer terminal does truecolour. Change the name
# to your terminal's TERM if it is not kitty.
set -as terminal-features ',xterm-kitty:RGB'
```

Why each line:

* `set -s set-clipboard on`: the default is `external`, which discards
  OSC 52 from programs in a pane, so a copy in codeless would reach
  nothing. `on` lets it through [V]. tmux 3.5 and later pass the
  selection parameter on; 3.6 also works in popups [V: tmux CHANGES].
* The `terminal-features` line: tmux does not know the outer terminal
  does truecolour unless told (`RGB`). Without it you get 256 colours
  [V: research, section 5; matrix: C].

Other things to know:

* **Size.** An OSC 52 copy through tmux is limited to about 32 KB. This
  is unverified [U, secondary source]. codeless itself copies at most
  74 994 bytes at once.
* **Hyperlinks.** codeless writes no OSC 8 inside tmux (it cannot tell
  whether tmux passes them on). tmux itself supports OSC 8 since 3.2
  [V: tmux CHANGES].
* **Mouse.** codeless's mouse works inside tmux without `mouse on`
  (matrix); `mouse on` is for tmux's own use of the mouse.
* **Version.** The smoke tests of this project run with tmux 3.5a in CI.

## mosh

mosh carries the terminal stream by its own protocol, so it changes
what arrives. Facts for mosh 1.4.0, still the latest release in 2026
[V]:

* **Clipboard write is partial.** mosh passes on only the form
  `52;c;...`, which is what codeless writes. An empty selection
  parameter is dropped. A copy identical to the last one is not sent
  again (#1090), so a text you have since replaced in the clipboard does
  not come back by copying it again [V].
* **Clipboard read is not supported.** codeless does not read, so this
  does not matter to it.
* **Hyperlinks (OSC 8) are not in 1.4.0.** They are only in master [V].
* **Strikethrough, faint and undercurl** are not supported [V]. codeless
  does not depend on them.
* **Truecolour** works [V].

Because of these limits, this guide makes no claim that the clipboard
works the same through mosh as elsewhere. mosh is not in this
project's CI; this section is traced to the research (section 4 and the
matrix) and not tested.

## If it still does not work

1. Run `codeless caps` and look at the `source` of the line that is
   wrong. A value with source `env` can be overridden with a flag.
2. Run `codeless ctl clip.policy policy=osc52` to try another
   mechanism without a restart ([configuration.md](configuration.md),
   "Clipboard").
3. Release the mouse with `M` and use the selection of your terminal or
   multiplexer.
