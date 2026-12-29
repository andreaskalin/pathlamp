# Terminal set-up

This guide tells you what to set, and where, so that clipboard and
colour work in pathlamp over your own chain of programs. It is
organised by layer: kitty, the VTE terminals (Ptyxis, GNOME Terminal),
Windows Terminal, ssh and et, zellij, tmux, mosh. For how pathlamp uses each setting, see [configuration.md](configuration.md)
(sections "Clipboard", "Hyperlinks", "Colour", "Mouse").

Every claim about a version, a default or a limit comes from
[research/terminal-compatibility.md](research/terminal-compatibility.md),
and keeps its mark there: **[V]** verified from a primary source,
**[I]** inferred from reading source, not tested, **[U]** could not be
verified. A claim marked unverified here is unverified there too. Two
sections are exceptions, and say what was tried: the one on the VTE
terminals, whose claims come from VTE's own source, versions 0.52.0 and
0.84.3, and the one on Windows Terminal, whose claims come from
Microsoft's documentation, release notes and source.

Terms used below: a *multiplexer* (tmux, zellij) is a program that
runs inside your terminal and shows several panes in it. *OSC 52* is
the escape sequence a program writes to ask the terminal to set the
clipboard; it travels in the normal output, so it works over a remote
connection. *OSC 8* is the escape sequence that makes text a clickable
link. *Truecolour* means 24-bit colour.

## The chain this guide is built for

The project is built and tested for this chain:

    kitty  ->  et  ->  zellij  ->  bash  ->  pathlamp

kitty is your terminal on your own machine. et (Eternal Terminal) is
the connection to the remote host. zellij runs on the remote host.
pathlamp runs in a pane. Other chains are covered by the same
sections: take the layers you have.

## Check what pathlamp sees

Before you change anything, ask pathlamp. Run these in the pane where
you will read files.

    pathlamp caps
    pathlamp ctl clip.policy

`pathlamp caps` prints one line per capability, as `name: value
(source)`. The source says where the value came from: `env` (from
`TERM`, `COLORTERM` and other variables), `override` (a flag or an
option), `default` or `query` (the terminal's own reply). Look at four
lines:

* `color:` the colour depth (`none`, `16`, `256` or `rgb`).
* `osc52:` whether a copy can go by OSC 52.
* `osc8:` whether links are written as hyperlinks.
* `mouse:` whether the terminal reports the mouse.

`images:` (`none` or `kitty`, the kitty graphics protocol) and
`cell_size:` (the size of a cell in pixels) come from the terminal's
own replies alone. `pathlamp caps` asks the terminal nothing and shows
`none` and `null`; `pathlamp ctl term.caps` shows what a running viewer
was told. Inside tmux and GNU screen nothing is asked about pictures,
so there they stay as they are.

`pathlamp ctl clip.policy` needs a running viewer in the same session.
It prints the policy and the mechanism a copy will use now, for
example `{"mechanism":"osc52+native","policy":"auto"}`. Test it with a
copy and paste:

    pathlamp ctl clip.copy text=hello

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

Two things the table does not say. First, pathlamp itself writes no
OSC 8 inside tmux, because it cannot tell whether tmux passes them on
([configuration.md](configuration.md), "Hyperlinks"). Second, a chain
is as good as its weakest layer: take the lowest cell in a column per
row.

## kitty

Nothing to set for clipboard writes. kitty's default `clipboard_control`
allows a program to write the clipboard, and asks you before a program
reads it. The exact defaults of kitty 0.49 are unverified [U], so this
guide states the behaviour and no default value. pathlamp never reads
the clipboard, so the question is never asked.

Colour: kitty sets `TERM=xterm-kitty`. pathlamp knows that name and
uses truecolour, with or without `COLORTERM` (research, section 5).
Hyperlinks (OSC 8) work in kitty. `file://` links to files on a remote
host will not open on your machine [I].

## Ptyxis, GNOME Terminal and other VTE terminals

Ptyxis, GNOME Terminal, Tilix and others draw with the same library,
VTE, and call themselves `TERM=xterm-256color`, as many terminals do.
pathlamp recognises them by the variable `VTE_VERSION`, which VTE sets;
`pathlamp caps` then shows the source `env`. Where the variable is
missing (ssh does not pass it on), the viewer goes by the terminal's own
reply when asked for its name, which the oldest versions do not give.
Only a running viewer asks, so there `pathlamp caps` shows a plain
xterm, and `pathlamp ctl term.caps` shows what the viewer knows, with
the source `query`. Inside tmux, screen or zellij neither counts.

**What works, from VTE 0.52 (2018) on:** italics, strikethrough, curly
underline and hyperlinks (OSC 8), with nothing to set. An older VTE is
treated as a plain xterm, except for copying by OSC 52 (below). To see which one you have, run
`echo $VTE_VERSION` on your own machine: `8403` is 0.84.3. Written by
hand in Ptyxis with VTE 0.84.3, italics, struck text and a hyperlink (it
gets a dotted underline) were seen to work; the rest of this section is
read from the source and not tried.

**Colour** is truecolour on your own machine, where `COLORTERM` says so.
Over ssh you may see `color: 256 (env)`; the next section says what to
do.

**Copying on your own machine** goes through the desktop's clipboard
program, so install `wl-copy` (Wayland), or `xclip` or `xsel` (X11).

**Copying over ssh does not reach your clipboard.** Such a copy goes by
OSC 52, and VTE reads that sequence and does nothing with it (0.84.3;
VTE issue 2495 asks for it). So where pathlamp knows the terminal is
VTE, it refuses the copy, sends nothing and tells you. `pathlamp caps`
then shows `osc52: false (env)`, and `pathlamp ctl term.caps` the source
`query` where the reply told. A later VTE that lists OSC 52 among what
it can do gets the copy.
So does a terminal started from a VTE one, which inherits `VTE_VERSION`,
once its reply names it as something else.

With the policy `osc52+native` the native program still copies.

If there is a display, or on macOS or Windows without ssh, the message
says to set `clipboard=native`: use
`--set clipboard=native`, or `clipboard = "native"` in the
configuration file. With `ssh -X` that is the clipboard of your own
machine; on the desktop of a remote machine it is that machine's.
Without a display, or over ssh to a Mac or a Windows machine, whose
native program writes that machine's clipboard, do this instead:

* Hold `Shift` and drag over the text, then copy with the terminal's own
  menu or key. This takes what is on the screen, line numbers and frames
  included.
* Or read the file from a terminal that takes OSC 52, such as kitty.

**Mouse.** pathlamp gets the clicks, the drags and the wheel. With
`Shift` held, a drag is the terminal's own selection, and a click with
the right button opens the terminal's menu. The key `M` releases the
mouse, so that you can select without `Shift`; press `M` again to take
it back.

## Windows Terminal

This is about pathlamp as a Windows program, started from PowerShell or
cmd. In WSL pathlamp is a Linux program, and goes by `TERM` as on Linux.
What is said here about pathlamp was tested by programs in a Windows
pseudo-console, except where it says that it is not tested. By hand it
was tried in Windows Terminal on Windows 11: scrolling with keys and the
wheel, a click, a resize, a search for a word with `å`, `ä` or `ö`,
marking with the mouse and copying, following links, an editor and
back, Ctrl-C, Ctrl-Break and quitting. No other terminal was tried on Windows.

**Your configuration** is `%APPDATA%\pathlamp\config.toml`, the same
file from PowerShell, `cmd` and Git Bash (see
[configuration.md](configuration.md#on-windows)).

**There is nothing to set.** Windows sets neither `TERM` nor a locale,
so pathlamp asks the console itself whether it processes escape
sequences. If it does, `pathlamp caps` shows `color: rgb (env)`,
`mouse: true (env)` and `glyphs: unicode (env)`. A `TERM` you set
yourself is believed instead, and `NO_COLOR`, `COLORTERM`, a locale and
the flags count as elsewhere.

**Italics, strikethrough and hyperlinks (OSC 8)** are used where the
variable `WT_SESSION` is set, which Windows Terminal does in the shells
it starts. It draws all three from version 1.6 on. When Windows opens
Windows Terminal by itself for a program (as the default terminal), the
variable is missing, and pathlamp does without the three.

**Links to files** are not hyperlinks on Windows, only web and mail links
are: Windows Terminal opens what you click through Windows, which may run
a program or contact a server. Follow a link to a file in pathlamp, with
a key, a hint or a click. Windows Terminal also finds addresses by
itself: a `file://` address that is written out in the text can be
clicked, whatever pathlamp does. `"experimental.detectURLs": false` in
Windows Terminal's settings turns that off (read in its source, not
tested).

**Paths** are shown, copied and given to your editor as you write them,
`C:\work\a.md`. Only where Windows might not find the same file by that,
they keep the form that begins with `\\?\`: a path over 259 characters, a
name such as `aux.md`, and a name that ends in a dot or a space.

**Copying** on your own machine goes through `clip.exe`, which is part
of Windows.

**The editor** is Notepad when nothing else is set. Notepad on Windows 11
opens the file in a tab: the viewer is back when you close that tab, and
the rest of Notepad can stay open. Until then the terminal shows the
shell's screen, and you change back to its window yourself.

**Mouse.** pathlamp gets the clicks, the drags and the wheel. With `Shift` held, a drag is Windows Terminal's own selection.
The key `M` releases the mouse, so that you can select without `Shift`;
press `M` again to take it back.

**Keys.** There is no suspending on Windows: `Ctrl-Z` says so and the
viewer goes on. `Ctrl-Space` does not reach pathlamp. `Ctrl-Break` ends
pathlamp, with the exit status 130, and gives the console back first, as
closing the window does. While a program that pathlamp started has the
terminal, `Ctrl-C` and `Ctrl-Break` are that program's.

**The window title** is the shell's again when pathlamp ends.

**Other consoles.** The older console window is best effort. One that
does not process escape sequences gets no viewer, only a line that says
so, and `pathlamp render FILE` prints plain text there.

## ssh and et

Both pass the terminal's byte stream through without change, so there
is nothing to set for OSC 52 or OSC 8 [V: research, sections 0 and 4].

**Colour.** et forwards `TERM`, and uses `xterm-256color` if it is
unset. It does not forward `COLORTERM` (no forwarding found in the et
7.0.0 source files read) [V for the files read]. So on the remote host
pathlamp decides colour from `TERM`. With kitty, `TERM=xterm-kitty`
arrives and `pathlamp caps` shows `color: rgb (env)`. If your terminal
sends another name, you may see `color: 256 (env)`. To get truecolour
anyway, do one of these:

    pathlamp --color=rgb FILE
    export COLORTERM=truecolor     # in .bashrc on the remote host

Both are safe: the flag is for one run, the variable is for your own
shell. Use them only if your terminal does truecolour.

**Clipboard.** On the remote host, pathlamp's `auto` policy treats a
Unix session with no `DISPLAY` or `WAYLAND_DISPLAY` as remote, and then
copies by OSC 52. This also covers et and mosh, which are not known to
set `SSH_CONNECTION` [U: whether et sets it is still to be checked on a
real et session]. If `clip.policy` shows another mechanism than
`osc52`, name it: `pathlamp --set clipboard=osc52`, or `clipboard =
"osc52"` in your configuration file.

**Mouse.** pathlamp asks the terminal for modes 1000, 1002 and 1006
only, never 1003, because 1003 reports every movement and floods a
slow link (research, section 3).

## zellij

Run **zellij 0.45.1 or later** on the remote host. Reasons:

* Focus events on attach were fixed in 0.45.1 (#5527) [V]. This
  matters when you reattach to a session after a dropped connection.
* Kitty graphics arrived in 0.45.0 (PR #5428) [V]. pathlamp draws
  formulas and shows the images of a markdown document with them; in an older
  zellij both are text.
* Zellij fixed fragmented input on slow ssh connections in 0.45.0
  (#5320) [V].

The smoke tests of this project run with zellij 0.45.1.

**Leave `copy_command` unset** in the zellij configuration on the
remote host. If it is set, zellij runs that command on the remote host,
and the text never reaches your clipboard. Unset, zellij passes OSC 52
on to your terminal [V]. pathlamp cannot detect this setting.

**Clipboard read** is off by default since zellij 0.45.0
(`dangerously_enable_paste_buffer_read`) [V]. pathlamp never reads the
clipboard, so leave it off.

**What pathlamp does inside zellij.** A copy goes two ways
(`osc52+native`): OSC 52 to your terminal, and the native clipboard
program on the remote host if a display is set there. The reason: a
pane gets the environment of the moment the session was started, not
of the terminal attached now, so pathlamp cannot know where you sit
([configuration.md](configuration.md), "Clipboard"). Over et with no
display on the remote host, the copy is OSC 52 alone.

**Mouse.** zellij forwards the mouse to a pane that asks for it, with
pane-relative coordinates [V]. zellij uses `Ctrl` with the wheel for
resizing panes, so pathlamp never binds it. The key `M` in pathlamp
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
  OSC 52 from programs in a pane, so a copy in pathlamp would reach
  nothing. `on` lets it through [V]. tmux 3.5 and later pass the
  selection parameter on; 3.6 also works in popups [V: tmux CHANGES].
* The `terminal-features` line: tmux does not know the outer terminal
  does truecolour unless told (`RGB`). Without it you get 256 colours
  [V: research, section 5; matrix: C].

Other things to know:

* **Size.** An OSC 52 copy through tmux is limited to about 32 KB. This
  is unverified [U, secondary source]. pathlamp itself copies at most
  74 994 bytes at once.
* **Hyperlinks.** pathlamp writes no OSC 8 inside tmux (it cannot tell
  whether tmux passes them on). tmux itself supports OSC 8 since 3.2
  [V: tmux CHANGES].
* **Mouse.** pathlamp's mouse works inside tmux without `mouse on`
  (matrix); `mouse on` is for tmux's own use of the mouse.
* **Version.** The smoke tests of this project run with tmux 3.5a in CI.

## mosh

mosh carries the terminal stream by its own protocol, so it changes
what arrives. Facts for mosh 1.4.0, still the latest release in 2026
[V]:

* **Clipboard write is partial.** mosh passes on only the form
  `52;c;...`, which is what pathlamp writes. An empty selection
  parameter is dropped. A copy identical to the last one is not sent
  again (#1090), so a text you have since replaced in the clipboard does
  not come back by copying it again [V].
* **Clipboard read is not supported.** pathlamp does not read, so this
  does not matter to it.
* **Hyperlinks (OSC 8) are not in 1.4.0.** They are only in master [V].
* **Strikethrough, faint and undercurl** are not supported [V]. pathlamp
  does not depend on them.
* **Truecolour** works [V].

Because of these limits, this guide makes no claim that the clipboard
works the same through mosh as elsewhere. mosh is not in this
project's CI; this section is traced to the research (section 4 and the
matrix) and not tested.

## If it still does not work

1. Run `pathlamp caps` and look at the `source` of the line that is
   wrong. A value with source `env` can be overridden with a flag.
2. Run `pathlamp ctl clip.policy policy=osc52` to try another
   mechanism without a restart ([configuration.md](configuration.md),
   "Clipboard").
3. Release the mouse with `M` and use the selection of your terminal or
   multiplexer.
