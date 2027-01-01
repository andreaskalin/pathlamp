# Configuration

pathlamp needs no configuration. Every option has a default, and a
missing file is not an error. A broken file never stops pathlamp from
starting: the problem is reported with file and line, and every other
source still applies. A configuration file is a regular file, or a link
to one; `/dev/null` is an empty one.

## Where values come from

Layers, later winning. The order is fixed.

1. Built-in defaults.
2. `base.toml` in the configuration directory.
3. Named profiles, `profiles/NAME.toml`, in the order given.
4. The user file, `config.toml`.
5. The `PATHLAMP` environment variable.
6. The command line: `--set NAME=VALUE`, `--profile NAME`, `--keys NAME`.
7. Runtime: `config.set` and `config.toggle`.

The configuration directory is `$XDG_CONFIG_HOME/pathlamp`, or
`~/.config/pathlamp`; on Windows it is
[`%APPDATA%\pathlamp`](#on-windows). `--config PATH` or
`PATHLAMP_CONFIG` names a different user file; the base file, the
profiles and everything else in the directory are then read from that
file's directory.

### On Windows

The configuration directory is `%APPDATA%\pathlamp`, usually
`C:\Users\you\AppData\Roaming\pathlamp`, and the user file is
`%APPDATA%\pathlamp\config.toml`. `XDG_CONFIG_HOME`, when it is an
absolute path (`D:\dir` or `\\server\share\dir`), comes before it.
`HOME` is not asked, so PowerShell, `cmd` and Git Bash read the same
file.

Where this page writes `~/.config/pathlamp/`, read
`%APPDATA%\pathlamp\` for a file of the configuration directory
(`$env:APPDATA\pathlamp\` in PowerShell, `"$APPDATA/pathlamp/"` in Git
Bash). In a `run` value `~/` is still your home directory, not the
configuration directory: write such a path in full.

## Files

TOML. Tables flatten to dotted option names, so these are the same:

```toml
view.wrap = false

[view]
wrap = false
```

The `profile` option, a name or a list of names, selects the profiles.
It is read from the base or the user file; a profile cannot select
another profile. `--profile NAME`, repeatable, replaces it. These are
configuration profiles, files of options; the key profile is another
thing, the option `keys.profile` (see Key bindings), and `--profile
emacs` does not choose the emacs keys.

What pathlamp keeps between sessions (the search history, bookmarks,
visited files) and the symbol index's cache are private to you: on
Unix the state and cache directories and their subdirectories are
mode 0700 and the files pathlamp writes there 0600, and a directory or
file left with wider permissions is tightened the next time pathlamp
writes to it. On Windows the files inherit the permissions of your
user profile.

Only a file of these that is missing is taken as empty. One that is
there and cannot be parsed (a full disk, another program, a newer
pathlamp's format) is copied to `<name>.json.damaged` before the file
is first written anew; an older one of that name stays, and the next is
`<name>.json.damaged.2`, then `.3`. The status line says so, with the
path, and `pathlamp run` says it on standard error. One that cannot be
read (no permission, an I/O error) is not written over: the
`bookmark.*` commands fail with error 1003 `fs.unreadable`, and for the
visited files and the search history, which are written by the way, the
status line or standard error says it. A write that fails (a full disk,
say) is told of in the same place, once for each file and reason; the
command succeeds and the session keeps what it could not write, and
adds it at the next write that succeeds. What another session has done
later goes first: a visit or a search is added at its own time, and a
bookmark change is given up when the file shows that the name has
changed since. Reading alone changes nothing.

Several sessions in one project share these lists. A command reads the
file anew, and a write adds only what its own session has done: a
bookmark set or deleted, a visit, a search. A session therefore shows
what another did at its next command; of one bookmark name set in two
sessions the last stands. (A change that could not be written is made
later all the same where the other session left the file as it was for
that name: set and deleted again, or set to the same path.) While a session writes, it holds a lock on
`bookmarks.lock`, `visited.lock` or `search-history.lock` in the state
directory. Another waits 50 ms for it at most and then writes without
it, as it does at once where the file system refuses locks (some network
home directories): two writes at the same moment may then lose one. The
lock files are empty and stay.

## Key bindings

The key profile is the option `keys.profile`: `vi` (the default),
`emacs` or `less`. Set it in `base.toml`, a configuration profile or
the user file (`keys.profile = "emacs"`, or `profile = "emacs"` under
`[keys]`), with `--keys emacs` (short for `--set keys.profile=emacs`,
and winning over it), or in a running session with `config.set` or
`keys.profile name=emacs`. `config.reload` follows a changed file. A name
that is not one of the three is reported with its file and line, and
the layer below stays. `PATHLAMP` has no flag for it.

Your own key bindings go in the user file under `[keys.<context>]`, one
`"key notation" = "command string"` entry each, over the key profile. The contexts are `document`, `toc`, `dir`, `results`,
`prompt`, `pick`, `hints`, `ask`, `select`, `help`, `cursor` (the
cursor mode, see Selecting with the keyboard), `record` (the record
view) and `link` (there is something to follow, see below). `pick` is on top of
`prompt` while a finder (files or headings) is open and falls through to it: it
binds `up` and `down` (and `ctrl-p` and `ctrl-n`) to the selection in
the list, where `prompt` binds them to the history.

```toml
[keys.document]
"ctrl-j" = "view.scroll unit=line count=5"
"g x" = "view.goto target=line value=1"
"ctrl-k" = ""             # an empty command unbinds the key
```

Under `keys`, a sub-table is a context and is not an option (the options
loader skips it); a plain value is an option, `keys.profile`. A key that does not parse, a command string
that does not parse and a command that does not exist are each reported
with the file and line (see Inspecting) and skipped; the other bindings
still apply.

A link selected with `view.goto target=link` stays selected until a
motion or a jump, also one that moves nothing; `view.clear_link` and
`search.clear` end it too. A scroll with `keep_selection`, which is what
the wheel does, leaves it.

`link` is in effect in the document while `view.follow` has something to
follow: a selected link of which something is on the screen (one above,
below or beside it is not), or, with none selected, the entry on the
cursor's line of a list of results or of a directory. In every profile a
selected link that is out of sight counts as none: `view.follow` then
opens the entry on the cursor's line of a list, and elsewhere has nothing
to follow.
In a pane, the help, the cursor mode, the record view and with a
selection it is not. The less profile binds `enter` there, so that it
follows a link or opens an entry, and is a line down everywhere else.
The vi and emacs profiles bind nothing in `link`; what you bind there
wins over `document` while there is something to follow:

```toml
[keys.link]
"o" = "view.follow"
```

With a selection in the record view or in the help, `select` is asked
first, then `record` or `help`, then `document`.

A context that falls through to `document` (`toc`, `dir`, `results`,
`select`, `help`, `cursor`, `record` and `link`) is asked first, and the innermost context
wins: at every key, the keys typed so far are looked up in the context,
and `document` is asked only if the context neither binds nor begins
them. So a key that begins a sequence there, `f` and a character in the
cursor mode, waits for the rest however long it takes, and never runs
`document`'s `f`; a key the context binds on its own runs at once,
though `document` has a longer sequence that begins with it. In the vi
help, `g ?` goes back, and `g g` is still the top, since the help binds
`g ?` and not `g g`. A binding of `document` hidden this way is not
listed for the inner context by `keys.effective`, and `keys.lint`
reports it as information. In one context a key that is both bound and
the start of a longer sequence still runs after the key timeout, 50 ms,
if nothing follows. `esc` is the exception where a built-in binding begins
a sequence with it, as in the less profile's document: there it runs at
once when pressed and still begins the sequences, yours among them, and a
key after it that goes on with none of them does what it does by itself.

A key that got its binding after version 0.2.2 takes nothing from a
sequence of your own that begins with it. These are `S` (send the
selection) in all three profiles, and `v`, `tab` and `shift-tab` in the
less profile, each in `document`. With `"S a"` under `[keys.document]`
and no `"S"` of your own, the shipped `S` gives way: it waits for the `a`
however long it takes, and `S` alone does nothing. To have both, bind the
key too: with `"S" = "view.send"` beside `"S a"`, `S` runs after the key
timeout if nothing follows. `keys.lint` lists each shipped key that gives
way, as information, and `keys.effective` no longer lists it. Every other
shipped key stays: with `"g s"` in the less profile, `g` alone is still
the first line, after the key timeout.

`pathlamp run keys.effective context=document` shows the
result, with `origin` `user` for yours; `format=markdown` gives the same
map as a cheat sheet, a table per context. The bindings are read when the
session starts, and again by `pathlamp ctl config.reload`, which
replaces the whole `user` layer: a binding removed from the file is gone,
a problem in the keys is one of the reload's `failures`, and a key
sequence half typed at that moment still completes against the bindings
it started with. Nothing watches the file; reloading is always explicit.

`f1` (also `g ?` in the vi profile, `h` and `H` in the less profile)
opens the help. Its first screen is a key sheet: the keys that work
where you opened it, one row per command with its first key and a short
label, in groups (move, search, links and history, panes, select, view,
session). Opened from the table of contents, the directory pane, a
result list or the cursor mode, the keys of that place come first; so do
those of `link` when there is something to follow and it has keys, as in
the less profile. The key shown is your own
binding when you made one, else the shortest way to type the command,
without a modifier where there is one, the profile's before the base
layer's. A key you bound to a command without a label is under `Other`.
The sheet stands in as many columns as the width allows, one per 26
columns and at most four, and is laid out again when the terminal is
resized. The sheet shows every group, however many entries there are; one
longer than the screen scrolls like any document. Each
key on the sheet is a link: click it, or press `f` and its hint, to jump
to its entry in the reference; `q` returns to the sheet.

Page down from the sheet to the reference, `All keys`: every binding in
effect, context by context, in the order of the first key without regard
to case, with every alias, the label the sheet shows, its command string,
what the command does and the layer it comes from. A context that falls
through to `document` ends with a line linking to its keys. The help is
read like any document: it scrolls, wraps at any width, and `/` searches
it.
From the directory pane, help first returns focus to the document, as
`esc` does.
While it is shown the keys resolve in the `help` context, which falls
through to `document`: there the help key and `q` go back to where you
were, so `q` quits only from outside the help. Bindings under
`[keys.help]` apply in the help alone. A selection made with the mouse
in the help has the `select` context before these, as in a document: the
copy key copies it and `esc` ends it.

A project search has keys of its own: `g /` in the vi and emacs
profiles, `esc /` in the less profile, opens the project prompt (`*`),
whose line is searched for in the project (`search.tree`), and `g n`
and `g p` (`esc n` and `esc p`) open the next and the previous match
without going back to the list of results.

The file finder is `g f` in the vi and emacs profiles and `esc f` in
the less profile (`prompt.open kind=files`): type a few characters of a
file's name, the files of the project that hold them in order are
listed above the prompt with the matched characters set apart,
`up` and `down` move the selection, `enter` opens the selected file as
a jump (`nav.back` returns) and `esc` leaves things as they were.

The heading finder is `g t` in the vi and emacs profiles and `esc t` in
the less profile (`prompt.open kind=headings`): the same prompt and
list over the headings of the document you are reading (the
definitions, in a source file), with the heading you are under
selected. `enter` goes to the selected heading as a jump (`nav.back`
returns) and `esc` leaves things as they were.

Your terminal's paste (`ctrl+shift+v`, a middle click) goes into the
prompt that is open (`/`, `:`, a finder) as if typed, as
`prompt.edit action=insert`. It goes in as one line: each line break
becomes a space, and control characters (tab among them), bidi
controls and tag characters are left out.
At most 64 KiB goes in; a longer paste, however long, is cut there
(pathlamp keeps no more of it than that), and the status line says
`paste cut to 64 KiB`. With no prompt open a paste does nothing, except that it
ends a key sequence you had half typed (`g`, a paste, `g` is not `g g`).
This needs bracketed paste, which pathlamp turns on where the terminal
is known to have it: in a terminal where it is off (the Linux
console, a `vt` terminal, `TERM` unset), the terminal sends a paste as
typed keys, so the keys in it run as bindings and a line break in it
is Enter.

## The environment

`PATHLAMP` holds short flags in the manner of `LESS`: `PATHLAMP=-NS`.
The same letters are flags of the command line (`pathlamp -NS FILE`, or
`-N -S`, before or after the file), each standing for the assignment in
the table; they are the command-line layer, so they win over `PATHLAMP`
and over a `--set` before them.

| Flag | Sets |
|---|---|
| `-N` | `view.line_numbers = true` |
| `-S` | `view.wrap = false` |
| `-i` | `search.case = "smart"` |
| `-R` | `view.raw_control = true` (accepted for `less`; coloured input is shown in colour whatever it is) |
| `-F` | `term.quit_if_one_screen = true` (a file that fits one screen is printed and pathlamp exits) |
| `-X` | `term.alternate_screen = false` (no alternate screen: the last screen stays on the terminal when pathlamp quits, without its status line, as with `less -X`; a terminal without an alternate screen, such as `vt100`, always works this way; the option is read when pathlamp starts, so a `config.set` during a session applies from the next start) |

An unknown flag is reported once and skipped.

## Colour

`--color` says when to colour and at what depth:

| Value | Output to a terminal | Piped or redirected |
|---|---|---|
| `auto` (default) | the detected depth | no escape sequences |
| `always` | the detected depth, at least 16 colours | the same |
| `never` | no escape sequences | no escape sequences |
| `none`, `16`, `256`, `rgb` | that depth | that depth |

The detected depth comes from `NO_COLOR`, `COLORTERM` and `TERM`
(`pathlamp caps` shows it and where it came from). `NO_COLOR` (any
non-empty value) turns colour off but keeps the attributes: strong text
stays bold and links stay underlined. `always` beats both `NO_COLOR` and
a monochrome `TERM` such as `vt100`; `none` keeps the attributes without
colour, even when piped. So `pathlamp render README.md --color=always |
less -R` pages a coloured document, highlighted code included, and
`pathlamp render src/main.rs --color=always` colours a source file's
keywords, strings and comments. In the viewer, `always` is the detected depth and `never` is `none`.

The viewer colours code as an editor does: the code of a markdown
file's fenced blocks whose language is known, each token in its class's
style from the theme (`token.keyword`, `token.string`, `token.comment`
and the others). The document is shown at once without colour and the
colours come as the highlighting job delivers them, the lines around
what is on screen first; nothing waits for it, and the text, the cursor
and the place in the document never move when colour arrives. After a
jump of 500 lines or more in a document still being highlighted, the
job starts again around the new place. Markdown shown as it is written
(`=`) has the same colours in its fences, and the rest of it is drawn in
the theme classes of the rendered view: `heading.1` to `heading.6`,
`emphasis`, `strong`, `strike`, `code.inline`, `link`, `image`,
`footnote.ref`, `rule`, `html.block` and `html.inline`; a formula is
`math.inline`, or `math.block` where it is a block of its own; a fence line
is `code.frame`, its language `code.lang` and its code `code.block`; front
matter is `token.comment`. The search marks, the selection,
the column cursor and the focused link are drawn over the colours. The
viewer keeps the colours of the eight documents shown most recently, so
going back to one shows them at once; of one document it keeps 200 000
tokens, those farthest from where it was last read dropped first. With
no colour (`--color=never` or `none`, `NO_COLOR`, a monochrome
terminal) code is not highlighted at all, and markdown as it is written
is plain but for the underline of its links.

## Selecting with the keyboard

Selecting follows what you see. A line, when selecting, is a row as it
is drawn: a paragraph is drawn with its source lines joined and wrapped
to the width, so a row is whatever piece of the source it shows.

To select, enter the **cursor mode**: `v` in the vi and emacs profiles,
`esc v` in the less profile (`view.column enabled=true`). One character
of the cursor line is drawn reversed, the column cursor, and the status
line says `cursor`. It starts on the first character of the row, or,
when you have just searched and the matches are still shown, on the
first match on the cursor line. `V` (vi and emacs) enters the mode too,
with the cursor's row selected. Entering the mode scrolls nothing, and
in it the cursor moves while the text stays: the view scrolls only when
the cursor would leave it, a row at a time. While the mode lasts the
keys resolve in the `cursor` context, the same in every profile but
for the till motions, which the less profile does not have:

| Key | Does |
|---|---|
| `h`, `l` | a character left, right |
| `w`, `b` | the next word, the previous word |
| `e` | the end of the word |
| `j`, `k`, `down`, `up` | the row below, above, keeping the column (`view.goto target=row`) |
| `0`, `$` | the start, the end of the row (`0` after a digit is part of a count) |
| `f` and a character, `F` and one | onto the next, the previous one on the row |
| `t` and a character, `T` and one | to just before the next, just after the previous one (vi and emacs; in less `t` goes to the definition of the name at the cursor, and `f` and a character, then `h`, is the motion) |
| `v`, `space` | anchor a selection at the cursor; the status line says `select` |
| `V` | select whole rows instead; the status line says `lines` |
| `y`, `enter` | copy the selection and leave the mode, at the start of what was copied |
| `esc`, `q` | leave the mode; nothing is copied |

A count goes before a motion (`3 w`, `5 j`). In the emacs profile
`ctrl-f`, `ctrl-b`, `alt-f`, `alt-b`, `ctrl-a`, `ctrl-e`, `ctrl-n` and
`ctrl-p` move as well, `ctrl-space` anchors and `alt-w` copies; in the
less profile `ctrl-e` and `ctrl-y` are the row below and above. Once
anchored, every motion moves the other end of the selection, and the
character under the cursor is part of it, whichever way you move. The
cursor moves over what is drawn: never onto a line number, a frame, a
table's separator or markup that is not shown, and what is copied is
the source text between the two ends, as for a drag. The mouse works in
the mode too (see Mouse): a click puts the cursor where you click.

The rows `j` and `k` go to are the ones with text and every blank row,
the empty lines of the source and the blank rows between two blocks
alike; the top and bottom of a code block's frame, a table's rule and a
thematic break are stepped over. On a blank row the cursor is one
reversed cell where the line's text would start. Outside the mode the
line you are on is in bold, and a blank row, where bold is not seen, has
the same one reversed cell, unless something is selected. The document's keys
that the mode does not take still work in it (`d` and `u` for half a
page, say): they scroll as they always do, with the pager's margin, and
the cursor rides along.

In a directory listing the row you are on is in reversed colours, as a
folder's name is bold already: in the directory pane while it has the
focus, and in a directory you have open, where it is the row `enter`
opens. With something selected there the row is in bold and underlined
instead. It has the plain bold of other documents in the cursor mode,
while link hints are shown, when `enter` would open something else, and
after the wheel has scrolled away from a selection. In the built-in
themes the class of the bold line is `cursor.line` and that of the
reversed row `cursor.entry`.

With `V` the selection is whole rows, from the row it was started on to
the row the cursor is on. The rows are what is marked. What is copied,
and sent, is every line of the file that a marked row shows a part of,
whole and with its line end: a long line that the window wraps is taken
from its start to its end though one row of it is marked, with what the
rows do not show, such as the marker of a list item, so how wide the
window is makes no difference. In the record view a row is a field's,
and each value marked is taken whole, one per line. A [formatted
file](#formatted-json-and-xml) is taken as the rows marked, since it may
be one long line. An empty line is its line end, and a blank row between
two blocks adds nothing to the text. A blank row inside a selection, by
rows or by characters, is marked with one cell, as in vi; a selection of
such rows alone is empty, and `y` copies nothing and stays in the mode.
In a file shown as text or source, and in a code block, an empty line
that the selection begins or ends on is marked in the same way.
`v` and `V` switch between characters and rows without moving the ends.

A selection made with the mouse outside the mode (see Mouse) is not the
mode's: the keys are the document's (the `select` context), so `j` and
`k` scroll and `w` is still the next pane; `y` copies it and `esc` ends
it. `V` or `sel.start` on it enters the mode with the selection as it
is and the cursor at its end.

A search keeps the mode, and takes the cursor along. `/` and `?` open
the search prompt, where typing is typing: the cursor stays where it
was, and the view shows the match as it does outside the mode. `enter`
puts the cursor on the first character of the match (with a selection
anchored, its other end goes there too, so `/`, a word, `enter`, `y`
copies from the anchor to the word), `n` and `N` go on to the next and
the previous match, and `esc` puts the cursor and the view back. The
view scrolls only when the match is off the screen. The status line
shows the prompt while it is open, not the word `cursor`. The same keys
do this in every profile, since no profile's `cursor` context binds `/`,
`?`, `n` or `N`.

`:` and the other prompts (the finders, the project search, `&` and the
list of panes) leave the mode, the cursor and the selection as they are:
while one is open the keys are its own, `esc` gives back what was there,
and a command typed after `:` works on the selection, as `user.send` and
`sel.yank` do. What is run or accepted there does to the mode what it does
without a prompt: a motion moves the other end of the selection, and a
command that ran and went nowhere leaves the selection, to be used again.

Giving a pane the focus and a jump that is no search (a link, a mark, the
history, the help, another file or a heading picked in a finder, the results of
a project search or of `&`) leave the mode, and end its selection. `f1` in
the mode opens the help with the mode's keys first. Your own bindings for
the mode go under `[keys.cursor]`.

## Mouse

The viewer turns on mouse reporting for clicks, drags and the wheel
(modes 1000, 1002 and 1006; never 1003, which reports every movement
and floods slow links such as et or mosh) when the terminal supports
it, and turns it off again however it ends: quit, suspend, a signal
or a crash. With the mouse it asks the terminal to tell when the
viewer's pane gets or loses the focus (mode 1004), and never without
it. To leave the mouse to the terminal or multiplexer for the
whole session:

```toml
term.mouse = "never"
```

or `--mouse=never` for one run. `pathlamp ctl term.mouse` reports
whether reporting is on; `pathlamp ctl term.mouse enabled=false` turns
it off in a running viewer, and `toggle=true` flips it.

The key `M` (the vi, emacs and less profiles) flips it, as `term.mouse
toggle=true` does: release the mouse to select with the terminal's or
zellij's own selection, press `M` again to take it back. In a session
that has no mouse to flip (`--mouse=never`) the key does nothing.

The status line shows the state, left of the position: `mouse` when
reporting is on, `mouse off` when it has been released, and `no mouse`
when the session cannot use the mouse at all (`--mouse=never`, the
option above, or a terminal without mouse reporting). On a narrow
terminal it is the first thing to go.

While reporting is on, the left button and the wheel do what the keys
do, through the same commands:

* **A click on a link** follows it, as `enter` on that link does. An
  external URL is copied, handed to your program or asked about, as
  `nav.external_open` says, and a link whose target is missing says so
  in the status line. The entries of a directory listing shown as the
  document are links too: a click opens the entry.
* **A click anywhere else on a line** of the document puts the cursor
  on the row clicked (`view.cursor` with `index`), in the text, in a
  line-number gutter or in the blank space after it. It never scrolls,
  also deep in a line that is taller than the screen.
* **A click on an entry of a pane** gives the pane the focus and moves
  its cursor to the entry: the file in the directory pane, the heading
  in the table of contents (the document goes to it), the entry in the
  history pane. It selects and does not open: `enter` opens, as it
  does after moving there with the keys. The rows of the directory pane
  stay where they are. A click on a line of the
  document gives the focus back to the document.
* **A wheel tick** scrolls what is under the pointer by what `j` and
  `k` do there: the document by a line, the pane that has the focus by
  an entry. It never moves the focus, and over a pane without the
  focus it does nothing. While something is selected, the wheel over
  the document only scrolls (`view.scroll` with `keep_selection`):
  what you marked stays marked, on the screen or not, and `y` and `S`
  take it. The next key that moves the cursor, or changes the
  selection, brings the view back and goes on from there: in the
  cursor mode (`v`, `V`) from the cursor, whose line the status line
  shows all the while; after a drag, a double or a triple click from
  the end of the selection. The keys that scroll (`ctrl-d`, `space`)
  move the cursor too, so they do the same. A click or a new drag
  leaves the text where it is. In the record view the wheel then does
  nothing, since the record shown is the cursor's.
* **A drag with the left button** selects text in the document, by
  character, from where the button went down to the pointer, the
  characters under both included, whichever way you drag
  (`sel.set`). Only the document's own text is selected: a line
  number, a gutter, the bars beside a code block and the separators of
  a table are never part of it, so dragging down a numbered code block
  gives the code. (The top and the bottom of a code block's frame
  stand for its fence lines, so a drag that ends on one takes the
  fence.) A cell with no text stands for the nearest text of its row
  on the pointer's side: the blank space after a line is the line's
  last character, and a table's separator is the character after it
  where the drag starts and the one before it where it stops, so
  nothing beyond the pointer is taken. A pointer that leaves the
  document for the
  breadcrumbs, the status line, a pane or the edge of the terminal
  selects up to the document's edge; the view does not scroll while
  you drag. A drag over a link selects and follows nothing, and a
  drag in the document gives it the focus, as a click there does. The
  selected text is the source text, so a drag across formatted text
  includes the markup between its two ends.
* **Letting go leaves the selection standing** and, by default,
  copies nothing: what you mark, a secret on the screen perhaps, does
  not reach the clipboard (and, over a remote session, your local
  one) by itself. `y` copies it (`sel.yank target=selection`, to the
  clipboard as `clipboard` says below) and ends it; `esc` and a click
  (see below for tmux) end it and copy nothing. While it stands the keys are those of
  the selection.
* **Copy on select.** To have letting go copy the selection, as many
  terminals do:

  ```toml
  tui.copy_on_select = true
  ```

  or `--set tui.copy_on_select=true` for one run. In a running viewer,
  `config.toggle name=tui.copy_on_select` changes what the next
  release does. The status line says how much was copied, and the
  selection stays; if the copy is refused, the status line says why
  and the selection stays too. A second drag replaces the selection,
  and with the option on copies again.
* **A double click** selects the word under it and a **triple click**
  the row clicked, marked as it is drawn. A triple click selects a line
  as `V` does: what is copied and sent is every line of the file that the
  row shows a part of, whole, but without the last line end, so that a
  command pasted into a shell does not run by itself. Drag on from the
  third click to select more rows the same way. The line end stays left
  out when you then move the end of the selection; `V` on it takes the
  line end too. A double click and a drag are by characters.
  Clicks count as one multi-click when they are on the same cell and
  less than 400 ms apart; the first click does what a click does, at
  once. A word is a run of letters, digits and `_`; on
  punctuation or a space the double click selects that one character,
  and on a gutter, a frame or below the last line it selects nothing.
  The selection stands and is copied by `tui.copy_on_select` as a
  drag's is. A double click on a link follows it with its first click
  only.
* **In the cursor mode** a click on the document puts the column
  cursor on the character clicked (`view.cursor` with `line` and
  `col`), follows no link and leaves the mode on. It ends a
  selection, as said below; the keys that move the cursor extend it.
  A cell that shows no text, a gutter or the blank space after a line,
  takes the nearest character of its row; a row that draws no text (an
  empty line, the top of a code block's frame) puts the cursor on its
  line. A double or a triple click selects as it does outside the
  mode, with the cursor at the end of the selection; a drag selects as
  usual and, once released, is anchored at where you pressed with the
  cursor at where you let go, so the motions extend it from there (after
  a third click, by rows). A
  drag that copies (`tui.copy_on_select`) leaves the mode, at the start
  of the selection, as `y` does.
* **A click while a selection is active** ends it, and does nothing
  else: nothing is copied, no link is followed and the cursor stays
  (in the cursor mode it goes where you click). So does letting go on
  the cell you pressed on.
* **A click that only brings you back** to the viewer from another pane
  or window does nothing else: the selection, the cursor and the view
  are as you left them, and the next click is an ordinary one. If you
  press and drag, you select as with any drag. The viewer knows such a
  click by what the terminal tells of the focus: the button went down
  within 100 ms after the focus came.
* **Inside tmux a click leaves the selection as it is**, and does nothing
  while there is one: the viewer cannot tell whether tmux says which
  click changed the pane. End the selection with `esc`. It is the same
  in a terminal that has not told of the focus since the viewer
  started. A drag, a double click and a triple click make a new
  selection there too.

A click on the breadcrumbs, the status line, a pane's title or its
divider, or below the end of the document does nothing; nor does the
middle or the right button, or a drag that starts outside the
document. While the prompt, the link hints or a question
(`copy <url>? y/n`) is open the mouse does nothing at all: a click
never answers a question. Shift, Alt and Ctrl make no difference to a
click, a drag or the wheel that reaches pathlamp.

**Shift-drag is the terminal's own selection.** Most terminals and
multiplexers (kitty and zellij among them) keep a drag with Shift held
for themselves and do not report it, so it selects what is on the
screen, line numbers and frames included, and copies as the terminal
does. pathlamp does nothing for it and nothing against it.

## Clipboard

`pathlamp ctl clip.copy text=...` copies text to your clipboard with the
mechanism chosen by the option `clipboard`:

| Value | What a copy does |
|---|---|
| `auto` (default) | decided from the environment in two steps (below): `osc52` in a remote session, `native` otherwise, and `osc52+native` inside a multiplexer |
| `osc52` | writes an OSC 52 escape sequence (`ESC ] 52 ; c ; <base64> ESC \`) to the terminal you are sitting at |
| `native` | starts the desktop's clipboard program (below) with the text on its standard input |
| `osc52+native` | does both with the one text: OSC 52 to the terminal, then the native program |
| `command:<cmd>` | runs `<cmd>` with the text on its standard input |
| `off` | refuses every copy with error 1004 (`clip.off`) |

```toml
clipboard = "osc52"
```

or `--set clipboard=osc52` for one run. OSC 52 works over ssh, et and
mosh, because the text travels in the terminal stream. Every value but
`osc52+native` uses one mechanism per copy, whatever the environment.
On a terminal known not to have OSC 52, an OSC 52 copy is refused with
error 1004 `clip.osc52_unsupported`, and nothing is written; with
`osc52+native` the native leg still copies. That is the Linux console,
`vt100` and its class and `TERM=dumb`, which would show the sequence as
text. It is also Ptyxis, GNOME Terminal and other VTE terminals, which
drop it (see [terminal setup](terminal-setup.md)).
Through mosh, copying the same text
twice in a row sends it once: mosh does not pass on a copy identical
to the last one of its session, so a text you have since replaced in
the clipboard does not come back by copying it again. Through tmux it
needs `set -s set-clipboard on`.

**The `native` programs.** pathlamp looks for these on `PATH`, in this
order, and starts the first one it finds:

| Where | Program | Arguments |
|---|---|---|
| Wayland (`WAYLAND_DISPLAY` set) | `wl-copy` | none |
| X11 (`DISPLAY` set; also XWayland, when `wl-copy` is not installed) | `xclip` | `-selection clipboard` |
| X11 | `xsel` | `--clipboard --input` |
| macOS | `pbcopy` | none |
| Windows, and WSL (last, after the display tools) | `clip.exe` | none |

The arguments make the tools write the clipboard, not the primary
selection. `PATH` is searched without running anything, at each copy, and
a relative or empty `PATH` entry is skipped, so nothing is run from the
current directory. pathlamp starts the program and does not wait for it:
`xclip` and `wl-copy` stay alive to own the selection, and are never
killed, so the copy returns at once and its exit status is not known.
With none found the copy is refused with error 1004
(`clip.native_missing`, naming the programs looked for), and a program
that cannot be started with 1004 (`clip.native_spawn`). A copy by
`native` alone does not fall back to `osc52` in either case, so name
`osc52`, `osc52+native` or `command:<cmd>` if you want another.

**How `auto` decides**, in two steps.

1. *Outside a multiplexer.* A session is remote when `SSH_CONNECTION` or
   `SSH_TTY` is set (empty counts as unset), and on a Unix that is not
   macOS also when neither `DISPLAY` nor `WAYLAND_DISPLAY` is set. That
   second rule covers Eternal Terminal and mosh, which are not known to
   set the ssh variables; whether et does is still to be checked on a
   real et session. On macOS and Windows a missing `DISPLAY` means
   nothing, so only the ssh variables make a session remote. Remote
   means `osc52`, local means `native`.
2. *Inside a multiplexer*, that is with `ZELLIJ`, `TMUX` or screen's
   `STY` set (empty counts as unset), the environment is no evidence of
   where you sit. A pane gets the environment of the moment the session
   was started, not of the terminal attached to it now: a zellij session
   started at the desk, with `DISPLAY=:0` and no ssh variables, looks
   local even when you attach to it over et from a laptop. So the copy
   goes both ways, `osc52+native`: OSC 52 to the terminal, and the
   native program as well when one would be used locally, that is when a
   display is set or on macOS and Windows. With no display on a Unix it
   is `osc52` alone. At the desk both land in the same clipboard with
   the same text. Attached from elsewhere, OSC 52 reaches the terminal
   you sit at, and the native copy also lands on the machine the session
   runs on; that is accepted.

If `auto` guesses wrong, name a mechanism. `osc52+native` can be named
too: `clip.policy policy=osc52+native`, `--set clipboard=osc52+native`
or `clipboard = "osc52+native"` in a file.

**One text, two legs.** The size cap below applies once, to the text,
before either leg: above it nothing is sent either way, and with
`truncate=true` both legs get the same cut text. The copy succeeds when
either leg does. A leg that failed while the other went is named in the
result's `failed` (`mechanism`, `kind`, `message`: the error that leg
would have been alone), so a missing native program is no error here:
OSC 52 still goes, and the result says `native` did not
(`clip.native_missing`). Without a terminal, as in a headless session or under `pathlamp run`,
the native program carries the copy and `failed` names `osc52`
(`term.no_terminal`). When both legs fail the error is the OSC 52 leg's
(1006 `term.no_terminal` with no terminal entered, else 1004 `term.io`),
with the native leg's `kind` and `message` in its `data.native`. OSC 52
is written first, then the program is started; neither waits for the
other.

**`clip.policy`** reports the policy and the mechanism it resolves to
now (`pathlamp ctl clip.policy` gives `policy` and `mechanism`), and with
`policy=osc52` (or any value of the option) sets it for the running
session (it sets the option `clipboard`, as `config.set` does, and
`config.set clipboard=…` takes effect the same way), so you can try
another mechanism without a restart.

**`command:<cmd>`** splits `<cmd>` on whitespace into a program and its
arguments, with no quoting and no shell, so the text can never reach a
command line; it is only the program's standard input. The program is
started, not awaited: `xclip` and `wl-copy` stay alive to own the
selection, and pathlamp never waits for a program, so it cannot tell
whether the program succeeded. Only a program that cannot be started is
an error (1004, `clip.command_missing` when it is not found). A program
still running after ten seconds is stopped. For a pipeline or quoting,
point it at a small script.

One copy takes at most 74 994 bytes of text, with every mechanism; above
that `clip.copy` is refused with error 1003 (`clip.too_large`) and nothing
is sent. With `truncate=true` it cuts the text at a character boundary
instead and reports the bytes it sent. A copy through `osc52` with no
terminal, as under `pathlamp run` or in a headless session, is an error
(1006, `term.no_terminal`): a copy that reports success has reached a
terminal.

Terminals and multiplexers in between can swallow the sequence:

* **tmux** discards OSC 52 from programs in a pane unless it is told to
  pass it on: put `set -s set-clipboard on` in `tmux.conf`. The native
  leg of `osc52+native` is not affected.
* **zellij** decodes the sequence and sends it on to the terminal. If
  `copy_command` is set in the zellij configuration on the remote host,
  zellij runs that command on the remote host instead, and the text
  never reaches your local clipboard. Remove `copy_command` there.
  pathlamp cannot detect this, nor which client is attached to the
  session.
* **xterm** may ship with OSC 52 off; its `allowWindowOps` setting
  controls it.

## Hyperlinks

In a markdown document the text of a link is also a terminal hyperlink
(OSC 8), so the terminal's own way of opening links works on it:
usually a click with a modifier key. This is beside pathlamp's link
commands, not instead of them, and pathlamp itself opens nothing.

What becomes a hyperlink:

* a link or autolink to an `http`, `https` or `mailto` address, and a
  `file://` address written out in the document;
* a link to a file, relative to the document or absolute. It becomes
  `file://HOST/PATH`, where the path is absolute and percent-encoded
  and `HOST` is the name of the machine pathlamp runs on. Over ssh, et
  or mosh that is the remote machine: your terminal is handed a file on
  another host, and most will not open it. A `#heading` after the file
  name is left out.

On Windows only `http`, `https` and `mailto` links become hyperlinks. A
terminal there opens what you click through Windows, which may run a
program or contact a server. A link to a file is text in the style of a
link, and you follow it in pathlamp as elsewhere. So is a link to a
`file://` address, which pathlamp does not open itself.

Everything else stays plain text: links with any other scheme
(`javascript:`, `data:`, `ssh:` and so on), links to a heading of the
same document, footnotes, an address of more than 2000 bytes, and
anything that merely looks like a link in code or in a plain text
file. Links in directory listings, search results and the help are not
hyperlinks either.

Hyperlinks are written only when the terminal is known to take them:
`pathlamp caps` shows this as `osc8`. Modern terminals (kitty, foot,
WezTerm, Alacritty, Ghostty, and from VTE 0.52 on Ptyxis and GNOME
Terminal) do; `vt100`, `linux` and `dumb` do not,
and inside tmux they are off because it cannot be told whether tmux
will pass them on. Without them a link is its text and nothing more.
`pathlamp render` writes hyperlinks only together with colour, so piped
or `--color=never` output never contains one.

## External links

Following a link to an external URL (`enter` on a focused link, a link
hint, or `view.follow`) never opens a browser. What it does is the
option `nav.external_open`:

| Value | What following the link does |
|---|---|
| `copy` (default) | copies the URL with `clip.copy` (the option `clipboard` above decides the mechanism) and shows `copied: <url>` in the status line, or what `clip.copy` said when it refused |
| `command` | starts the program of `nav.external_command` with the URL as its last argument. It does not copy |
| `ask` | asks first, in the status line: `copy <url>? y/n`. `y` does what `copy` does; any other key answers no (below). It never starts the program |

```toml
nav.external_open = "command"
nav.external_command = "xdg-open"
```

or `--set nav.external_open=ask` for one run, or `config.set` in a
running session.

**`nav.external_command`** is split on whitespace into a program and
fixed arguments, with no quoting and no shell; the URL is appended as
one argument, exactly as the link gives it, so nothing in a URL can
become a second argument or be read as shell syntax. The program is
started, not waited for, with nothing on its standard input and its
output discarded, and it keeps running after pathlamp quits. When the
option is empty, or the program cannot be started, the status line says
so, and nothing is started or copied. For a pipeline or quoting, point
it at a small script.

Do not use a program that reads its arguments as shell syntax itself,
such as `cmd /c start` on Windows: `cmd` would run what follows a `&` in
the URL as a command.

**Only `http`, `https` and `mailto` URLs are handed to the program**
(in any letter case). Any other external URL, such as `ftp:`, is shown
in the status line and nothing is started.

**A URL holding a control character is refused.** The URL is part of
the file you are reading. One with a control character in it (an
escape, a bell, a line break, a C1 control, a delete) or a
bidirectional control (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066
to U+2069) is not copied and not handed to any program, under every
value of the option and also when you answer `y`: the status line says
`refused` and shows the URL with those characters replaced by U+FFFD.
It is refused rather than cleaned up, because a URL changed without
your knowing is worse than none.

While the question of `ask` is open the keys are read in the `ask`
key context, where every key is an answer: `y` is yes, and any other
key (`n`, `esc`, `enter`, `tab`, `space`, an arrow, a letter) is no and
closes the question. A digit from `1` to `9` starts a count, as it does
everywhere, and the key after it answers. The question also ends,
unanswered, when another document is shown. A script answers with
`view.answer answer=yes` or `answer=no` (error 1002, `view.no_question`,
when no question is open), which is also what the keys are bound to, so
`[keys.ask]` can rebind them.

`pathlamp ctl nav.follow` only reports an external URL (`kind` is
`external`); the policy is the viewer's, applied by `view.follow`.

## Paths in prose

A file name written in a markdown document's text or inline code,
`docs/architecture.md` or `` `README.md` ``, is a link when it names a
file that exists, the way a path is in an agent's own output. Only
verified names become links: `docs/nonexistent.md` is plain text, and a
URL is never one. The name is looked up like the target of a written
link: from the document's directory first, then from the project root.
The punctuation around it (`(docs/a.md),`) is left outside the link;
the link's target is the name as written, so `src/main.rs:12:5` follows
to that line. These links have the kind `implicit-path`; `doc.links`
lists them after the written ones, whose ids do not change.

On Windows a name on another server than the document's,
`\\server\share\x.md` or `//server/share/x.md` in any form, is not looked
up and is plain text: only to ask whether such a file exists contacts the
server, which learns that the document was read and may get a hash of the
user's password. For the same reason `doc.links check=true` says
`unchecked` of a written link to another server, and a `tags` file's
entries there are left out. A written link is still a link, and following
it, copying its path or giving the path to a command does contact the
server. In a document on `\\server\docs`, paths on `\\server` are looked up
as any other; the same machine under another name is another server.

A symbolic link or a junction on the disk may lead to another server as
well, though the path that goes through it looks like one of this
computer. On Windows pathlamp therefore reads what such a link says
before it looks at anything behind it, and follows none to another
server, or to a device, that you have not opened yourself. The same holds
for a link of which it cannot tell where it leads: one that cannot be
read, one with `..` in the middle of its text, or more than forty links
in a row. Then:

* a path through the link is plain text in prose, and `unchecked` for
  `doc.links check=true`;
* an `.editorconfig`, a `.gitignore`, an `.ignore` or a `tags` file is
  left out, and you are told which and why;
* a listing shows the link with what it says and does not look at what is
  there; the preview says the same, `dir.sibling` passes over it, and
  completing a path takes it for no directory;
* git is not started where the `.git` of the project, or the directory
  that a `.git` file names, is behind it;
* an open file that is replaced by one is treated as a file that is
  gone: what was read stays on the screen.

Opening the link, with `enter` in a listing or by following it, does
contact the server. Links that stay on this computer, or on the server
that the project itself is on, are followed as anywhere, and a drive
letter that you have connected to a share is your own. What git follows
inside a `.git` directory (links there, a `commondir`, the repositories
named in `objects/info/alternates`) is git's own matter: pathlamp does not
look into it before git is started. So is what git looks at below the
project when you ask it about one: the `.git` files in the folders there,
such as an unpacked folder or a submodule.

One case is not covered everywhere: a file or a directory that somebody
replaces with such a link, or puts one above, while you have it open.
Reloading it does not follow the link, but some commands still can.

A name that is not found that way, `command-api.md` or
`commands/doc.rs`, is tried as a path suffix against the files of the
project (the walk honours `.gitignore`, and skips dotfiles): a file
whose path is the name or ends with `/` and the name. One match makes
the link's target that file's path from the project root,
`docs/command-api.md`. Several matches keep the name as written;
`nav.follow` on that link opens a `results` document of the matches, one
line per file, and `enter` on a line opens that file at the line and
column the mention gave. `api.md` does not match `command-api.md`, and
a name that matches nothing is plain text.

```toml
nav.implicit_links = false
```

turns it off, for the symbols in prose below too (or `--set
nav.implicit_links=false` for one run, or `config.set` in a running
session, which applies at once): no such link is listed or followed, and
nothing is looked up. What was found is kept
for when it is on again.

In a viewer the names are looked up in a job, `doc.implicit_links`, so
that a slow filesystem does not hold the screen; `doc.links` says
`complete: false` until it has finished. The viewer asks once for each
markdown document it shows, and when the job is done the document is
shown again with the links, at the same place: the top line, the
cursor and the selection stay, and going back to a document shows its
links at once. Closing a document forgets what was found. At most the
first 10 000 names of a document, in document order, are looked up.

## Symbols in prose

An identifier written in inline code in a markdown document,
`` `dispatch` ``, `` `Point::new` `` or `` `self.run` ``, is a link when
the project defines it. An identifier is segments of letters, digits and
`_`, none starting with a digit, joined by `::` or `.`; `` `a b` ``,
`` `fn()` ``, `` `Vec<T>` ``, `` `--set` `` and `` `42` `` are not, and
bare words without backticks are never looked at. A span that names a
file (`` `run.py` ``) is a path link first. The name looked up is the
last segment (`new`, `run`): there is no scope resolution, so
`Point::new` links when anything in the project defines `new`, of any
kind. Only verified names become links; `` `nonesuch` `` stays plain.
These links have the kind `implicit-symbol`, the target `sym:` and the
text as written (`sym:Point::new`), and are numbered after the written
links and the path links, in document order.

The names are those of the project's index and of the open source
documents whose symbols are extracted. `doc.links` never starts
`sym.index`: in a viewer the symbol links come once the project is
indexed (`sym.index`, `g d` or `g r`), when `doc.links` looks again,
once for each index, and says `complete: false` until it has finished.
Under `pathlamp run` they come from the cache that an earlier
`pathlamp run sym.index --wait` left, which is what a script wants to
run first; with no cache there are none and `complete` is true.

`nav.follow` on one is `sym.definition` with that name from the
document: one definition is followed, several open the `results`
document `results:sym.definition:<name>`, and `nav.back` returns. The
option `nav.implicit_links` turns these links off with the path links.

## Paragraph lines

By default the lines of a paragraph, list item, quote or footnote are
joined and rewrapped to the width, as CommonMark, GitHub and browsers
show them: a plain line ending is a space, so markdown wrapped at 72
columns fills a wide terminal. A hard break (two trailing spaces or a
backslash before the line ending) still ends the line. For poems and
logs pasted without a code fence, keep the source line endings:

```toml
view.join_lines = false
```

or `--set view.join_lines=false` for one run. In a running viewer,
`config.set`, `config.toggle` and `config.reload` lay the document out
again on the place it showed: the cursor stays on its text and on its row
of the screen, as far as the ends of the document allow, and setting the
option back brings back the same screen unless you have moved. The same
holds for the other options that change the layout (`view.wrap`,
`view.line_numbers`, `view.code_line_numbers`, `view.draw`, `view.images`,
`tabs.width`) and for a terminal or a pane that changes its width.
Closing the directory pane and leaving the help bring you back to the
place in the same way, also when the layout or the file changed
meanwhile; a jump made from there goes where it goes.

### Long lines

`view.wrap` (true by default; `-S` sets it false) wraps the long lines
of a source or plain-text file to the width of the view: a line wider
than the text column is broken at the width, at a grapheme boundary (a
character and its accents are never split), whitespace kept, and the
line-number gutter numbers its first row only.
The cursor, the column cursor, a selection and `y`, and search
highlights treat the rows as one source line. With it false the lines
are chopped at the right edge and `view.hscroll` (`,` `.`) scrolls them
sideways.

A line longer than 16 KiB (a log or a minified file on one line) is
laid out in pieces of 16 KiB, each cut at a grapheme boundary, so that
only the part of it near the screen has to be laid out. Wrapped, each
piece wraps on its own: such a line has a short row every 16 KiB, and a
tab just after a cut counts its stop from the cut. With `view.wrap`
false, each piece is one row of its own, scrolled sideways; no text is
hidden. Every row of the pieces is still the same source line.

As in less, scrolling sideways in a document that wraps chops: with an
offset above 0 every line is one row, shifted by that many columns, and
back at offset 0 the lines wrap again, the cursor staying on its
text. The `view.wrap` command outside a table or code block
flips wrapping for the whole document shown, for as long as the same
revision is shown; inside one it acts on that block. A list of search
results starts wrapped whatever the option says; `view.wrap` cuts it to
one row for each result, scrolled sideways in the same way, and wraps it
again. A markdown document is not changed by the option: its paragraphs
wrap, and its tables and code blocks keep their own choice. Shown as it is
written (`=`, see the user guide) it wraps by the option, as a source file
does.

A table that is too wide even with its cells wrapped scrolls sideways,
with its first column in place, unless that leaves fewer than 9 columns
for the others. Where one very long cell would add far more blanks to the
other rows than the table has text, that cell is wrapped as well, and the
table still scrolls.

### Line numbers

`view.line_numbers = true` (or `-N`) draws a numbered gutter in front of
a source or plain-text file: the source line numbers, right-aligned in as
many digits as the last line has, then a space. The text column is that
much narrower, and the gutter stays put when the view scrolls sideways.
A markdown document has none: its code blocks have their own option. Shown
as it is written (`=`) it has them, as a source file does.
In a running viewer, `- N` (less profile) or `#` (vi and emacs) flips
the option and the status line says `view.line_numbers: on` or `off`;
it applies to the document shown and to those opened afterwards, not to
one file only.

`view.code_line_numbers = true` numbers the lines of each code block in
a markdown document, fenced or indented: a gutter inside the block's
frame, counting the block's lines from 1, right-aligned in as many
digits as its last line needs, then a space. Only the first row of a
wrapped code line has its number. The frame keeps its width, so the
code has that much less room; a frame too narrow for the gutter and two
columns of code is drawn without it. When the block scrolls sideways
(`view.wrap`), the frame's left border and the gutter stay put. The
numbers are not part of the text: they map to no source position.
It is off by default; `config.toggle name=view.code_line_numbers` flips
it in a running viewer, which lays the document out again.

## Diagrams

A `mermaid` code block in a markdown document is shown as its diagram,
drawn as text in the block's frame: flowcharts, sequence, class, state,
entity relationship and gantt diagrams. The source is shown until the
drawing is ready, and for a diagram that cannot be drawn: one of another
kind (a pie chart, a mind map), one with an error in it, or a very large
one. No error is shown for it. The view stays on its place when a drawing
comes. Where the file is shown as it is written (`=`) nothing is drawn.

A diagram is drawn for the width of its frame, and again when that
changes. One that does not fit is drawn at the width it needs and scrolls
sideways (`view.hscroll`), as a wide code block does; `pathlamp render`
prints it whole. `view.wrap` and `view.code_line_numbers` do not change a
drawing. With the glyph set `ascii` or `basic` it is drawn with ASCII
characters only; its labels keep their own.

```toml
view.draw = false
```

shows the source, always, and draws nothing; `config.set` and
`config.toggle name=view.draw` change it in a running viewer. The parts of
a drawing have the theme classes `diagram.node`, `diagram.edge`,
`diagram.label` and `diagram.group`. A script gets the rows of a diagram
from `doc.draw`.

## Formulas

A formula in TeX, a block or within a line of text, is shown as a picture
where the terminal can show one, and as its source everywhere else. One within
a line that is too high for one row is its source too. pathlamp asks the
terminal at the start whether it knows kitty's graphics protocol and how large
its cells are; there is nothing to set. In tmux and GNU screen it does not ask,
and shows the source. With `--no-query` nothing is asked, so there are no
pictures either.
`pathlamp render` and `pathlamp serve --headless` always give the source.

`view.draw` is the switch for formulas as for diagrams: false shows the
source and draws nothing.

A formula is drawn in the terminal's own colour of text, which pathlamp asks
it for, also with `NO_COLOR`. A terminal that does not tell that colour gets a
light grey on a dark background and a dark grey on a light one. Where the theme
gives the class `math.block` a colour in RGB, all formulas are drawn in that
colour instead, those within a line of text too, but not with `NO_COLOR` or
`--color never`. The built-in themes give it a colour of the terminal's
palette, which is for the source alone.

## Images

An image file that a markdown document refers to is shown as a picture where
the terminal can show one, as for formulas above, when the image is alone on its
line in a paragraph, also in a list, a quote or a footnote. Everywhere else it is
text, `[image: alt]`. `pathlamp render` and `pathlamp serve --headless` always
give the text. A picture has the size of its image in pixels, but is no wider than
the text and no higher than three quarters of the rows the document has. The text
is shown until the size is known, and then an empty space until the picture is
there; the view stays on its place.

A picture is a link as its text is: `Tab`, the link hints and a click follow the
link round the image. If there is none they lead to the image file, which is not
opened: the viewer stays where it is and its status line says the file's name and
its size in pixels, as `green.png: image, 100 x 80`, and a script is told both
(`nav.follow`). A link of ordinary text to an image file does the same. With the
focus on it, the left and right edge of the picture are highlighted. It is selected
and copied whole, as its source, and a search that leads into its alternative
text or its address shows it as text until the search is cleared.

`view.images` (true by default) is the switch:

```toml
view.images = false
```

shows all images as text and looks at no file, not even whether it is there;
`config.set` and `config.toggle name=view.images` change it in a running
viewer. `view.draw = false` turns them off as well, with the diagrams and the
formulas.

An image file is opened without asking, so only one within the document's
project is: a PNG, JPEG, GIF or WebP, of which an animation gives its first
picture. Nothing is fetched from the network. What is damaged, not there or
too large (64 MB, 16,384 pixels a side, 40 million pixels) stays text, and so
does an image that shares its line with something else.

## The window title

On a terminal that shows a window title (an xterm-like or modern
terminal, tmux, zellij), a viewer shows its name there:
`pathlamp: review · lib.rs` for the session `review` showing `lib.rs`.
It is written when it changes (another document, `session.rename`),
never every frame, so a multiplexer's pane frame or a window manager's
title bar says which viewer is which. A file name is made safe first:
every control character becomes `U+FFFD` and the title is cut to 256
bytes.

At start the reader's own title is pushed on xterm's title stack
(`CSI 22 ; 2 t`) and popped on exit, suspend, a panic and a signal
(`CSI 23 ; 2 t`); resuming pushes it again and writes the title again.
On a Windows console, which has no title stack, the title is read at
start and put back on exit. Any other terminal without a title stack
keeps pathlamp's last title after it quits. The console (`TERM` `linux`,
`ansi`, `vt100`...) and `dumb` get no title and no stack sequence, and
nothing is assumed when `TERM` is unset, except on a Windows console.
`view.title = false` writes none either, for a reader whose multiplexer
or window manager uses the title for something else; it is read when
pathlamp starts.

## Tabs

A tab moves to the next tab stop. The stops are `tabs.width` columns
apart (an integer from 1 to 16, default 4) in every document: source
and text files, the code blocks of markdown, and table cells, where the
stops are counted from the start of the cell.

```toml
tabs.width = 8
```

or `--set tabs.width=8` for one run. `config.set name=tabs.width
value=8` in a running viewer lays the document out again, on the line
it showed. `pathlamp render` follows the option too. A file without
tabs is drawn the same whatever the width.

The document keeps its tabs: a selection across a tab copies the tab,
and the column cursor is one cursor on a tab, as wide as the tab is
drawn.

### `.editorconfig`

A file is shown at the width its own project declares, when it declares
one. pathlamp reads the `.editorconfig` files of the file being viewed,
as [EditorConfig](https://editorconfig.org) defines them: every
`.editorconfig` from the file's directory upwards, as far as one with
`root = true`; a nearer file wins over a farther one, and within a file
a later section wins over an earlier one (so a `[Makefile]` section
below a `[*]` section decides for the Makefile). They are read when the
file is opened and not again while it stays open. Two things are taken
from them:

* **The tab width**: `tab_width`, else `indent_size` when that is a
  number. A width outside 1 to 16 is ignored. The file's width wins
  over `tabs.width`; a file no section gives a width is shown at
  `tabs.width`. In the document model the document has `tab_width`.
* **The charset**: with `charset = latin1` the file is read as ISO
  8859-1 instead of UTF-8, so its accented letters are shown and not
  replaced. Positions (offsets and columns) are in the decoded text.
  The file's control bytes are replaced as everywhere else: a viewed
  file cannot emit an escape sequence, whatever its charset. `utf-8`
  and `utf-8-bom` are read as any file is. **UTF-16 is not read**: a
  file declared `utf-16le` or `utf-16be` is read as UTF-8, and does
  not show as text.

Every other key (`indent_style`, `end_of_line`, ...) is for editors and
is ignored: pathlamp never writes. An `.editorconfig` that cannot be
read or parsed is skipped without a message; one that is not a file to
read is [left out](#a-projects-settings-files-that-are-left-out).
A section whose name has more than 4,096 characters is for no file, and
the other sections hold. A file whose absolute path is longer than 4,096
bytes gets nothing from any `.editorconfig`.
Standard input, directory listings, search results and the help have no
`.editorconfig`.

### A project's settings files that are left out

A project that you cloned or unpacked can have anything under the name
of a settings file, such as a link to a device that never ends. So they
are read only when they are regular files, symbolic links followed, and
not too large:

* an `.editorconfig`: at most 128 KiB, and 256 KiB together for those
  above one file. The first that makes them larger is left out, and the
  ones farther up are not looked at;
* a `.gitignore`, an `.ignore` and a `.git/info/exclude`: at most
  128 KiB each, and 1 MiB together for one walk of the project;
* a `tags` file: any size, but a question reads at most 8 MiB of it
  ([Tags files](#tags-files)).

Any other is left out: pathlamp goes on as if it were not there, and
the other files hold. So is an `.editorconfig` or an ignore file that is
there and cannot be read, because you have no permission to, or because
another program, such as a file server, holds a lease on it and does not
give it back within two seconds. It says so once for each file, in the status line
of the viewer and on standard error elsewhere; after ten files in a
session it only says how many more there are:

```text
pathlamp: /home/you/clone/.gitignore is left out: it is a device
```

A directory of such a name, and a link to nothing, count as no file and
are not mentioned.

Of an ignore file that is read, a part can be left out:

* a rule with a wildcard (`*`, `?` or `[` with no `\` before it)
  after the first 2,000 of its file, or after the first 4,000 that are in
  force in one directory: those of its own files and of the directories
  above it;
* a line that is longer than 4,096 bytes.

The other rules hold, in their order, and any number of rules without a
wildcard do, wherever they are in the file. This is said too:

```text
pathlamp: /home/you/clone/.gitignore is left out in part: it has more than 2000 rules with wildcards, of which the first 2000 hold
```

### What an ignore file means

A rule in a `.gitignore`, an `.ignore` or a `.git/info/exclude` means what
it means to git 2.52 and later, as `git help gitignore` has it; before, git
took the stars of `x**/b` for a `**/` that stands alone. There is one syntax
for all of them, also for an `.ignore`, which git does not read: `{a,b}` is
the name of a file and no choice, for example. As in git, a rule is bytes:
it holds in whatever encoding the file is, for the names in the same
encoding, and a `?` or a class in brackets is for one byte, so that `é` in
UTF-8 is `??`.

Which files are left out differs from git in this:

* **Tracked files.** Git never ignores a file that it tracks. pathlamp does
  not ask git which these are, and leaves out all that the rules name.
* **Letters are compared as they are written**, also where
  `core.ignoreCase` is set, as git does by itself on macOS and Windows:
  there `Build/` leaves out `build` for git and not for pathlamp. The
  setting can come from any of git's configuration files, which a walk
  does not read.
* **An accented letter in a name can be written in two ways** in UTF-8, as
  one character or as a letter and its accent. On macOS git makes the names
  that it reads there into the first form (`core.precomposeUnicode`);
  pathlamp compares the bytes of the name as the system gives them.
* **Your own ignore file for all repositories** (`core.excludesFile`,
  `~/.config/git/ignore`) is not read, for the same reason. Its rules hold in
  a project when you put them in its `.git/info/exclude`.
* **More files count.** The rules of the directories above the project hold
  too, whether they are of a repository or not, and so does a
  `.git/info/exclude` in any directory. In a linked worktree or a submodule,
  where `.git` is a file, there is no `.git/info/exclude` to read.
* **A `.gitignore` that is a symbolic link** to a file is read. Git does not
  follow it.
* **An `.ignore` wins** over every `.gitignore`.
* **The limits above**: git has none of them.

## Long lines

A minified bundle or a one-line data file is not highlighted: a line of
a source file longer than `source.long_line_threshold` bytes (default
20 000, at least 1; the line terminator does not count) is shown as
plain text, and so is a line of a markdown code block that long. The
highlighter is never given the line, so the file opens at once; the
lines around it are coloured as usual. In the document model the line's
block has `"guarded": true`. A project with long lines it still wants
highlighted raises the option:

```toml
source.long_line_threshold = 200000
```

or `--set source.long_line_threshold=200000` for one run. A change made
with `config.set` applies to the documents opened afterwards.

## Formatted data

`view.format` shows a JSON, JSON Lines or XML document as rows (see the user
guide). Five options belong to it; the defaults are what a new session
has. None of them is about a markdown document, which `view.format` shows
rendered or as it is written:

| Option | Default | Meaning |
|---|---|---|
| `format.auto` | `minified` | Whether a data document opens formatted: `minified`, `always` or `never`. |
| `format.auto_min_line` | `200` | The length in bytes above which a line counts as minified. At least 1. |
| `format.copy` | `source` | What a selection copies from a formatted view: `source`, the file's text, or `shown`, the rows as shown. |
| `format.max_line` | `65536` | The longest line in bytes that is formatted; a document with a longer line is shown as written. At least 1. |
| `format.outline_depth` | `3` | How deep the outline of a data document goes, 1 to 16. |

All five are in effect. `format.outline_depth` is how deep `doc.outline`
(the contents pane, `t`) lists the keys of a JSON document and the
elements of an XML document: `1` lists the top ones only, and a depth
of 16 every level; at most 2000 entries are listed, and a last entry
`… N more` counts the rest. A change of `format.auto` or
`format.auto_min_line` applies to the document shown and to those shown
afterwards, but not to one you have used `view.format` on: that choice
is kept while the viewer runs. The outline of a
document larger than 256 KiB is made by a job, as its plan is: the pane
is empty until it is done. A file of that size is itself parsed by a job
when you open it: until then the status line says `reading…`, the pane is empty
and the text is shown as written, whatever `format.auto` says.

A line is laid out whole, as one block, and a line of a megabyte gives
tens of thousands of rows, so a document with a line longer than
`format.max_line` is not formatted: it is shown as written, `view.format`
says `reason: "too_long"` and the message line says `not formatted: a
line of N bytes is longer than format.max_line`. Raise the option to
format longer lines at the price of a pause at each change of width.
The plan of a document larger than 256 KiB is made by a job, so the
screen does not freeze (see the user guide); the status line says
`formatting…` until it is there.

A file counts as minified when one of its lines is longer than
`format.auto_min_line` and formatting splits that line into two or more
rows. A long line that is one string does not count, so an indented file
with a long description is left as written. A GeoJSON file whose
coordinate list is one long line in an indented file does count, as no
rule on lengths can tell it from a minified file; turn it off for that
document with `view.format`, or set `format.auto = "never"`.

## Files that change

An open file is reloaded when it changes on disk, in a viewer or a
served session (`pathlamp serve --headless`). The reload is debounced:
changes are collected for 100 ms after the first, so a save made of
several writes, or an agent rewriting a file line by line, is one
reload. There is no option for the window. The reload is a
`doc.reload`, as a script would run it, and publishes `doc.reloaded`
with the `path`, the new `revision`, the `stage` and the `line`: the
first line of the new text that differs from the text before (the
line after the shorter text's last when one is a prefix of the other),
left out when no line differs. The reading position, the
history and the marks in the file keep their place: each is found
again by its offset when the text around it is unchanged, else by the
text of its line, blank lines included, else by its
markdown heading, else by its line number (the last line when the
file got shorter). When several lines have that text and nothing above yours
changed, it keeps its line number, also when a block that ends with the
same line was added right below it. (With other changes further down, the
line below yours must be unchanged too.) Otherwise the one whose
neighbours above and below match best is taken, and of equally good
ones the one nearest to where the lines added or removed above put it;
when no neighbour matches, the line is found only if its text occurs
once both before and after. In a line that was changed, such as the one
line of a minified JSON file, a place in the text that is still there
moves with that text, also between two changes, and a place in a change
goes to where that change starts. A changed line is looked for on your
line number, and where the nearest unchanged lines above and below yours
say it is now, so it is found when lines were added or removed above it
too. A line there is yours, changed, when its text was not in the file
before and it has enough in common with your line: 64 bytes, or half of
the shorter of the two, not counting what it has in common with the lines
right above and below yours as well. (The next record of a log looks like
yours, but like the ones beside it too.) Of several such lines the one
with the most in common with yours is taken. The rest of the file is not
searched for it. The stage says which
of the four found the current reading position: `exact`, `text`,
`heading` or `line`. It is in the result of `doc.reload` and in the event, and absent when the
reloaded file is not the one you are reading. The view moves with it,
and stays on the same section. In the cursor mode, when the text at the
cursor is gone, the screen does not scroll if the place found instead is
on it. The code blocks you wrapped or scrolled keep their mode, the
cursor mode stays on at the place found again, a selection ends, and
an open prompt stays open. A search being typed goes on in the new
text: Escape returns to the place it began at, found again, and Enter
goes to the match in the new text. If finding that takes long, the text
from before stays on the screen until the match is known. The screen and the
cursor stay as they are while the match is the same and on the screen,
also when the lines have moved; else the screen is the one that typing
the search in the new text shows. After a resize or another new layout that moved the cursor
or the screen while you type, the cursor stays on its text, and the
screen moves only for a match that the new text would leave off it.
Escape from the command prompt
returns to the place found again; if you scrolled with the wheel while
the prompt was open, you are back at that place too, since the viewer
cannot find a position of its own again. The status line says
`reloaded`, and `reloaded; place found by heading` or `by line` when
the stage was `heading` or `line`: the text of the place was not found
and the cursor may have moved. It says only `reloaded` for `exact` and
`text`. A
file that was deleted stays shown as it was, with no message, and is
reloaded when it is created again. A file on which another program holds a
lease that it does not give back within two seconds stays shown as it was
too, and the status line says so. The two seconds are for all that one
command opens, its settings files included; each reload has its own.
`pathlamp run` has no loop and watches nothing.

## Rule files

The outline of source code, the symbol index and go to definition
find a language's definitions and references by its **rule file**: TOML
that says which scopes of the syntax are names, and of what kind. pathlamp
ships a file for thirteen languages. Your own
`rules/<language>.toml` in the configuration directory (beside the user
file, so `~/.config/pathlamp/rules/rust.toml`, on Windows
`%APPDATA%\pathlamp\rules\rust.toml`) **replaces** the shipped
file of that language whole, or gives a language that has none its first
file. There is no merging: what is in effect is always one file you can
read.

`<language>` is a language id as `pathlamp run doc.parse` reports it for a
file of that language: `rust`, `python`, `awk`, `kotlin`, `csharp`, `cpp`,
`shell` and so on (the ids are those of the table in
`crates/pathlamp-source/src/detect.rs`). A file named otherwise, `rs.toml`
or `zzz.toml`, is reported as an unknown language and ignored. A language
the table does not have needs a rebuild of pathlamp, whatever file you
write.

A file is `[[definition]]` and `[[reference]]` tables and one `[ignore]`
table. This is `awk.toml` as shipped:

```toml
# A function's name is the word after `function`; any other is a call.
[[definition]]
scope = "entity.name.function"
kind = "function"
after = ["function", "func"]

[[reference]]
scope = "entity.name.function"
kind = "function"

[ignore]
names = ["if", "for", "while", "switch", "return", "print", "printf", "getline"]
```

`scope` is a scope prefix of the language's syntax; `kind` is one of
`module`, `class`, `interface`, `type`, `function`, `method`, `constant`,
`variable`, `macro` or `section`; `within`, `after` and `before` narrow a
rule. The comment at the top of the shipped `rules/rust.toml` in
`crates/pathlamp-highlight/` describes every key.

To start from the shipped file (the commands are for a Unix shell; for
the directory on Windows see [On Windows](#on-windows)):

```bash
mkdir -p ~/.config/pathlamp/rules
pathlamp run sym.rules language=rust | jq -r .rules > ~/.config/pathlamp/rules/rust.toml
$EDITOR ~/.config/pathlamp/rules/rust.toml
pathlamp run sym.outline path=src/main.rs     # the new rules, at once
pathlamp ctl config.reload                     # a running session: read the files again
```

`sym.rules` returns the file in effect for a language (without
`language`, that of the current document): its `source`, which is `builtin`
or the path of your file, and its text as `rules`. A language with no file
is error 1001, `sym.no_rules`.

A file that does not parse is reported with its path and line, in the
start-up message and in the `failures` of `config.reload`, and the shipped
file stays in effect; pathlamp never fails to start over a rule file.
After `config.reload` with a rule file changed, the highlighting of each
open source document starts again by itself: its outline is empty until
that job has finished (`sym.upgraded`), and then has the new rules.
`sym.search` is not complete until `sym.index` has run again, since an
index belongs to the rules that made it. A reload that changes no rule
file does none of this.
### Queries of your own

The default build (its `tree-sitter` feature is on by default) reads ten
languages with a grammar and a **tags query** (`tags.scm`) instead of a rule file. Your own
`queries/<language>/tags.scm` in the configuration directory (so
`~/.config/pathlamp/queries/rust/tags.scm`, the path Helix and
nvim-treesitter users know; on Windows
`%APPDATA%\pathlamp\queries\rust\tags.scm`) **replaces** the bundled query of that
language whole, with the same rules as a rule file: no merging, `<language>`
a language id (`queries/rs/tags.scm` is an unknown language and ignored),
and `sym.rules` shows what is in effect:

```bash
pathlamp run sym.rules language=rust | jq -r .query > ~/.config/pathlamp/queries/rust/tags.scm   # start from the bundled one
$EDITOR ~/.config/pathlamp/queries/rust/tags.scm
pathlamp ctl config.reload
```

`sym.rules` gives `query` (the text), `query_source` (`builtin`, or the path
of your file) and `grammar` (the crate and version the query is for, such
as `tree-sitter-rust 0.24.2`). Write a query for the grammar version the
binary has; one written for another version may not compile. Captures are
`@definition.<kind>` and `@reference.<kind>` with a `@name` inside, the
kinds being those of rule files, and `@reference.call` and
`@reference.implementation`. Rust's `@definition.impl` (a name for the
type of an `impl` block) is pathlamp's own: it makes the block a class
labelled `impl Point` or `impl Display for Point`, and your query may use
it too.

A query that does not compile, captures no `@name`, or captures a kind
outside the vocabulary (`@definition.widget`), and a query for a language
with no grammar (`julia`), are reported with the path and the reason, in
the start-up message and in the `failures` of `config.reload`; the bundled
query stays in effect, and pathlamp never fails to start over a query. A
reload with a query changed acts as for a rule file: the outline of each
open source document follows its new highlighting job (`sym.upgraded`),
and `sym.search` is not complete until `sym.index` has run again. A query
you install has the licence it came with; that is your business, not
pathlamp's.

**In a build without the feature** (`--no-default-features`) the `queries` directory is not read at all and
nothing is reported about it; `sym.rules` has none of the three fields.


## The symbol index and its cache

Nothing indexes a project unasked. `sym.index` does, as a job, and
`sym.search` finds definitions by name in what it left:

```bash
pathlamp run sym.index --wait             # the project of the working directory
pathlamp run sym.search name=dispatch     # another process: answered from the cache
pathlamp ctl sym.index --wait             # the same in a running session
```

The index is cached as one JSON file per project under
`$XDG_CACHE_HOME/pathlamp/index/`, or `~/.cache/pathlamp/index/`
(`~/Library/Caches/pathlamp/index/` on macOS). The next `sym.index` of
the project reads only the files whose modification time or size
changed; `rebuild=true` reads them all. The files walked are the text
files that `.gitignore` and `.ignore` do not exclude, hidden files left
out, and so is a file over 8 MiB. The cache is safe to delete at any
time: deleting it costs the next index, nothing else. Nothing there is
configuration.

## Search history

Every project search (`search.tree`) that starts a job is remembered
for its project, the project root of the current document, else of the
working directory. `search.history` lists the searches, newest first;
`search.recall index=N` runs one again with its stored parameters:

```bash
pathlamp run search.tree pattern=TODO --wait
pathlamp run search.history               # another process: the same list
pathlamp run search.recall index=0 --wait
```

In a session that stays, `index` is one of the list that `search.history`
last gave there, whatever other sessions have searched since. A search of
the session itself, a recall too, ends that list: until `search.history`
is asked again, `index` is one of the list as it is now. Each `pathlamp
run` is a session of its own, so its `index` is always one of the list as
it is now, but for a `run --batch` that asks for the list first.

A search that repeats the newest, recalled or typed, is one entry with
the later time; the same pattern with another option is another entry.
The history is kept as one JSON file per project under
`$XDG_STATE_HOME/pathlamp/search-history/`, or
`~/.local/state/pathlamp/search-history/`
(`~/Library/Application Support/pathlamp/search-history/` on macOS,
`%LOCALAPPDATA%\pathlamp\state\search-history\` on Windows). Without a
home directory in the environment nothing is written and the history
lasts for the session. `search.history_size` (default 200, at least 1)
is how many searches a project keeps, the oldest dropped first:

```toml
search.history_size = 50
```

Deleting the files forgets the history, nothing else.

## Bookmarks

A bookmark is a name for a directory or file of a project, kept between
sessions. The project is the project root of the current document, else
of the working directory. `bookmark.set` names the current directory (or
the directory of the current file) or a `path`; `bookmark.jump` opens it
as a jump, so `nav.back` returns:

```bash
pathlamp run bookmark.set name=docs path=docs
pathlamp run bookmark.list                # another process: the same list
pathlamp run bookmark.jump name=docs
```

A bookmark whose path has since gone is listed with `stale: true` and is
kept until `bookmark.delete name=...` removes it; `bookmark.jump` on it
is error 1001. Bookmarks are kept as one JSON file per project under
`$XDG_STATE_HOME/pathlamp/bookmarks/`, or
`~/.local/state/pathlamp/bookmarks/` (the state directory of the
search history, above). Without a home directory in the environment
nothing is written and the bookmarks last for the session. Deleting the
files forgets them, nothing else.

## Visited files

`nav.visited` lists the distinct files you have opened in the project,
the most recent first, each with `last_visited_at` (Unix seconds):

```bash
pathlamp ctl nav.visited | jq -r '.entries[].path'
```

A file counts when it becomes the current document by any command
(`doc.open`, `nav.goto`, `nav.follow`, `nav.back`, `dir.enter`,
`bookmark.jump` and the rest); directories, result lists and moving
within a file do not. A file seen again moves to the front, and the
list keeps the last 1000. It is kept as one JSON file per project
under `$XDG_STATE_HOME/pathlamp/visited/`, or
`~/.local/state/pathlamp/visited/` (the state directory of the
bookmarks, above), and a session in the same project starts from it.
Without a state directory nothing is written and the list lasts for the
session. A file deleted since is still listed.

## How much a project search finds

A project search (`search.tree`) stops at the first matching line
beyond `search.result_cap` (default 5 000, at least 1). Its result then
says `"capped": true` with `matches` at the cap, and its results
document ends with a line `not listed: more than 5000 matches`. The
cap is also what bounds the memory a search holds, so raise it with
care:

```toml
search.result_cap = 20000
```

The cap is read when a search starts; a search already running keeps
its own.

A file is matched line by line, so the memory a search holds does not
grow with the size of a file; only a pattern that names a line end
(a literal line break, `\n`, `\r`, `[\s\S]`, `(?s).`) or the start or end of the
text (`\A`, `\z`) reads a file whole. To
keep a search quick, a file larger than `search.max_file_size` (bytes,
default 8 MiB; `0` for no limit) is not opened. The result counts these
files as `skipped_large`, and the results document ends with a line
such as `3 files over 8 MiB not searched`:

```toml
search.max_file_size = 33554432
```

Like the cap, the limit is read when a search starts. A file is
counted when its size, from the file system, is above the limit,
before anything of it is read. One difference from matching a whole
text: a match across a lone CR (an old Mac line break) is not found by
a pattern that cannot match a line feed.

## A key that searches one part of a project

`prompt.open kind=project` takes the options of `search.tree` (`path`,
`ignore`, `scope`, `types`, `mode`, `case`, `word`), keeps them while
the prompt is open and gives them to `search.tree` when you accept, the
line as the pattern. Bind it to a key and type only the pattern:

```toml
[keys.document]
"g u" = "prompt.open kind=project path=untracked ignore=false"
"g s" = "prompt.open kind=project scope=types types=sql"
```

The first searches the folder `untracked/` although the ignore rules
leave it out; the second only the `sql` files. The prompt line says
what is in force, for example `project (untracked, ignore off): `, so
you see why the results differ from those of `g /`. A relative `path`
is taken from the project root of the current document (`fs.root`),
wherever pathlamp was started; an absolute one is used as it is. The
options are refused for any other `kind` (error 1002, naming them).

A tip for the folder of your own notes: put it in a `.ignore` file at
the root of the project, and keep that file out of git with a line
`.ignore` in `.git/info/exclude`. Searches by the ignore rules then
leave the folder out, and the key above still finds in it.

## Previews

`dir.preview` shows the start of the entry under the cursor of a
directory listing without opening it. It is a job: a client may call
it on every cursor move, because each call waits
`dir.preview_delay` milliseconds (default 100) before it reads
anything, and a new call for the same directory cancels the one still
waiting. Only the entry the cursor rests on is read.

A file's preview is parsed from at most its first 64 KiB, cut back to
a line ending, and keeps its first `dir.preview_blocks` blocks
(default 64, at least 1); a directory's keeps that many entries. The
preview says `"truncated": true` when there was more.

```toml
dir.preview_delay = 200
dir.preview_blocks = 20
```

Both are read when `dir.preview` is called.

## Going to a definition

`sym.definition` goes to where the name at the cursor is defined: `g d`
in the vi profile, `D` (or `alt-.`) in emacs, `t` in less. One
definition is jumped to. Several are listed, those of the file you are
in first, then those of its directory, then the rest: move to one with
`tab` and follow it with `enter`; going back returns to the list, and
again to where you were. In the less profile `enter` is a line down when
no link is selected and the cursor's line has none.

```bash
pathlamp ctl sym.definition                       # the name at the cursor
pathlamp ctl sym.definition name=dispatch
pathlamp run sym.definition path=src/main.rs line=10 col=5
```

The first time in a session, the project is not indexed: the answer is
what the open documents define, the session starts `sym.index`, and the
status line says `indexing…` while it reads (a project of fewer than
fifty files is done before the word shows). When the index is there the
viewer asks again by itself, unless you pressed a key or used the mouse
meanwhile (a resize does not count): the status line then says
`indexed: N definitions` and the list is shown, or `indexed: no other
definition` when the one followed is the only one. A list of several is
filled in where it is, also when you have moved in it: the cursor stays
on its entry, and only leaving the list cancels. With a prompt open it is
filled in when the prompt closes. When another project was indexed
meanwhile, the list keeps its entries, and its own project is indexed
again. What you type after `:` is asked again
as what a key asks, except a name not found yet, whose line stays in the
prompt for `enter`. If
the index cannot be built, the status line says why. A script's
`sym.definition` is not asked again: it has `complete`.
A name nothing defines is error 1001, whose message says when the
project is not indexed; then too the viewer asks again by itself when
the index is there, unless you pressed a key, and follows a single
definition with `indexed: 1 definition`. A position on no name is
error 1002. A single
definition is followed also before the index is there, and the status
line then says `not indexed yet: there may be more definitions`.

Of a name with more than 200 definitions the first 200 are listed, and
the last line counts the rest. `pathlamp run sym.definition` opens
nothing: its result is the list.

The name is the one the session's cursor is on: in the cursor mode
(`v`, `esc v` in less) the character the column cursor stands on, so
move it onto the name with `w`, `f` and the like and press the key.
Outside the mode it is the first column of the cursor's line, or,
until the cursor leaves the line, the match a search landed on or the
character the mode was left on. The first column of an indented line
is no name, and the status line says to use the cursor mode. In the less
profile `t` is go to definition in the cursor mode too, which
therefore has no till motion there.

## Finding references

`sym.references` lists where the name at the cursor is used: `g r` in
the vi profile, `R` (or `alt-,`) in emacs, `T` in less, which has it in
the cursor mode too. The answer is always a list, also for one use,
ranked as definitions are, and two uses on a line are two entries.
Follow one with `enter`, going back returns to the list.
The name is read as `g d` reads it, and a definition is not a use.

```bash
pathlamp ctl sym.references                       # the name at the cursor
pathlamp run sym.references name=dispatch
```

Uses are found by name alone, from the scope rules, with no check of
scope or type: a common name lists the uses of every definition that
shares it. Files without a rule file have no uses to list. Until the
project is indexed the list is what the open documents hold, and its
last line says `(indexing: there may be more references)`; the viewer
fills it in when the index is there, as a list of definitions, and the
status line says `indexed: N references`. A name used nowhere is a list with
the one line `no references to <name>`. Beyond 200 uses the last line
counts the rest.

## Tags files

A `tags` file in the project root, as `ctags` writes it, sharpens
`sym.definition` and `sym.search` (`match=prefix`) with no setting and
no tool of pathlamp's own: where the file has an entry for the name,
its entries are the answer, and `source` says `tags`. Where it has
none, the index answers as before. Nothing is generated: pathlamp never
runs `ctags`, so the file is the one your project or your editor
already keeps.

* The extended format is read, with a line number or an ex pattern
  (`/^fn main() {$/`) as the address. A pattern that matches no line
  of its file any more is not a candidate, and every entry is checked
  against the file it names, which must be inside the project, as the
  index's answers are. A pattern longer than 512 bytes is not matched,
  and one question compares at most 8 MiB of source lines against
  patterns; the entries left are not candidates, so a hostile file
  cannot stall the viewer. Emacs's `TAGS` format and the JSON output
  of Universal Ctags are not read.
* A source file that an entry names is read when it has at most 8 MiB
  (2 MiB to look for a pattern in it), and those of one question as long
  as they have at most 32 MiB together. One above that gives no candidate
  and is said to be [left out](#a-projects-settings-files-that-are-left-out).
  An entry with a line number is checked against the text of an open
  document, whatever its size.
* A file whose header says `!_TAG_FILE_SORTED 1` (what Universal and
  Exuberant Ctags write by default) is searched without reading it
  whole, so a large file costs next to nothing. A file with no header,
  or `0` or `2` (sorted ignoring case), is read from start to end on each
  question, and only when it is at most 8 MiB. Have `ctags` write it
  sorted.
* A question reads at most 8 MiB of the file. A larger one that is not
  sorted, and one with a line that has no end, give no answer: the index
  answers, and the file is said to be left out.
* The kind comes from the `kind:` field when there is one, else from
  its letter (`f` function, `m` method, `c` `s` `g` `u` class, `i`
  interface, `t` type, `d` macro, `v` `l` variable, `e` `C` constant,
  `n` `p` `M` module); any other is a variable.
* A tags file has definitions only: `sym.references` never uses it.
* A file that is rebuilt while pathlamp runs is read again on the next
  question.
* Each candidate says whether it is `stale`: its source file was
  modified after the `tags` file was. A stale entry is still listed
  and still outranks the files' own answer; in a list its line ends in
  ` (stale)`. pathlamp never runs `ctags` to refresh it.

```bash
ctags -R .                                        # Universal Ctags
pathlamp run sym.definition name=dispatch
```

## codegraph

A project that has a `.codegraph/` directory in its root, which the
[codegraph](https://github.com/colbymchenry/codegraph) program made,
and `codegraph` on `PATH`, gets its definitions from codegraph as well:
`sym.definition` asks it, and `source` says `codegraph` when it has the
name. Where it has none, or is not there, or fails, the files' own
answer stays. With no setting and nothing to install for pathlamp:
neither the directory nor the program means no `codegraph` and no
process started.

* What is run is `codegraph query NAME --json --path ROOT --limit 200`
  (for `sym.callers` and `sym.callees`, `callers` or `callees` in place
  of `query`; and after a list of callers or callees,
  `codegraph status --json ROOT`, for the time of its last scan), with
  `ROOT` the project's root, and nothing else. `NAME` reaches it
  only when it is an identifier (letters, digits and `_`); any other
  name is answered by the files alone. The program is found in the
  absolute directories of `PATH` only, never in the project, and has no
  shell, no input and none of the `PATHLAMP_*` variables of a user
  command.
* codegraph sends anonymous usage data unless it is switched off, so
  pathlamp gives it `DO_NOT_TRACK=1`: reading a file here never causes
  a network call you did not ask for.
* The run takes longer than a frame, so in a viewer the files answer
  first and the codegraph answer follows as a job: `sym.upgraded` is
  published and the list is asked again. Under `pathlamp run` the
  answer is complete at once. `pathlamp ctl sym.definition name=... --wait`
  prints the upgraded one. A run that takes more than 5 seconds is
  ended with everything it started; one that exits with an error, or
  prints what is not a list of nodes, gives no answer, and the reason
  is in `failed` and in `job.status`.
* codegraph's `query` is a fuzzy search: only the nodes whose name is
  the name asked for are definitions. Each is located in its file as
  every external index's answer is: the name must be on the line
  codegraph says, in a file inside the project.
* pathlamp never writes in `.codegraph/` and starts no scan or update:
  the index is as fresh as your own use of codegraph keeps it. codegraph
  itself keeps a write-ahead log there and, under an agent, a daemon
  (`daemon.pid`, `daemon.sock`, `daemon.log`).
* Each candidate says whether it is `stale`: its file was modified
  after codegraph recorded it, by the node's own `updatedAt` for a
  definition and, for a caller or callee, which has none, by the
  `lastIndexed` of `status --json`. When there is no time (the `status`
  run fails, or has none) the candidate has no `stale` field: unknown
  is not said to be stale. A stale answer is still listed, and in a list
  its line ends in ` (stale)`. pathlamp never asks codegraph to scan.
* On Windows npm installs the program as `codegraph.cmd`, a script
  that may look for `node` in the working directory first. pathlamp does
  not run it: there is no `codegraph` provider, and the files answer.
* `sym.references` and `sym.search` do not use it yet; `sym.callers`
  and `sym.callees` do (below).

```bash
pathlamp run sym.definition name=dispatch
```

## Callers and callees

`sym.callers` lists what calls a function and `sym.callees` what it
calls, one level each (no callers of callers). The answer is a list
like `sym.references`', which a client can open, follow and mark, and
the name is read as there: `name=`, or the identifier at a position.
They have no key yet.

```bash
pathlamp run sym.callers name=bump
pathlamp ctl sym.callees name=run --wait
```

* From the files alone, with the tree-sitter grammars (the default
  build), a call of the name whose innermost function or method is `f`
  is "`f` calls the name": each line is `path:line: in f: <the line>`,
  one per call site. `sym.callees` is the reverse: the call sites
  inside the extent of a definition of the name, `path:line: <the
  line>`. This is as accurate as `sym.references`: by name alone, so a
  common name lists the calls of every function that shares it. A call
  outside any function, and a file the scope rules read (they know no
  extents), give nothing.
* A project with a `.codegraph/` directory and `codegraph` on `PATH`
  (see above) says which functions call or are called. Its answer
  replaces the files' when it has any; an answer with no entries leaves
  the files'. Each function it names is listed as the call lines the
  files have of it, in the form above, `source` saying
  `codegraph+tree-sitter`; one the files have no call for (no grammar,
  say) is listed as its definition, `source` saying `codegraph`. So
  the list has the same lines however often it is asked. A list cut
  at 200 functions ends with `not listed: N more`. As for definitions,
  a viewer shows the files' answer first and the job's upgraded one
  replaces it; `ctl ... --wait` prints that.
* Nothing known gives a list with the one line `no callers of <name>`
  (or `no callees of <name>`). The line ends in `an external index has not
  answered` when `codegraph` failed or its job was cancelled; ask again to
  have it asked again.
* Until the project is indexed the list says that it is indexing and
  that there may be more; a viewer fills it in when the index is there,
  as it does references, and the status line says `indexed: N callers`
  (or `callees`).

## User commands

A program of your own becomes a command: declare it under
`[commands.<name>]` and it is `user.<name>`, callable from the prompt,
`pathlamp ctl`, `pathlamp run` and key bindings like any other command,
listed by `rpc.discover`.

```toml
[commands.word_count]
run     = "~/.config/pathlamp/bin/word-count.sh"
mode    = "async"
stdin   = "none"
stdout  = "ignore"
timeout = "5s"
```

**A user command runs with your own authority.** pathlamp does not
sandbox it, check it or ask before starting it: it can do whatever you
can do in a shell. Declare only programs you trust, as you would put a
line in your shell's startup file. Only your configuration directory is
read (the base file, the profiles, the user file); a repository you
read cannot declare a command.

| Field | Value |
|---|---|
| `run` | required. The program and its fixed arguments, split on whitespace: no shell, no quoting, nothing substituted. `~/` is your home directory, an absolute path is taken as written, and a bare name is looked up on `PATH`, never in the working directory or the project; a relative path such as `bin/tool` is never run. On Windows the extension may be left out ([below](#programs-on-windows)). The program is looked up each time the command runs |
| `mode` | `async` (the default), `filter` or `foreground`. `async` and `filter` run as a job: the command returns a handle at once and the program runs on a worker, so pathlamp keeps drawing and taking keys. A `filter` is the same job with a required `timeout`; a caller that wants the result waits with `--wait` (`pathlamp ctl`, `pathlamp run`). `foreground` hands the terminal to the program, for an editor or anything interactive: pathlamp gives the terminal back as it does on Ctrl-Z, stops reading keys, and waits, drawing nothing and answering no request, until the program exits; then it takes the terminal over again and redraws in full. Every key typed meanwhile is the program's, Ctrl-C and Ctrl-\\ reach the program and never end pathlamp, and the command returns a job handle whose job has already finished, with the exit status and empty `stdout` and `stderr`. Without a terminal (`pathlamp run`, `serve --headless`) the program runs on pathlamp's own standard streams. A `foreground` program that sends a request to its own session (`pathlamp ctl …`) waits until its `timeout`, or for ever without one, since the session answers nothing while the program runs: use `async` for such a program |
| `stdin` | `selection`, `document` or `none`. `selection` is the text of the current selection as `y` would copy it (`sel.get`'s `taken.text` where it has one, the whole lines of a selection by lines, else its `text`), and empty without one (or without a client); `document` is the open document's text, as `doc.text` reports it (not the file's bytes read again); `none`, and the default, is a closed input. The program never reads pathlamp's terminal, except a `foreground` program that declares no `stdin`: it reads the terminal (pathlamp's own standard input when there is none) |
| `stdout` | `commands`, `status` or `ignore` (the default): what the program's standard output does, below |
| `timeout` | a duration in a string: a whole number above zero and a unit, `ms`, `s` or `m`, with no space (`"200ms"`, `"5s"`, `"1m"`). Required for `filter`; for the other modes optional, and without it the program may run as long as it likes. When it passes, the program and everything it started are ended (asked to stop, and after half a second made to; for `foreground`, the program alone), and the job fails with error 1005 (`user.timeout`, `data.timeout` the value written). `job.cancel` ends the program the same way. A `filter` without a `timeout`, or any `timeout` that is not in this format, is reported with its file and line and not registered |

`pathlamp ctl user.word_count` returns a job handle,
`{"job":"j3","state":"running"}`. `job.status`, `job.wait`, `job.list`
and `--wait` follow it, and `user.finished` is published when it ends.
Its result is `exit` (the exit code; `null` when a signal ended the
program), `stdout` and `stderr` (the program's output, each kept up to
1 MiB, invalid UTF-8 replaced) and `truncated` (either stream was cut).
A program that exits with a non-zero code is a finished job with that
code, not an error. A program that is not there or cannot be started is
error 1004 (`user.program_missing`) at once, and no job starts. Loading
(at start-up and at `config.reload`) looks the program up the same way
a run does, and a program that is not there is a configuration warning
with the file and line of its table (`config.sources` and the start-up
message show it); the command is still registered, for the program may
be installed later. A user command takes no parameters. The program is given its context in
seven environment variables:

| Variable | Value |
|---|---|
| `PATHLAMP_SOCKET` | the path of the session's control socket |
| `PATHLAMP_SESSION` | the session's name (as `session.info` reports it) |
| `PATHLAMP_FILE` | the absolute path of the current document |
| `PATHLAMP_LINE`, `PATHLAMP_COL` | the current location, 1-based |
| `PATHLAMP_LANG` | the current document's language, such as `rust` |
| `PATHLAMP_ROOT` | the project root, as `fs.resolve` finds it; not the working directory |

A variable whose value does not exist is **unset**, never empty: no
`PATHLAMP_SOCKET` and `PATHLAMP_SESSION` in `pathlamp run`, which has no
socket; no `PATHLAMP_FILE` when the current document is not a file on
disk (a directory, a list of results, the help, standard input); no
`PATHLAMP_LANG` for a document without a language (markdown, plain
text). A value pathlamp itself inherited under these names is never
passed on. Large data goes on the standard input (`stdin`), never in
the environment. The program's working directory is pathlamp's own.
The rest of pathlamp's environment (`PATH`, `HOME`, `EDITOR`) is
passed on.

What the standard output does, once the program has ended:

* `stdout = "commands"`: each line is a command, run in order: a
  command string as a key binding or `pathlamp ctl` takes it
  (`nav.goto path=notes.md line=12`), or a JSON-RPC request object on
  one line (`{"jsonrpc":"2.0","method":"nav.back"}`), whose `id` is
  ignored. Blank lines are skipped. Each line is checked as a request
  on the socket is (the method, its parameters, at most 1 MiB). A line
  that is neither, or that fails, is reported and the next one still
  runs. The results are dropped, and nothing is answered: a script that
  wants an answer calls `pathlamp ctl` itself. The result gains
  `commands`: `ran`, how many lines ran, and `failed`, one
  `{line, text, error}` for each line that did not (its number from 1,
  its first 4 KiB, and why). The lines run even when the program exits
  with a non-zero code. A line that runs a user command starts it again
  as a new job, so a program whose output names itself runs again and
  again, as a shell script that calls itself does.
  The lines wait for a [large file](#a-large-file-and-your-programs).
* `stdout = "status"`: the whole output, trimmed, is a message, never
  run: the result gains `status`, its first 4 KiB.
* `stdout = "ignore"`: nothing is done with it.

**What a finished command says in the status line.** The viewer reads
`user.finished` and shows, in the status line's message slot, what a
user command or a hook (named `hook:<event>`) came to: the `status`
text; for a non-zero exit, `user.<name>: exit <n>` and the first line
of stderr; for a `commands` result with failed lines, `user.<name>: <k>
lines failed:` and the first failure's message; for a timeout,
`user.<name>: timed out`. Stderr of a program that exited 0 is shown
alone, ahead of a `status`. A pairing (`user.send_pane`) says `paired
with <pane> (<command>)`, and a send that succeeded `sent to <pane>
(<command>)`, its `status`; the command is left out where it is not
known, as for kitty and wezterm. A refused pairing or send, and a pane
list that cannot be read (an error of a kind `send.*`), says the error's
message. Only the first line is shown, with control and bidirectional
characters replaced, cut to the room like every message; the next key's
command clears it. A result with nothing to say leaves the message as it
was.

**Output can steer pathlamp.** A `commands` script that prints text
from the document or the selection into a line
(`echo "nav.goto path=$selected"`) lets that text choose what runs;
quote it, or check it first.

The result keeps `exit`, `stdout` and `stderr` whatever `stdout` says.
It is what `--wait` prints and what `user.finished` carries; for a
`commands` program the job finishes, and `user.finished` is published,
after its lines have run. A `foreground` program writes to the
terminal, so its output is never run, whatever `stdout` says.

The output is waited for as long as a program that yours started has it
open, also past the `timeout`: one that is to go on by itself must send
its output elsewhere, as with `>/dev/null 2>&1 &`.

So must one that is to go on when pathlamp has ended. Its output is read
through a pipe, which ends with pathlamp, and on Linux and macOS the next
thing the program writes then ends it too (`SIGPIPE`), with whatever it
had not saved. This holds for a user command or a hook in the mode
`async` or `filter`, whatever `stdout` says, since the result has the
output. To open an application, use `user.open_with`, whose programs [go
on](#opening-a-file-with-another-program), or start it from a script with
its output sent elsewhere.

The name is lower-case letters, digits and underscores, starting with a
letter. A declaration with another name, without `run`, or with a value
that is not one of the choices is reported with its file and line and
not registered; the other declarations of the file still are. An
unknown field is reported and ignored. A declaration in a later layer
replaces one of the same name in an earlier layer (base, profiles, user
file). `config.reload` replaces the whole set: a command removed from
the file is gone (-32601), and a key binding may name a command added.

pathlamp ships two commands in this namespace too, `user.open_editor`
([The editor](#the-editor)) and `user.open_with` ([Opening a file with
another program](#opening-a-file-with-another-program)). A declaration
named `open_editor` or `open_with` replaces the command pathlamp ships
under that name: it is then your program, with no parameters and its
own mode, as any user command. Once the declaration is gone from the
file, `config.reload` brings the shipped command back.

### A large file and your programs

The viewer shows a file of more than 256 KiB as plain text at once and
parses it beside the keys; the status line says `reading…` meanwhile. The
lines that a program prints (`stdout = "commands"`) wait for that, in a
user command and in a hook:

* While the current document is still being parsed, the next line waits, the
  first one too. So after `nav.goto path=big.md` a line
  `view.goto target=heading direction=next` finds the headings. After
  `doc.reload` the next line waits until the new text is there.
* After the last line the job waits in the same way before it finishes, so
  whoever waited for it (`--wait`, `user.finished`) finds the document
  parsed. A program that prints no line waits for nothing.
* The viewer answers keys and other requests meanwhile, and the lines go on
  from where the reader is then. The lines of another program wait only
  if the current document is still being parsed when their turn comes.
* The wait ends too when the parsing fails or is cancelled, and when the
  document is closed; the next line then runs on what there is. When the
  job of the program itself is cancelled, the lines that are left do not run.

The program itself does not wait. One that you start while the status line
says `reading…` has no `PATHLAMP_LANG`, and when it asks back with
`pathlamp ctl doc.outline` it is answered about the plain text, with
`complete` false. `doc.info` then names the `job` to wait for with
`job.wait`. A hook on `doc.opened` [starts later](#hooks) and need not.

### Programs on Windows

A program that pathlamp starts, be it a user command's `run`, the
editor, an `[open_with.<ext>]` rule's or `git`, is found on Windows
without its extension: `git` is `git.exe`, `code` is `code.cmd`. Each
absolute directory of `PATH` is searched for the name with `.com`,
`.exe`, `.bat` and `.cmd` before the next one is, in the order in which
`PATHEXT` lists them; the other types in `PATHEXT` are left out, for
Windows cannot start such a file by itself. The same goes for a program
written with its directory. A name that ends in one of the four is
looked for as it is, and a file without an extension is never started.
Unlike in `cmd`, the working directory is never searched.

The same holds for what a script calls. `cmd`, which runs every `.bat`
and `.cmd`, looks in the working directory before `PATH`, so a
repository with a `node.exe` of its own could have it run by an editor
that is a script. pathlamp therefore sets the environment variable
`NoDefaultCurrentDirectoryInExePath` to `1` for each program it starts,
and `cmd` then looks on `PATH` only. (A file that Windows itself opens
in its associated program, for want of an `[open_with.<ext>]` rule, does
not get the variable.)

The variable reaches everything that program starts in its turn. In a
`cmd` opened from pathlamp, a script in the working directory is run as
`.\build`, not `build`. If you have the variable set already, pathlamp
leaves its value alone, but no value turns it off: Windows only looks at
whether it exists. To have the working directory searched again, remove
the variable where you need that, in the script or at the prompt of that
`cmd`:

```bat
set "NoDefaultCurrentDirectoryInExePath="
```

## Hooks

A hook runs a program of your own when an event happens, without
polling: `[hooks."<event>"]` holds the same five fields as a
`[commands.<name>]` table, and the program runs as a user command's
does, with the same environment, standard input and handling of its
output. The event name has a dot, so it is written in quotes.

```toml
[hooks."doc.opened"]
run    = "~/.config/pathlamp/bin/on-open.sh"
stdout = "commands"

[hooks]
rate_limit = 20
```

**A hook runs with your own authority**, as a user command does, and
on events anything that talks to the session can cause (a script that
runs `pathlamp ctl doc.open`). Only your configuration directory
declares hooks; a repository you read cannot.

A hook has no command name of its own: it cannot be called, only
triggered. Each run is a job whose command is `hook:<event>`
(`hook:doc.opened`), listed by `job.list`, and `user.finished` is
published when it ends, its `command` naming the hook. There is one
hook per event; a hook in a later layer replaces one on the same event
in an earlier layer, and `config.reload` replaces the whole set. A hook
whose program is not there does not run, and is reported twice over:
as a configuration warning with the file and line of its table, at load
and at `config.reload`, and, when its event is next handled, as a
`user.finished` with error 1004 (`user.program_missing`) and no job,
which the viewer shows in the status line as `hook:<event>: program
missing`. That message comes once per hook until the next
`config.reload`, so a hook on a frequent event does not fill the line.
The hook is kept, and runs once its program is there.

The environment is the session's state when the event is handled,
which is in the same turn as it was published, but for a large file (see
below): for `doc.opened`, `PATHLAMP_FILE` is the file just opened. `doc.opened` comes for every
open, however the document got there: `doc.open`, the directory pane,
a link, the file finder, a results list, `nav.goto`, and going back to
a document that was closed. Moving to a document that is open already
is no open and publishes nothing.

**A large file**, of more than 256 KiB, is shown as plain text before it
is parsed. The hook on `doc.opened` starts when it is parsed, or when the
parsing has failed or was cancelled, and not at all when the document was
closed before. So a program that asks back with `pathlamp ctl` finds the
headings and the blocks. If you have gone on to another document by then,
`PATHLAMP_FILE` and the other variables, and the `document` on the standard
input, are still those of the file that was opened; the lines it prints
run where you are. A hook on `doc.opened` with `mode = "foreground"` takes
the terminal at that time too, which for a very large file may be some
seconds after the opening. The hook on `doc.reloaded` does not run when the
parsed document takes the place of the text, for the file has not changed;
the event itself is published on the socket. The lines that a hook prints
wait for a large file as [those of a user
command](#a-large-file-and-your-programs) do.

The events published today are `doc.opened`, `doc.closed`,
`doc.reloaded`, `doc.progressed` and `doc.finished` (highlighting and
implicit links), `dir.finished` (a preview), `job.finished` (every
job), `search.progressed` and `search.finished`, `sym.progressed`,
`sym.finished` and `sym.upgraded`, and `user.finished`. A hook on any
other name, such as `nav.moved`, which the command reference lists but
nothing publishes yet, loads with a warning naming its file and line
and is kept, so it runs if the event ever comes. A name that cannot be
an event (no dot, an upper-case letter), and a declaration with a
problem a command would have (a `filter` without `timeout`), is
reported and not loaded.

**A hook does not run for what it caused.** The events published while
a `commands` hook's lines run, and the events of the hook's own job
and of every job its lines start (`job.finished`, `user.finished`), are
caused by that hook and by whatever caused it. A hook never runs for an event it caused, directly
or through other hooks; another hook does. So a hook on `doc.opened`
whose lines open a document does not run again for that open, and a
hook on `job.finished` does not run again when its own job finishes. The
same holds for a large file that a hook's line opens or reloads, though the
event comes later. When somebody else, or a change of the file, has asked for
the same reload, the hook runs for that.

**At most `hooks.rate_limit` runs a second** (default 20, at least 1)
for each hook. Events beyond it in the same second are dropped for that
hook, never queued, so a hook cannot build a backlog. A change with
`config.set` applies to the next event.

## The editor

`user.open_editor` opens the current document in your editor at the
line and column you are reading, and gives it the terminal as a
`foreground` user command does: pathlamp waits, drawing nothing, until
the editor exits, then takes the terminal over again. It returns a job
handle whose job has already finished, with the editor's exit status,
and `user.finished` carries it, so an editor that exits with an error
shows `user.open_editor: exit <n>` in the status line. The key `E` runs
it in every key profile; `[keys.document]` binds it to another key, or
`E` to something else, and `pathlamp ctl user.open_editor` runs it in a
running session.

The editor is the first of these that is set or found, each read
when the command runs:

1. `VISUAL`,
2. `EDITOR`,
3. the option `editor.command`,
4. the platform's default editor on `PATH`: `editor`, else `vi`; on
   Windows `notepad` ([how a program is found
   there](#programs-on-windows)).

The default is what git falls back on too. On Debian and Ubuntu,
`editor` is the editor the system's `editor` alternative names
(`update-alternatives --config editor`), and it is given the line in
the `+LINE` form, which nano, vim and the other alternatives accept.

A value that is empty, only whitespace or not UTF-8 counts as unset.
Each is the program and its fixed arguments, split on whitespace, with
no shell, and the program is found as a user command's `run` is (`~/`,
an absolute path, else `PATH`). With none set and no default on `PATH`, the command is error 1004
(`editor.none`), its message naming what was tried, and nothing starts. The document must be a file on
disk: with none open it is 1001 (`doc.no_current`), and for a
directory, a list of results, the help or standard input 1003
(`doc.not_a_file`). An editor that is not there is 1004
(`user.program_missing`), as for any user command.

```toml
[editor]
command = "hx"
```

A GUI editor returns at once unless it is told to wait for the file to
be closed: put its wait flag in the variable or the option yourself
(`EDITOR="code --wait"`, `subl -w`). pathlamp never adds it. Without
it the editor returns at once, before you have saved anything, so
nothing is reloaded then: in a viewer the file watcher reloads the
later save (see "Files that change"), and under `pathlamp run`, which
has no loop and watches nothing, nothing does.

When the editor returns, pathlamp looks at the file's length and
modification time, and if either differs from what it was before the
editor started, reloads the document as a `doc.reload` does: one
revision higher, `doc.reloaded` published, and your reading position
found again by the stages described under "Files that change"
(`exact`, `text`, `heading` or `line`), so you are back at the same
place in the new text, or the nearest earlier one. In a viewer the
status line says `reloaded`, as for any reload. This happens also when
the editor exits with an error, since you may have saved before
quitting, and `user.finished` still carries the exit status. A file
you did not change is not reloaded, and a file that is gone stays
shown as it was. A rewrite that keeps the length and falls within the
filesystem's modification-time resolution goes unnoticed by this
check; in a viewer the watcher catches it.

pathlamp adds the file and the position after your words, in the form
the editor understands, taken from a table of editors: the first word's
file name, without a directory and without `.exe`, `.cmd` or `.bat`,
picks the row. An editor the table does not know gets `+LINE` and the
file, as `less` gives it. The file is always one argument, as it is,
never split or quoted.

A file of your own, `editors.toml` in the configuration directory, goes
over the shipped table:

```toml
[fallback]
args = ["+{line}", "{file}"]

[[editor]]
names = ["vi", "vim", "nvim"]
args = ["+call cursor({line},{col})", "{file}"]

[[editor]]
names = ["code", "cursor", "windsurf"]
args = ["--goto", "{file}:{line}:{col}"]
wait = "--wait"
```

`args` are the arguments added after your words; `{file}`, `{line}`
and `{col}` are replaced in each, alone or inside one, and a row that
names no `{col}` gives the line alone. `names` are the program names
the row is for. An entry replaces the shipped row for every name it
lists, and a name no row had is added; your `[fallback]` replaces the
shipped one. `wait` and `verified` are documentation: the flag that
keeps the editor in the foreground, and `verified = false` for a form
not confirmed from the editor's own help or manual. A file that does
not parse, or an entry without `args`, is reported with its file and
line (`config.sources` shows it), and the shipped table stays in
effect. `config.reload` reads the file again.

The shipped table:

<!-- editors: generated from crates/pathlamp-ext/editors.toml -->
| Editor | Arguments added | Wait flag | Verified |
|---|---|---|---|
| `vi`, `vim`, `nvim` | `+call cursor({line},{col})` `{file}` | — | yes |
| `hx` | `{file}:{line}:{col}` | — | yes |
| `micro` | `+{line}:{col}` `{file}` | — | yes |
| `zed` | `{file}:{line}:{col}` | `--wait` | no |
| `subl` | `{file}:{line}:{col}` | `-w` | yes |
| `nano` | `+{line},{col}` `{file}` | — | yes |
| `kak`, `emacs`, `emacsclient` | `+{line}:{col}` `{file}` | — | yes |
| `code`, `cursor`, `windsurf` | `--goto` `{file}:{line}:{col}` | `--wait` | yes |
| `mcedit` | `+{line}` `{file}` | — | yes |
| `joe`, `pico` | `+{line}` `{file}` | — | no |
| `notepad++` | `-n{line}` `-c{col}` `{file}` | `-multiInst` | yes |
| `notepad` | `{file}` | — | no |
| any other | `+{line}` `{file}` | — | — |
<!-- /editors -->

## Opening a file with another program

`user.open_with` opens a file in the program that suits it, for the
files pathlamp cannot show: images, PDFs, anything a viewer of its own
reads better. Its parameter `path` is resolved as `nav.goto` resolves
one; without it, the command opens the current document's file (1001
`doc.no_current` with none open, 1003 `doc.not_a_file` for a directory,
a list of results, the help or standard input). A path that does not
exist is 1001 (`fs.not_found`) and one that cannot be read 1003
(`fs.unreadable`); nothing starts in either case. A directory is
passed on, for a file manager to show. No key is bound to it; bind one
in `[keys.document]`, or run it with `pathlamp ctl user.open_with
path=FILE`.

The program is the rule for the file's extension, else the platform's
opener. A rule is a table `[open_with.<ext>]`, named by the extension in
lower case and without the dot; the file `Paper.PDF` is looked up as
`pdf`. The extension is the last one (`a.tar.gz` is `gz`), and a dotfile
such as `.bashrc` has none and goes to the opener. A rule has the five
fields of a `[commands.<name>]` table ([User commands](#user-commands)):

```toml
[open_with.pdf]
run = "zathura"

[open_with.png]
run = "feh --scale-down"

[open_with.html]
run  = "open -W"          # macOS; `xdg-open` on Linux returns at once
mode = "foreground"
```

`run` is required. `mode` is `async` unless the rule says otherwise, so
that a viewer with a window does not hold pathlamp's terminal; a
program that wants the terminal, or that has to be waited for, is
`foreground`, as for a user command. `stdin`, `stdout` and `timeout`
work as they do there; the file is the program's last argument, never
its input, and the input is closed unless the rule says otherwise. The
file is one argument, as it is, never split or quoted. A key that is
not lower-case letters and digits (`[open_with.PDF]`,
`[open_with.".pdf"]`), a rule without `run` and a field that is not
valid are reported with their file and line (`config.sources` shows
them) and the rule is not used; the other rules of the file still are.
A rule in a later layer (base, profiles, user file) replaces one for
the same extension in an earlier layer, and `config.reload` reads them
all again.

A file without an extension, or with one no rule names, goes to the
platform's opener, with the file as its last argument:

| Platform | Opener |
|---|---|
| Linux and other Unixes | `xdg-open` |
| macOS | `open` |
| Windows | the shell's `open` (`ShellExecuteW`): no program is started by pathlamp and no command line is built, so nothing in a file name can run as a command; a failure is `exit` 1 with the reason in `stderr` |

The opener runs `async`, with its input closed and its output ignored.
On a desktop it knows, `xdg-open` returns at once, before the viewer has
shown the file; on another it may run the application itself and return
when that ends. It says by its exit status that there is no application
(3) or that opening failed (4): a nonzero exit of the opener, as of a
rule's program, is not an error of the command but shows in the status
line as `user.open_with: exit <n>`. What it wrote about the reason is not
shown; run `xdg-open FILE` in a shell to see it. A markdown file with a
rule for `md` goes to that program. A program that is not there is 1004
(`user.program_missing`).

**The application goes on when pathlamp has ended**, whether you quit it
or closed its terminal. The output of the opener goes nowhere, and so does
that of a rule that is `async` with `stdout = "ignore"`, as a rule is when
it says nothing else: `stdout` and `stderr` of the result are empty. A
rule that uses the output (`stdout = "status"` or `"commands"`) or is a
`filter` has it in its result, as a user command has, and its program is
ended when it writes after pathlamp has ended.

On Windows the shell's `open` runs a file whose type is a program or a
script: `.exe`, `.bat`, `.cmd`, `.ps1`, `.js` and `.vbs` (Windows
Script Host, with the reader's rights), `.hta`, `.msi`, `.jar`, `.lnk`,
`.url`, `.reg` and others, and every type in `PATHEXT`. So it does with
the scripts of a language that is installed (Python's `.py`, `.pyw`,
`.pyz` and `.pyc`, `.sh` with Git for Windows, `.rb`, `.pl`), app
packages (`.msix`, `.appx`, `.appinstaller`), Java Web Start files
(`.jnlp`), Excel and Office add-ins (`.xll`, `.vsto`), compiled help
(`.chm`), troubleshooting packs (`.diagcab`, `.diagcfg`), Windows updates
(`.msu`), provisioning packages (`.ppkg`) and Windows Sandbox files
(`.wsb`). Other types may contact a server when they are opened (`.rdp`,
`.theme`, `.themepack`, `.deskthemepack`, `.website`, `.library-ms`,
`.search-ms`, `.searchconnector-ms`), or are mounted as a disk (`.iso`,
`.img`, `.vhd`, `.vhdx`). A file of any of these types is opened only
when an `[open_with.<ext>]` rule names its type; otherwise
`user.open_with` fails with 1003 (`open_with.executable`) and starts
nothing. A rule cannot name a type with a `-` in it, such as
`.library-ms`, so `user.open_with` never opens such a file. The type
is compared without regard to case, and is the one Windows sees
(`build.js.` is a `.js` file). In a name with a `:`, which names a stream
of a file, each part is judged: `notes:build.js` is refused too.

A link or a short name is judged also by the file it leads to: a link
`note.txt` to `build.js` is refused, and so is `EVIL~1.THE`, the short
name of `evil.theme`. The rule is still chosen by the name you give, so
a rule for `txt` opens that link, and a rule for `js` opens `build.js`
by its own path only. When Windows cannot tell which file a name leads
to, the file is not opened without a rule (1003, `fs.unreadable`).

A program that lies beside the named file is never run in its place:
`LICENSE` opens `LICENSE`, also when there is a `LICENSE.exe`.

To read `build.js` in an editor, add a rule:

```toml
[open_with.js]
run = "notepad"
```

On Linux and macOS no file is refused for its type.

A declaration `[commands.open_with]` replaces the command altogether
([User commands](#user-commands)).

## Sending to a terminal

`user.send_zellij`, `user.send_tmux`, `user.send_kitty` and
`user.send_wezterm` hand a text to a pane or window of another terminal
session, such as the one where a coding agent runs, by the terminal's or
multiplexer's own remote-control program. Their parameter is `text`:

```
pathlamp ctl user.send_zellij text="Explain this function"
```

The text goes in as one bracketed paste, so the program in the pane
sees it as pasted text and not as typed keys. It is not sent for you to
read back: the job's result is the program's `exit`, `stdout` and
`stderr`, and a nonzero exit shows in the status line as
`user.send_zellij: exit <n>: <what it said>`. No key is bound to them;
the key `S` sends what is selected ([below](#a-key-for-sending)).

Where it goes is chosen for the viewer that is running, never in a
file. A pane is a fact about one viewer and one agent pane while both
live: zellij numbers panes per session, so `terminal_3` is another
program in another session, and a stale number does not fail, the text
arrives in whatever has it (and with `submit = true` it runs there). So
there is no default, and **no pane is an error**: a send to a tool with
no pane set and no `pane` given is 1004 (`send.no_target`), whose
message names `user.send_pane`, and starts nothing.

`user.send_pane` sets the pane of one tool for this running viewer:

```
pathlamp ctl user.send_pane tool=zellij pane=terminal_3
```

or `:user.send_pane tool=zellij pane=terminal_3` at the command prompt
of the viewer. In zellij and tmux you need not type an id: [pick the pane
from a list](#picking-the-pane-from-a-list). To read the panes as a
document, `user.send_panes` (the command prompt: `:user.send_panes`) lists
the terminal panes of the viewer's own zellij session and opens them as
`results:user.send_panes`, one line each with the id, the command, the
directory and the title, and a first line saying how to pair, such as:

```
terminal_2  /usr/local/bin/claude  ~/devel/project  ✳ Orchestrator
terminal_4  claude  ~/devel/project  ✳ Review
terminal_0  /bin/bash  ~/devel/project  bash
```

Panes whose program is a known agent (`claude`, `codex`, `gemini`,
`aider`, `opencode`) come first, then those in the viewer's project, then
the rest; the viewer's own pane and plugin panes are left out, and the
pane now paired is marked. **The title is a label, not a fact.** Claude
Code puts its session's name there, which is why it is shown, but any
program in a pane can set it, so it is made safe (an escape sequence is
shown as visible characters), cut to 60 characters, and never used to
choose, sort or check anything; it is the title as it was when the list
was made. The command and the directory are zellij's own facts about the
pane. With `open=false` no document is opened, and the result is `panes`
alone, for a script. Pairing from here is one command, with the id from the
list, and for zellij it checks: the pane must be a terminal pane of the
session that has not exited and is not the viewer's own (1004 `send.pane_gone`, 1001
`send.own_pane`), and its command is recorded.

Each later send to zellij lists the panes first, in the same job and
within its ten seconds, and pastes only when the pane is still there, has
not exited, and, for the paired pane, still has the command recorded
(1004 `send.pane_gone`, 1004 `send.pane_changed`); a send with its own
`pane` only gets the first check. A list that fails or cannot be read
(output over 1 MiB, or not JSON) ends the send with nothing pasted: a send
is never made unchecked. **What this does not catch:** zellij reports the
command a pane was *started with*, not what runs in the foreground. A
pane started as `claude` that has since run something else still says
`claude`, and an agent started by hand in a shell pane is a `/bin/bash`
pane before and after it quits. The check catches a pane that was closed,
one that has exited, and an id that means another program after the
session was started again; it does not tell you that the agent in the
pane is the one you meant. It does not look beyond the viewer's own
zellij session.

**In tmux** the list and the check are the same. `user.send_panes` (inside
tmux, or with `tool=tmux`) runs `tmux list-panes -s` and lists the panes of
the viewer's own tmux session: the id is tmux's `%N`, the command is
`#{pane_current_command}`, the directory `#{pane_current_path}`, the title
`#{pane_title}`, and the window's name is the tab. Dead panes and the
viewer's own (`$TMUX_PANE`) are left out. Pairing is the same command:

```
pathlamp ctl user.send_pane tool=tmux pane=%3
```

A `pane` of another form that tmux takes for `-t` (`work:1.2`) is first
resolved to its id with `tmux display-message -p -t work:1.2 '#{pane_id}'`,
and the id is what is paired and what the paste goes to, so the pane checked
is the pane pasted into. The pane list of a directory or a title is free
text, so tmux's output is not read by lines: each field and each record is
ended by a marker made new for each call, which text in a pane cannot know,
and an output that does not fit the format (a record with another number of
fields, an id that is not `%N`) is 1004 `send.panes_unreadable` as a whole
and nothing is pasted. **What tmux reports as the command differs from
zellij:** it is the program in the pane's foreground now, so the check also
sees an agent that has quit and left a shell (`send.pane_changed`). The
other side of that is that, while an agent runs a child program, the pane
may report the child and not the agent. In tmux 3.8 a child the agent
started through a shell script shows that script's shell, and one started
from an interactive shell shows the child. A send made while the agent runs
a tool can therefore be refused with `send.pane_changed` because the
recorded command (`claude`) is not what the pane reports at that moment;
send again when the tool has finished, or pair again. This is the check
doing its job: it cannot tell the agent's own child from another program
that took the pane. It does not look beyond the viewer's own session
(`-s`, not `-a`).

The pairing is kept in memory beside the target and template of
the last send, never on disk, and is gone when the viewer quits; setting
it again replaces it, and `config.reload` leaves it as it is. Of several
pairings under way the newest that succeeds holds; one that is refused,
fails or is cancelled changes nothing. With
`tool` alone it returns that tool's pane (or null), with no parameter
`panes`, every tool that has one. Two viewers started from the same
configuration each have their own. For one send, or for a script, every
send command takes `pane` instead, which changes nothing that
`user.send_pane` set:

```
pathlamp ctl user.send_zellij text="Explain this function" pane=terminal_5
```

The value may come from a command: a key, the prompt, `pathlamp ctl`
or a hook of your own configuration; nothing a file being read holds
reaches it. How a pane is named differs by tool. In zellij it is
`terminal_N`, `plugin_N` or `N`, where N is the number that
`$ZELLIJ_PANE_ID` holds in that pane (`user.send_panes` lists them,
with what runs in each). In tmux it is what `-t` takes, most
often the pane id `$TMUX_PANE` holds in that pane (`%3`). In kitty it
is a `--match` expression, most often `id:N` with the number
`$KITTY_WINDOW_ID` holds in that window (or `kitten @ ls` shows); in
wezterm it is a number. A value that starts with `-` (a tool would read
it as an option), an empty one, one with a control character, a zellij
id of another shape and a wezterm pane that is no number are 1001
(`send.invalid_pane`) and nothing is set or sent. The pane goes to the
tool as one argument after its flag.

What stays in the configuration is what is about you and not about a
pane, in a table for each tool (a tool needs none; without one,
`submit` is false):

```toml
[send.zellij]
submit = false           # true: press Enter after the text

[send.kitty]
to = "unix:/tmp/kitty"   # the socket; not needed when KITTY_LISTEN_ON is set
submit = false
```

The tables are read from the base, profile and user files only, never
from a file being read, and a later layer's table replaces an earlier
one's for the same tool; `config.reload` reads them again. A `submit`
that is not `true` or `false`, a `to` that starts with `-` and a key a
table does not have (`pane_id`, `pane` and `match` are not keys any
more) are reported with their file and line (`config.sources` shows
them); a kitty table with a bad `to` is not sent through. The tables
`[send.templates.*]` are the templates ([below](#instruction-templates)).

A send whose calls all succeeded says where the text went in the
`status` of its result, which the viewer shows in the status line:
`sent to terminal_2 (claude)` for zellij and tmux, the pane's id and its
command as the check before the paste found them, and `sent to <pane>`
for kitty and wezterm. A long command or pane is cut. This says that the
tool took the text, not that the program in the pane acted on it.

What is sent is the text made safe, whoever gave it: no escape
sequence and no control character but tab and line feed reaches the
pane (an ESC arrives as the two characters `^[`, so the end marker of a
bracketed paste cannot be sent), a carriage return and line feed is one
line feed, and the Unicode tag characters U+E0000 to U+E007F, which a
terminal does not show, arrive as U+FFFD. The text is never split or
put through a shell: it is one argument of the tool, after `--`, or its
input. An empty text is 1002 (`send.empty`); a text over 65536 bytes,
counted after it is made safe, is 1003 (`send.too_long`, with `bytes`
and `limit` in its data); a tool that is not on `PATH` is 1004
(`user.program_missing`). Nothing is started in these cases.

The calls of one send are:

| Tool | Calls |
|---|---|
| zellij | `zellij action paste --pane-id ID -- TEXT` |
| tmux | `tmux load-buffer -b NAME -` with the text as input, then `tmux paste-buffer -p -d -b NAME -t PANE` |
| kitty | `kitten @ [--to ADDR] send-text --match MATCH --bracketed-paste enable --stdin` with the text as input |
| wezterm | `wezterm cli send-text --pane-id N` with the text as input |

`NAME` starts with `pathlamp-` and is new for each send, so two sends at
once cannot paste each other's text; `paste-buffer -d` deletes the buffer,
and when the paste fails, or the send is cancelled or takes too long,
pathlamp deletes it with `tmux delete-buffer`.
The tool runs with the context variables a user command gets
([User commands](#user-commands)) over pathlamp's environment, so
`ZELLIJ_SESSION_NAME` and `TMUX` reach it: to reach a session that
pathlamp was not started in, set them where pathlamp runs. A call that
exits nonzero ends the send, and the job's result is that call's. The
whole send has ten seconds; then the tool is ended with everything it
started (1005, `user.timeout`), and `job.cancel` ends it too.

With `submit = true` in the tool's table, a last call follows the text, once the paste has
gone in: `zellij action write --pane-id ID 13` (a carriage return) or
`tmux send-keys -t PANE Enter`. It is off by default, so that you read
what is in the pane before it is run.

A bracketed paste is text only to a program that asked for it. A pane
whose program has not turned bracketed paste on (`ESC [ ? 2004 h`), such
as a plain shell read-line without it, gets no markers: tmux's `-p` and
zellij's `paste` mark the paste only for a pane that asked, and pathlamp
cannot ask a pane. **There each line of the text is run as if you had
typed it and pressed Enter.** In tested versions (tmux 3.8, zellij
0.45.1) a pane that never turned the mode on read `line one`, then the
next line, with a carriage return (tmux) or a line feed (zellij) between
them and no markers. Send only to a pane whose program you know turns
the mode on; coding agents' prompts do.

**kitty** has to be set up first, and is reached over a socket only:

* Remote control must be allowed in `kitty.conf`: `allow_remote_control
  yes` (or `socket-only`), or `remote_control_password` with a password
  that allows `send-text` (pathlamp does not pass a password).
* kitty must listen on a socket: `listen_on unix:/tmp/kitty` in
  `kitty.conf` (kitty adds its process id to the name), or `kitty
  --listen-on unix:/tmp/kitty`. Name it as `to` in `[send.kitty]`, or
  set `KITTY_LISTEN_ON` where pathlamp runs; kitty sets it in the
  windows it starts, so pathlamp started in a kitty window finds it
  there, but then it names the window's own kitty.
* With neither `to` nor `KITTY_LISTEN_ON`, the command is 1004
  (`send.kitty_no_socket`) and starts nothing: `kitten` would otherwise
  talk to the terminal pathlamp draws on. A `to` that starts with `-` is
  reported, and kitty is not sent through.
* The text is marked as a paste whatever the window's program has asked
  for (`--bracketed-paste enable`), and is sent as is: not read for
  escapes. `--match` sends to every window it matches. `id:N` is one
  window; a title pattern given as the pane may match more than one, and
  then each of them gets the text. The pane is never a pattern in a
  file: a pattern there would give every viewer the same windows.
* With `submit = true` the carriage return is `kitten @ ... send-text
  --match MATCH --stdin`.

**wezterm**: `wezterm cli send-text --pane-id N` sends the text as a
paste; with `submit = true` a carriage return follows, as `wezterm cli
send-text --no-paste --pane-id N`. This adapter was written from
wezterm's documentation and has not been tried on a real wezterm until
someone has; the tests use a stub program.

A declaration `[commands.send_zellij]`, `[commands.send_tmux]`,
`[commands.send_kitty]` or `[commands.send_wezterm]`
replaces the command altogether ([User commands](#user-commands)); when
it is removed and the configuration read again, the shipped command is
back.

### Instruction templates

A template is a named text with the selection, the file and the
language filled in. Three ship with pathlamp, so sending works with no
configuration:

| Name | Text |
| --- | --- |
| `refactor` | `Refactor this code:\n\n{selection}\n\n{path}:{line}` |
| `explain` | `Explain what this code does:\n\n{selection}\n\n{path}:{line}` |
| `fix` | `Find and fix the bug in this code:\n\n{selection}\n\n{path}:{line}` |

Declare or replace a template by name in any configuration file:

```toml
[send.templates.refactor]
text = "Refactor this method:\n\n{selection}\n\n{path}:{line}"

[send.templates.review]
text = "Review this {language} code:\n\n{selection}"
```

A name that ships replaces the shipped text; a new name adds a
template. A later file replaces an earlier one. A table without `text`,
or with a `text` that is not a string, is reported with its line and
leaves the shipped or earlier text as it was.

The placeholders are:

| Placeholder | Filled with |
| --- | --- |
| `{selection}` | the selected text as the file has it; the line feed at its end is left out where the template goes on with one, so that whole lines are followed by one blank line and not two |
| `{path}` | the file's path, relative to the project root when the file is under it; empty for a document that is not a file (standard input, the help, a list) |
| `{line}` | the first line of the selection |
| `{language}` | the document's language (`rust` for a `.rs` file), empty when it has none |

The template's text is read once, left to right. What is put in is never
read again: a selection that contains `{path}`, or a file named
`{selection}`, shows up as those characters. A name in braces that is
not a placeholder (`{bogus}`) stays in the text as written and is
reported as a warning; it does not stop the sending. Braces around
anything else are plain text.

A template cannot make the selection harmless to an agent. The file's
text is sent as part of an instruction, and an agent may act on what it
says; read what you send. Filling a template does not clean the text:
making it safe for a terminal is done once, when it is sent.

### Choosing the target and the template

`user.send` is the command for a script, and what the key `S` does with a
pane paired ([below](#a-key-for-sending)). It reads the selection
(`sel.get`), renders a template with it and the document's values, and
sends the result through `user.send_<target>`:

```
pathlamp ctl user.send target=tmux template=review
```

All its parameters are optional. `target` is one of `zellij`, `tmux`,
`kitty` and `wezterm`; left out, it is the one the last send of this
session used, else the only tool with a pane set (`user.send_pane`), and
with the panes of several set and none used yet the command is 1004
(`send.no_target`) and `data.targets` names them. `pane` is where this
one send goes, as for the send commands. With no pane set for the tool
and none given, the send is 1004 (`send.no_target`) and starts nothing.
`template` is a shipped or declared template; left out, it is the last
used in this session, else `refactor`. What was last used is kept for
the session only and is never written to disk. A `target` that is no
tool or a `template` that is not one is 1001 (`send.unknown_target`,
`send.unknown_template`), `data` lists the names there are, and nothing
is sent; a `pane` that is none for the tool is 1001
(`send.invalid_pane`). Without a selection the command is 1002 (`sel.none`), and
without a client 1006.

The command's schema lists the four tools, with no configuration at
all, and the template names, so the command prompt completes them
(`user.send template=` and Tab), and `config.reload` refreshes the
template names. The result has the job
handle of the send, `target`, `template`, `lines` and `bytes` of what is
sent, and `warnings`, the placeholders that are not known.

What is sent is the selection, which is the file's source and not the
screen: in a rendered markdown document it holds what the rendering
hides, such as an HTML comment or a link's target. And a coding agent
that gets a long paste may show a placeholder for it, so "review before
sending" in the agent's prompt may show nothing. To read exactly what a
send would deliver, run it with `dry=true`:

```
pathlamp ctl user.send dry=true target=tmux template=review
```

It returns the same fields and the `text`, the body as it would arrive,
starts no job and remembers nothing; it needs a target and a pane as a
real send does. An escape in a template's text, or in the selection, is made safe
by `user.send_<target>` as for any text, and `dry=true` shows it made
safe.

### Picking the pane from a list

Inside zellij or tmux, with something selected, `S` with no pane paired
lists the panes over the document, in the order of `user.send_panes`: the
agents first. `:prompt.open kind=panes` does so at any time, to pick
another pane. Each row has the id, `(paired)` for the pane the sends go to
now, the command, the directory and the title, in columns that a heading
names: `pane`, `command`, `directory`, `title`. A command and a directory
are whole where the screen has room. Where it has not, a command is cut at
its end and a directory at its beginning. A command that runs a script with
`node`, `python` and the like keeps the program's name, the end of the
script's path and what fits of the arguments; after `-m`, `-c`, `-e` or an
option that may take a value, it is cut at its end. Commands and panes that
would then look alike show where they part; those that part in several
places, or by little in a long text, can still look alike, and the id tells
them apart. The titles keep 12 columns, as long as the command and the
directory can give them up.

* Type to narrow the list: `cl` leaves `claude`. Each word you type is
  looked for in all that a row shows, the title and `paired` too, also in
  what is cut off. Any program in a pane can set its title, so a row comes
  after every row with fewer words that only its title has. Then the rows
  with a word in their command come first, before those with one in the id,
  `paired` or the directory. `up` and `down` (or `ctrl-p` and `ctrl-n`)
  move.
* `enter` pairs with the pane, as `user.send_pane` does, and sends the
  selection there. Later sends (`S`, `user.send`) go to that pane without the
  list. Nothing is sent before you pick, also when there is one pane only.
* `esc` sends nothing and pairs with nothing; the selection stays. After
  `enter` it still stops the send until the pane has been checked; then the
  text is on its way, and the status line says where it went.

What is sent is made when the list opens, with the template that `user.send`
would use, or the one you name (`prompt.open kind=panes template=explain`). A
file that is read again meanwhile does not change it. It is kept in memory
only, and dropped when the prompt closes.

The pane is listed again right before the paste. If it is gone, or runs
another command than its row showed (the agent has quit and left a shell),
nothing is sent and it is not paired: the status line says why, and the list
is read again. No row is selected then, so that an `enter` held down or
pressed twice does not send to the shell the agent left, or to the row that
took its place: `down` selects the first row, `up` the last, and typing the
first that matches. Until then `enter` sends nothing, as it does before the
rows are on the screen. Outside zellij and tmux, and inside both at
once, there is no list: the command is 1001 (`send.no_pane_list`), and the
pane is set with `user.send_pane`.

### A key for sending

`S` sends the selection, in the vi, emacs and less profiles, also in the
cursor mode. It runs `view.send`:

* With no pane paired it opens [the list](#picking-the-pane-from-a-list),
  and `enter` there pairs and sends. Outside zellij and tmux, or inside
  both, there is no list, and the status line says how to pair with
  `user.send_pane`.
* With a pane paired it sends there at once, as `user.send` does, with the
  template used last. With the panes of several tools paired and none used
  yet it is that of zellij or tmux, whichever the viewer runs in.
* When the paired pane is gone, or runs another command than when it was
  paired, nothing is pasted. The list opens with the reason and no row
  selected, and what you pick there gets the text as it was when you
  pressed `S`. If you have opened another prompt meanwhile, you are only
  told the reason.
* With nothing selected it says which keys select, and sends nothing.

The selection and the cursor mode stay after a send.

**A key held down sends once.** A call of `view.send` less than a second
after the one before does nothing, and neither does one while its send is
under way (a declared `[commands.send]` may run for long, and only the
second counts there). The key that opened the list is not typed into it, and the `enter`
that picked a pane does nothing in the document after the list has closed,
until you press another key or a second has passed without it.

To send with a template of your choice, bind a key of your own in
`[keys.document]` (the keys here are examples, pick ones that are free in
your profile):

```toml
[keys.document]
"g s" = "view.send template=explain"
"g x" = "user.send target=tmux template=fix"
```

A key of your own on `S` in `[keys.document]` wins over the shipped one.

`user.send` never opens the list: with no pane paired it is an error. A
declaration `[commands.send]` replaces it ([User
commands](#user-commands)), and `S` then runs the declared command and
never opens the list; when the declaration is removed and the configuration
read again, the shipped command is back.

### Sending to Claude Code

This is a recipe for sending the selection, with an instruction, to a
coding agent such as Claude Code that runs in another pane. In zellij and
tmux it needs no configuration: select, press `S`, and pick the pane the
first time.

Read this before you copy it. You send text from a file into a program
that acts on text:

* What is sent is the file's text, and an agent may follow instructions
  written in it. A file you did not write can hold such instructions.
* The selection is the source, not the screen. In a rendered markdown
  document it holds what the rendering hides, such as an HTML comment or
  a link's target. `user.send dry=true` shows exactly what would be sent.
* `submit = true` sends without a look: the text is entered as soon as
  it has arrived. The recipe has it off, so that you read the prompt and
  press Enter yourself.
* The pane is the one you set. A wrong pane does not fail: the text goes
  where the number points, and that is why no file holds it and why no
  pane is an error. For zellij each send checks that the pane is still
  there and runs what it ran when paired, but zellij reports the command a
  pane was started with, not what runs in it now, so the check cannot tell
  that an agent has quit to a shell it was started from.
* The target must be a program that takes a bracketed paste: the agent's
  prompt, or a current bash, zsh or fish. In a program that does not,
  each line of the selection is run as it arrives.

The recipe, for a Claude Code that runs in a zellij pane. It sends the
`refactor` template (shipped; see [Instruction
templates](#instruction-templates)) to that pane. The first time, select
something, press `S` and pick the pane [from the
list](#picking-the-pane-from-a-list), which also sends. Or find the pane
by `:user.send_panes` in the viewer (it lists the session's panes, the
agents first, as [above](#sending-to-a-terminal) shows), or by `echo
$ZELLIJ_PANE_ID` in the agent's pane, and tell the viewer, in the
viewer, before you use the key:

```
:user.send_pane tool=zellij pane=terminal_3
```

That is once for each viewer; the pane is gone when the viewer quits.
The configuration holds what does not change between viewers:

<!-- recipe:claude-code-config -->
```toml
[send.zellij]
submit = false # the text arrives in the prompt; you press Enter
```
<!-- /recipe:claude-code-config -->

`S` is all you need. A key that always sends to zellij with this template,
whatever was used last, goes in your own file. The key is an example; `g c`
is free in the default profile, and every command bound in a shipped
profile is reachable with unmodified keys, so the same is a good rule for
yours:

<!-- recipe:claude-code-key -->
```toml
[keys.document]
"g c" = "user.send target=zellij template=refactor"
```
<!-- /recipe:claude-code-key -->

Select some lines, press `S` (or `g c`), and the instruction, the lines and
their `path:line` arrive in Claude Code's prompt as one pasted input with
its line breaks. Press Enter there to submit it. With no pane set `g c`
does nothing but report 1004, `send.no_target`: no pane is an error,
never a guess. To submit from pathlamp, set `submit = true`; then a
carriage return follows the paste within milliseconds, and Claude Code
submits the prompt at once (checked with zellij 0.45.1 and Claude Code
2.1.339). Claude Code shows a pasted text either in full or as a
placeholder such as `[Pasted text #1 +6 lines]`; both are the whole
text, and pressing Enter sends it all.

Finding the pane of the agent, in the pane where it runs:

| Tool | Ask the pane | Goes in `user.send_pane pane=` |
|---|---|---|
| zellij | `echo $ZELLIJ_PANE_ID` (or `:user.send_panes` in the viewer) | `terminal_N`, or N |
| tmux | `tmux display -p '#{pane_id}'` (or `echo $TMUX_PANE`) | `%3` |
| kitty | `echo $KITTY_WINDOW_ID`; `kitten @ ls` lists every window with its id and title | `id:7` |
| wezterm | `echo $WEZTERM_PANE` | a number |

For tmux, replace `zellij` with `tmux` in the recipe and in
`user.send_pane tool=tmux` (`:user.send_panes` lists the tmux panes too). kitty needs more before it works: `allow_remote_control yes` (or
`remote_control_password`) in `kitty.conf`, and a socket, as `listen_on
unix:/tmp/kitty` in `kitty.conf` or `--listen-on` when kitty starts,
named as `to` in `[send.kitty]` when pathlamp does not run in the kitty
window it sends to ([above](#sending-to-a-terminal) has the details).
The wezterm adapter has not been tried on a real wezterm.

## Following an agent

An agent that edits files while you read can tell pathlamp where it
edited, so that the viewer follows it. The recipe below is for Claude
Code: a hook that runs after each file edit and calls `nav.goto`, an
ordinary command, through `pathlamp ctl`. It needs no file watching and
nothing else of pathlamp: the jump lands on the edited line.

The script is `scripts/recipes/follow-claude-code.sh` in the
repository. It is POSIX `sh` and needs [`jq`](https://jqlang.org/),
which most systems have a package for. Copy it somewhere on your
machine (this page shows it in full) and make it executable.

```sh
#!/bin/sh
# Claude Code PostToolUse hook: after an Edit or Write, tell the running
# pathlamp session to go to the edited file and line.
#
# Reads the hook's JSON payload on standard input and runs
#   pathlamp ctl nav.goto --json '{"path": FILE, "line": LINE}'
# Needs `jq`. The payload is untrusted text, so nothing from it is ever
# a shell word that is split, a glob, an option or a KEY=VALUE: values
# are read into variables, quoted at every use, and reach pathlamp as
# one JSON object built by jq.
#
# The hook never blocks the agent: whatever goes wrong (no jq, no
# pathlamp, no session, a payload without a file, a file pathlamp
# will not open) the exit status is 0.
set -eu

command -v jq >/dev/null 2>&1 || exit 0
command -v pathlamp >/dev/null 2>&1 || exit 0

payload=$(cat) || exit 0

# jq -j prints without a newline, and the trailing x keeps the shell
# from stripping a newline that ends the value.
field() {
    printf '%s' "$payload" | jq -j "$1"'
        | ., "x"' 2>/dev/null || return 1
}

file=$(field '(.tool_input.file_path | strings) // empty') || exit 0
file=${file%x}
[ -n "$file" ] || exit 0
case $file in
/*) ;;
*) file=$PWD/$file ;;
esac
[ -f "$file" ] || exit 0

# The line, first from the patch the agent reports, else from where the
# new text starts in the file, else line 1 (a Write has no new_string).
# newStart is where the hunk starts, and a hunk begins with up to three
# lines of context, so the edit is below the leading lines that start
# with a space. Without a list of lines, it is newStart itself.
line=$(field '.tool_response.structuredPatch[0] as $h
    | [$h.newStart? | select(type == "number" and . >= 1 and . == floor)][0] as $start
    | if $start == null then empty else
        ($h.lines? | if type == "array" and all(.[]; type == "string") then . else [] end
            | reduce .[] as $l ({n: 0, done: false};
                if .done then .
                elif ($l | startswith(" ")) then .n += 1
                else .done = true end)
            | .n) as $context
        | $start + $context | tostring
      end') || line=x
line=${line%x}
case $line in
'' | *[!0-9]*) line= ;;
esac

if [ -z "$line" ]; then
    new=$(field '(.tool_input.new_string | strings) // empty') || new=x
    new=${new%x}
    newline='
'
    first=${new%%"$newline"*}
    if [ -n "$first" ]; then
        hit=$(grep -nF -e "$first" -- "$file" 2>/dev/null | head -n 1) || hit=
        case $hit in
        [0-9]*:*) line=${hit%%:*} ;;
        esac
    fi
fi
[ -n "$line" ] || line=1

params=$(jq -n --arg path "$file" --argjson line "$line" '{path: $path, line: $line}') || exit 0
pathlamp ctl nav.goto --json "$params" >/dev/null 2>&1 || true
exit 0
```

Add the hook to Claude Code's `settings.json` (`~/.claude/settings.json`
for every project, `.claude/settings.json` for one), with the path of
your copy:

```json
{
  "hooks": {
    "PostToolUse": [
      {
        "matcher": "Edit|Write|MultiEdit",
        "hooks": [
          { "type": "command", "command": "/home/you/bin/follow-claude-code.sh" }
        ]
      }
    ]
  }
}
```

**Which session.** The hook is run by Claude Code, not by pathlamp, so
it has no `PATHLAMP_SESSION`. `pathlamp ctl` then uses the only session
that is running, wherever it runs: a pane beside the agent, another
terminal, or a headless one (`pathlamp serve --headless`). When more
than one session runs, name the one to follow: set `PATHLAMP_SOCKET` (or
add `--session NAME` to the `pathlamp ctl` line in your copy).

A viewer started without `--session` is named after its project
folder: `pathlamp README.md` in `~/src/my project` is the session
`my-project`, and a second viewer there is `my-project-2`. Rename one
while it runs to tell them apart, and give the agent that name:

```sh
pathlamp ctl --session my-project-2 session.rename name=review
pathlamp ctl session.list
```

`session.list` shows each viewer's name, project root and current
file. Programs that pathlamp starts after a rename get the new name; a
hook or a shell that read the old `PATHLAMP_SOCKET` before the rename
has a path that no longer exists. See the
[scripting guide](scripting-guide.md#sessions) for how a name is made
and how a session is found.

**What the script reads.** From the JSON that Claude Code gives a
`PostToolUse` hook on standard input:

* `tool_input.file_path`: the file. Without it, or when the file does
  not exist, the script does nothing.
* `tool_response.structuredPatch[0].newStart`: where the hunk starts,
  when it is a positive integer. The hunk begins with up to three lines
  of context, so the script adds the number of leading `lines` that
  start with a space, and goes to the first changed line.
* else `tool_input.new_string` (an `Edit`): the line where its first
  line is first found in the file.
* else line 1 (a `Write`, whose text is `tool_input.content`, or a text
  that is not found).

These field names are what the recipe assumes. They are not verified
against every version of Claude Code: if a hook does nothing, print the
payload (for instance `cat > /tmp/payload.json` in a copy of the hook)
and compare. Other agents with a hook mechanism can use the same script
if their payload has these fields, or a copy that reads their own.

**The payload is not trusted.** It holds file paths and text an agent
wrote. The script never lets any of it become a shell word, a glob, an
option or a `KEY=VALUE`: it reads each value into a quoted variable and
gives pathlamp one JSON object that `jq` builds
(`pathlamp ctl nav.goto --json '{"path": ..., "line": ...}'`). Keep
that when you change a copy.

**It never blocks the agent.** Whatever goes wrong (no `jq`, no
`pathlamp`, no session, a file pathlamp cannot open) the script exits 0
and prints nothing, so that the agent shows no error because of the
viewer.

### The change feed

Without a hook, pathlamp can watch the project itself. `pathlamp ctl
user.changes state=start` watches the project root of the current
document (else of the working directory) and returns once the root is
watched; the tree is walked in the background, and `scanning` in the
result is true until that has ended. Files the project's ignore rules
match (`.gitignore`, hidden files, `target/`) are not watched.
`state=stop` stops the feed and keeps what it found.

Each change is published as a `user.changed` event with the `path`, the
`kind` (`created`, `modified` or `removed`) and the `line`. For a file
that is not open the line is 1. For an open document it is the line its
reload found (`doc.reload`'s `line`), and the event comes after
`doc.reloaded` of that file, whichever of the two the session saw
first: a change to a document that is reloaded by its file watcher
waits for that reload, and a document that is not watched, or whose
reload has not come in a second, is reloaded by the feed itself. A
`removed` file has no line. Writes to one path in one 100 ms window are
one change. A client follows along with `events.subscribe
patterns=["user.changed"]`, and a `[hooks."user.changed"]` runs a
program for each.

`pathlamp ctl user.changes`, with no `state`, returns the changes, most
recent first, and opens them as `results:user.changes`, one line per
change linking to that line of the file; calling it again refreshes that list in
place. The result also says `watching`, and `unwatched` with the reason
when the watcher could not watch part of the tree (for instance, a
directory beyond the system's limit of watches). A root that cannot be
watched at all is 1004 `changes.unwatchable`. The feed keeps nothing
between runs.

The list holds the last 200 changes; the option `changes.limit` (at
least 1) sets how many, and the oldest drop off first.

```toml
changes.limit = 500
```

A declaration `[commands.changes]` replaces the command altogether
([User commands](#user-commands)).

### Follow mode

`pathlamp ctl user.follow state=start` makes the viewer jump to each
place an agent changes, as it changes. It starts the change feed as
`user.changes state=start` does (a root that cannot be watched is 1004
`changes.unwatchable`) and, for every change the feed publishes, moves
the session to the changed place as `nav.goto` does: the first change
of a file that is not open lands on line 1, a later one on the line its
reload found. The jump is an ordinary history entry, so `nav.back`
returns to where you were before, and then to each earlier jump. When
one batch of changes holds several files (a branch switch, an agent's
multi-file edit), there is one jump, to the last that was not removed;
a removed file is never jumped to, and a file that cannot be opened is
skipped.

Any key you type pauses following, and so does a mouse click or wheel
tick that did something: the reader has taken over. Changes that come
while it is paused are still listed by `user.changes`. `state=resume`
follows again from the next change, `state=pause` pauses by hand, and
`state=stop` ends following (the feed keeps running; `user.changes
state=stop` stops it). `pause` and `resume` while not following are
1002 `follow.not_following`. Without a `state` the command only reports
`following` and `paused`. A command sent with `pathlamp ctl` does not
pause. A declaration `[commands.follow]` replaces the command.

## Git

`git.blame` shows who last changed each line of a file. It is a job: it
runs `git blame` in the file's directory when you ask for it, and opens
the result as a `blame` document, `git:blame:<absolute path>`, with the
file's own line numbers. In front of each line are the commit's short
id, the author and the author date (`YYYY-MM-DD`), as `git blame` shows
them; a line not committed yet shows `00000000 Not Committed Yet`. The
code keeps its syntax highlighting. The gutter is drawn in the theme
classes `blame.id`, `blame.author` and `blame.date`, and the separator
in `rule`.

```bash
pathlamp run git.blame path=src/main.rs --wait
```

What it needs: a `git` program on `PATH` (without one the job ends with
1004 `git.unavailable`, reason `missing`) and a file that git tracks,
in a repository (otherwise 1004 with reason `not_a_repository`, or 1001
`git.not_tracked`).

**Reformatting commits.** When the repository root has a
`.git-blame-ignore-revs` file, its commit ids are skipped, so that a
mass reformatting does not take over the lines it touched. Git's own
`blame.ignoreRevsFile` setting still applies. If that setting names a
file the repository does not have, git fails and the error is 1000
`git.failed` with git's message.

`git.diff` shows what changed in a file since the last commit, staged
and unstaged changes together, as git's unified diff. It is a job too:
it runs `git status` and then `git diff HEAD` in the file's directory,
and opens a `diff` document, `git:diff:<absolute path>`. Without `path`
it diffs the current document's file; on a diff document it diffs that
file again, which is how you refresh a diff after the agent wrote more.
A renamed file shows the rename and only the lines that changed, and
the result names the old path in `old_path`; an untracked file, or any
file in a repository with no commit yet, shows as one hunk of added
lines; a deleted file as one hunk of removed lines; a binary file as
git's `Binary files ... differ` line; an unchanged file as `no changes`.
The added and context lines keep the file's syntax highlighting;
removed lines are drawn in their class's colour only. `git.show` opens
a commit as the same kind of document; in its header the author and
committer dates read `2026-12-10 14:56 +0100`, in the commit's own zone.

```bash
pathlamp run git.diff path=src/main.rs --wait
```

A diff is drawn in the theme classes `diff.meta` (a header line, and
the commit header of `git.show`; bold), `diff.hunk` (an `@@` line;
cyan), `diff.added`, `diff.removed` and `diff.context` (a line's code),
and `diff.added.marker`, `diff.removed.marker` and
`diff.context.marker` (the `+`, `-` or space in front of it). No class
has a background, as nowhere in a theme. The marker of an added or a
removed line is a solid cell in green or red (`reverse`), so changed
lines show down the left edge, and still do on a terminal without
colour, where the `+` or `-` says which. The code of an added line and
of a context line is plain in the built-in themes, so its syntax
colours show as in a source file; a removed line's code is red and has
no syntax colours.

**Change marks.** While you read a file normally (source, text,
markdown, or a CSV or TSV table), a column before the line numbers (or
before the text, with a space, when there are none) marks what changed
since the last commit: `+` an added line, `~` a changed one, `-` where
lines were removed (on the line after them, or the last line when they
were at the end). In a markdown document or a table a row is marked by
the source lines that begin on it, a change beating an addition beating
a removal; in a record of several lines the mark of a line is on the row
that shows its start. The marks are drawn in `diff.added.marker`,
`diff.changed.marker` (yellow in `dark`, blue in `light`) and
`diff.removed.marker`. A file with nothing to mark has no column, and
neither has a diff, blame or results document. The marks come from a
`git.marks` job, which is no command: it runs `git status`, then `git
diff HEAD` for the file, as `git.diff` does, and finishes with
`git.finished`, its result `{path, revision, marks}` with `marks` as
runs `{start, end, kind}`. It runs only for files in a repository you
have asked git about in this session: once `git.status`, `git.diff`,
`git.blame` or `git.show` has succeeded there, every file of that work
tree that is open, or opened later, gets its marks, and again after
each reload. Nothing of this is remembered after the session.
`git.marks = false` starts no job and draws no column.

**What git runs.** pathlamp runs git only when you ask for it
(`git.blame`, `git.diff`, `git.show`, `git.status`), never when it
opens a file; that is the trust of typing `git blame` yourself. Once
you have asked in a repository, the change marks above run `git status`
and `git diff` there for each file you open or reload, until the
session ends; `git.marks = false` keeps git to what you ask for.

Looking at a project does not run it. A project you cloned or unpacked
can name programs in its git configuration, and git would run them.
pathlamp makes git leave them out:

* pathlamp asks git first what the repository's own configuration sets:
  `.git/config`, the work tree's, and the files they include. Settings
  that are known to be harmless hold, such as `core.autocrlf` and
  `diff.renames`. All others are switched off for the call.
* So a `filter` that only the repository's configuration names does not
  run. Git then compares the file as it is. A diff may show the whole
  file as changed, or show a short pointer in the place of a large file.
  If you trust the filter, put it in your own configuration
  (`git config --global`).
* What your own configuration names does run: `~/.gitconfig`, the
  system's, and `GIT_CONFIG_COUNT`. Git LFS is usually there
  (`git lfs install`). Such a program gets the project's files to read,
  so it must be one that you trust with them.
* If your own filter has only a `clean` program and the repository names
  a `process` for the same filter, neither runs.
* No hook, pager, external diff, `textconv`, signature program or
  `core.fsmonitor` runs, not even your own.
* Nothing is fetched. If a partial clone lacks an object, the command
  ends with git's error.
* A submodule is listed when it is at another commit. Changes inside it
  are not looked for. Open a file in it and ask there.
* A setting that names a file for git to read, such as
  `core.excludesFile`, is left out when the file is a pipe or a device.
  This does not hold for a file named by `include`.

pathlamp uses the repository of the nearest `.git` at or above the
file. A directory that merely has the files of a repository in it, with
no `.git`, is not one. To look into a bare repository, name it in
`GIT_DIR`. With `GIT_DIR` set, git uses that repository. pathlamp does
not pass on variables that name a program for git, such as
`GIT_EXTERNAL_DIFF`, `GIT_PAGER` and `GIT_SSH_COMMAND`.

If git cannot say what is configured, pathlamp does not go on, and the
error is 1000 `git.failed`. This needs git 2.26 or later. If there is
something to switch off, it needs git 2.31 or later, and a
`GIT_CONFIG_COUNT` of yours must be a plain number.

What remains: git still reads the project's files. A project with a pipe
in the place of a `.gitignore`, `.gitattributes` or `.mailmap`, or of a
file that its configuration includes, makes git wait. pathlamp ends git
then, and the error is 1005 `git.timeout`: after 10 seconds when git was
asked for the repository or its configuration, else when git has had no
time on the processor for 30 seconds, or for ten minutes while a program
that git started runs. So a slow git goes on. A program that leaves
another one behind and ends itself does not count as running. The change
marks of that work tree stay away until a git command of yours has
succeeded there. The time on the processor is known on Linux and macOS
only; elsewhere only the 10 seconds hold. A git that still runs when
pathlamp ends is ended too.

A program of yours that git started may go on after git has ended, and
keep git's output open. pathlamp then reads that output for two seconds
more and takes it as it is. The program is asked to end, and after half
a second made to, unless it has made a process group or a session of its
own; on Windows it is not ended. Whatever else git left behind is ended
with it. When nothing keeps the output open, what git left behind is left
alone. If pathlamp itself ends within the two seconds, the program is
asked to end, but not made to.

On Windows, files in `.git` may name a path on another server, which git
would contact.

## Inspecting

```bash
pathlamp run config.list      # every option: default, value, description, schema
pathlamp run config.sources   # where each value came from: layer, file, line
pathlamp ctl config.reload    # re-read files and PATHLAMP in a running session
```

`pathlamp run` prints configuration problems on standard error, one
line each, as `pathlamp: FILE:LINE: message`. Problems found when a
session reloads come back from `config.reload` as `failures`.

A name that is not an option is reported and skipped, and the rest of
the file applies. When it is close to a real one, the report says which:
`no option `view.line_number`; did you mean `view.line_numbers`?`. Close
is a swap, an insert, a delete or a replace of a letter or two (a
third of the name's length at most), or the right last part under the
wrong table (`line_numbers` for `view.line_numbers`); with two equally
close names, or none, there is no suggestion. The same goes for `--set`,
`config.get` and `config.set` (error 1001 `config.unknown_option`, whose
`data.did_you_mean` names the option), for a field of a `[commands.NAME]`,
`[open_with.EXT]` or `[send.TOOL]` table, and for a `[keys.CONTEXT]`
table's context, key name or modifier. The suggestion comes from the
names pathlamp knows, never from the text of the file. A setting turned
off with a TOML comment (`# view.line_numbers = true`) is not reported.

The option list itself is `config.list`; it is generated from the
registry, so it is always complete. Options marked "not yet in effect"
are registered so files can name them, but no feature reads them yet.
