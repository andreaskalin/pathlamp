# pathlamp user guide

pathlamp is not an editor. It never writes to a file it shows: you read
with it, and when you want to change something you hand the file to
another program (see "Editing" below). So you can open any file, in any
state, and nothing in it can be damaged.

This guide takes you from a built pathlamp to finding your way around a
project. It is for a reader who has never used the program. Words that
may be new are explained once, in "Words used" at the end. For the
details of every option, see [the configuration reference](configuration.md).

## Getting it

Build it from the source with Rust 1.92 or newer:

```bash
cargo build --release
```

The program is then `target/release/pathlamp`. To put it on your `PATH`,
install it from a checkout:

```bash
cargo install --path crates/pathlamp
```

When you report a bug, give what `pathlamp --version` says. A release
build from the repository names its commit too, as in
`pathlamp 0.1.0 (3f2a91c)`.

The README says more about the build, including the build without
tree-sitter. Other ways to install it are not written yet.

## Opening things

```bash
pathlamp README.md              # a file
pathlamp src/                   # a directory, shown as a list of its entries
pathlamp a.md b.md c.md         # several files: the first is shown
pathlamp +120 main.rs           # a file, at line 120
pathlamp +/TODO main.rs         # a file, at the first match of TODO
pathlamp main.rs:120            # a file, at line 120
git log | pathlamp              # standard input
pathlamp <(git show HEAD:a.md)  # what a command prints
```

With several files, the list of them is the document behind the first
one: `H` shows it, `tab` goes to a name and `enter` opens that file.
`+G` opens a file at its last line. A file name that starts with a plus
is written `./+name`.

pathlamp does not start when an option you give, such as `-N`, or both
words of a command, such as `ctl` and `doc.text`, are also names of
files in the working directory: for all files of a folder that others
made, write `pathlamp ./*`, and before names that another program lists,
put `--`. When pathlamp is the pager of another program (`core.pager`,
`MANPAGER`), put its flags in
[`$PATHLAMP`](configuration.md#the-environment) and not in that setting,
so that a file with such a name does not stop it.

In `bash` and `zsh`, `pathlamp <(command)` shows what the command prints,
and `pathlamp <(command) <(other)` opens the output of two commands in one
viewer. A named pipe can be opened by its name too. The text
is shown as it arrives, and keys work meanwhile. Standard input and a pipe
are read once: what they gave cannot be read again. `:doc.reload` there only
shows what has arrived since, and changes nothing when nothing has. Neither
takes a bookmark.

When the output is not a terminal, for example in a pipe, pathlamp
prints the file as text and exits, like `cat`: `pathlamp README.md | head`
works.

## Moving and searching

This is the vi profile, the default. Quit with `q`. Every table in this
guide has three columns: the key, what it does, and the command the key
runs.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `j` | one line down | `view.scroll unit=line` |
| `k` | one line up | `view.scroll unit=line count=-1` |
| `space` | one page down | `view.scroll unit=page` |
| `b` | one page up | `view.scroll unit=page count=-1` |
| `d` | half a page down | `view.scroll unit=half_page` |
| `u` | half a page up | `view.scroll unit=half_page count=-1` |
| `g g` | the top | `view.goto target=line value=1` |
| `G` | the last line (or line N, with a count) | `view.goto target=line` |
| `] ]` | the next heading | `view.goto target=heading direction=next` |
| `[ [` | the previous heading | `view.goto target=heading direction=prev` |
| `}` | the next block | `view.goto target=block direction=next` |
| `{` | the previous block | `view.goto target=block direction=prev` |
| `/` | search forward | `prompt.open kind=search direction=forward` |
| `?` | search backward | `prompt.open kind=search direction=backward` |
| `n` | the next match, in the direction of the search | `search.next` |
| `N` | the next match the other way | `search.prev` |
| `esc` | clear the highlighted matches | `search.clear` |
| `:` | type a command | `prompt.open kind=command` |
| `q` | quit | `session.close` |

A number before a key is a count: `5 j` goes five lines down. In a
directory and in a list of results `j` and `k` go to the next and the
previous entry, also when a long one wraps over several rows. In a
directory the row you are on is in reversed colours. After `/`
`n` goes down and `N` up; after `?` it is the other way round. `enter` on
an empty `/` or `?` line repeats the last search of the document, down or
up, and `n` then goes on that way. These are only the first keys you
need. The whole list is in the [key sheet](keys.md), and `f1` shows it
inside the program.

What you type after `/` or `?` is a regular expression, as in `less` and
vim: `foo.*bar`, `^use`, `cat|dog`. `pathlamp +/PATTERN FILE` takes one
too.

* To find one of the characters ``. * + ? ^ $ | ( ) [ \`` itself, type a
  `\` before it: `a\.b`, `foo\(`.
  `print\(.*\)` finds a call with something in its parentheses, and
  `\bcat\b` the whole word `cat`.
* What would mean nothing as a pattern is text: a `*`, `+` or `?` with
  nothing before it to repeat, an empty `()`, and a `{` that begins no
  repetition such as `a{2}` or `a{2,5}`. So `* item`, `+added`,
  `fn main() {` and `"{0}"` find just that.
* A match stays within its line of the file, however many rows that takes
  on the screen, also for `\s` and `[^x]`. To go over the end of the line,
  name it, as in `foo\nbar` (`foo\r\nbar` in a file with CRLF), or use
  `[\s\S]`, which is any character.
* `^$` goes to the empty lines, and `^\s*$` to those that have only blanks
  as well. The row of an empty line has one marked cell; the space between
  the blocks of rendered markdown is not marked as found. Every other pattern that can
  match no character, such as `x*`, finds the empty lines too.
* While what you have typed is not a valid pattern yet, as `foo(`, the last
  valid one stays shown. `enter` then says what is wrong and leaves the
  line for you to correct.
* A line of more than 1 KiB is searched for as text, since it is most
  likely something you pasted.
* A match in a diagram that is shown as a drawing has the text of that
  diagram shown in its place, with the match marked. It is drawn again when
  you clear the search with `esc`, or give it up.
* A match that is off the screen to the side, in a wide table or in lines
  that are not wrapped, is scrolled to, also while you type. One that is on
  the screen moves nothing sideways, and `esc` in the prompt gives the view
  back as it was. A jump from the results of a project search scrolls to its
  match in the same way.
* A search never holds up the keys. A slow one, a hard pattern in a very
  long line, goes on beside what you type, and the match shown before stays
  until the new one is found. After `enter`, `n` or `N` the status line says
  `searching…` until then, and the keys you press meanwhile wait for their
  turn.
* `esc` ends a search at any time, also one that runs: while you type it
  takes you back to where you began, and after `n` it leaves you where you
  are. The keys that waited are dropped. `ctrl-c` does the same, and closes
  a prompt as `esc` does in the vi and less profiles.

The project search (`g /`) and, from a script, `search.start` look for the
text as it is given, unless you ask for a pattern with `mode=regex`.

## Keys are commands

Every key runs a command, and the third column of the table shows which.
The same command works from the `:` prompt, from a shell with `pathlamp
run`, and from a script. That is the one idea of the program. For
example, ask which key opens the table of contents:

```bash
# examples/scripts/user-guide.sh
pathlamp run keys.effective context=document | grep -o '"command":"pane.toggle name=toc"[^}]*"keys":"[^"]*"'
"command":"pane.toggle name=toc","context":"document","group":"panes","keys":"t"
```

Or read the headings of a file, with no viewer at all:

```bash
# examples/scripts/user-guide.sh
pathlamp run doc.outline path=fixtures/markdown/outline.md | grep -o '"slug":"[^"]*"' | head -n 3
"slug":"outline-fixture"
"slug":"hello-world"
"slug":"whats-new"
```

And `pathlamp render` prints a file as the viewer would draw it:

```bash
# examples/scripts/user-guide.sh
pathlamp render --width 40 fixtures/markdown/outline.md | head -n 6
# Outline fixture

Intro paragraph.


## Hello World
```

How to use commands from your own programs is in [the scripting
guide](scripting-guide.md). The commands are listed in [the command
reference](commands.md), and [the command API](command-api.md) explains
how they are built.

## Following links and coming back

In a markdown document, links are followed with the keys below. A link
to another file opens it. A link to a place in the same file goes there.
A link to a web address is not opened: it is copied, or handed to a
program of your choice, as `docs/configuration.md` describes under
"External links". On Windows, showing a document contacts no other server
that its text names (`\\server\share\x.md`); following a link to one does.
The document's own server, the project root's, and a drive letter you have
mapped count as yours.

The link you choose with `tab` (or `F`) stays chosen until you go
somewhere else. A key or a click that moves the cursor, the page or the
document ends the choice, also when there was nowhere to move, and so
does `esc`; `enter` then does what it does with nothing chosen, and in a
list it opens the entry you are on. So do going to the help, also when you
come back, and a search that has moved the view, also when you give it up.
The wheel leaves the choice, as do scrolling sideways, copying and opening
a prompt. A new width of the window, a change of wrapping and a reload of
the file end it. While none of the chosen link is on the screen, `enter`
does not follow it; wheel back to it and it does.

A link can lead to a named pipe, a socket or a device. Reading one might
never end, so it is not opened, and pathlamp says which it is. The same
goes for such an entry in a directory list. A step to the next file
passes over it. A pipe whose path you type yourself is read.
Following a link, opening another file, going to a
heading, to a search result or to a definition is a jump, and every jump
is remembered in the history.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `tab` | the next link | `view.goto target=link direction=next` |
| `F` | the previous link | `view.goto target=link direction=prev` |
| `enter` | follow the link | `view.follow` |
| `H` | back | `nav.back` |
| `L` | forward | `nav.forward` |
| `f` | label every link on the screen with a short key, to jump to one | `hints.show` |

`H` goes back through the history as far as you like, and `L` comes
forward again. The history is also a list you can look at (see "The
panes").

## Marks and bookmarks

A mark is a place in a file with a one-letter name. A bookmark is a name
for a file or a directory of the project, and it is kept for next time.
Marks have keys; bookmarks do not, since a bookmark has a name and not
one letter. Bookmarks are used at the `:` prompt (type the command,
then `enter`).

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `m <char>` | set the mark named by the next key, such as `a`, here | `mark.set name={char}` |
| `' <char>` | jump to the mark named by the next key | `mark.jump name={char}` |

The backtick (`` ` ``) followed by a letter jumps to the mark too, as `'` does.
Every command is also available at the `:` prompt:

```bash
mark.set name=a                     # a mark here
mark.jump name=a                    # back to it, as a jump
bookmark.set name=docs path=docs    # a bookmark
bookmark.jump name=docs
```

A lower-case mark belongs to the file it is set in. An upper-case mark
works across files. The emacs profile has the same keys, and also
`ctrl-x r space a` to set and `ctrl-x r j a` to jump. Bookmarks are
listed with `bookmark.list`, and how and where they are kept is in `docs/configuration.md`.

## The panes

A pane is a part of the screen beside the document. There are three:
the table of contents, the directory and the history. Each has a key to
open it and the same key to close it. `w` moves the focus between the
document and the pane, and `esc` in a pane gives the focus back to the
document.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `t` | open or close the table of contents | `pane.toggle name=toc` |
| `T` | open the table of contents, and keep the focus on the document | `pane.open name=toc focus=false` |
| `-` | open or close the directory | `pane.toggle name=dir` |
| `g h` | open or close the history | `pane.toggle name=history` |
| `w` | move the focus to the next pane, or back to the document | `pane.focus direction=next` |

In the table of contents, the keys move and open the headings. The
table of contents also follows where you read, and for a source file it
lists the definitions.

<!-- keys: toc -->
| Key | What it does | Command |
| --- | --- | --- |
| `l` | open the heading's sub-headings | `toc.expand` |
| `h` | close the heading's sub-headings | `toc.collapse` |
| `f` | filter the headings by what you type | `prompt.open kind=filter` |
| `enter` | go back to the document | `pane.focus name=document` |
| `esc` | go back to the document | `pane.focus name=document` |

The directory pane lists the directory of the file you read.

<!-- keys: dir -->
| Key | What it does | Command |
| --- | --- | --- |
| `enter` | open the entry (a directory is entered) | `dir.enter` |
| `h` | go up to the parent directory | `dir.up` |
| `esc` | go back to the document | `pane.focus name=document` |

The history pane, like every list of results, moves with `j` and `k`
and opens the selected entry with `enter`.

<!-- keys: results -->
| Key | What it does | Command |
| --- | --- | --- |
| `j` | the next entry | `pane.move direction=next` |
| `k` | the previous entry | `pane.move direction=prev` |
| `enter` | open the selected entry | `pane.pick` |
| `esc` | go back to the document | `pane.focus name=document` |

`q` quits from everywhere, also from a pane.

## Finding things in the project

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `g /` | search the text of every file of the project | `prompt.open kind=project` |
| `g n` | open the next result without going back to the list | `view.goto target=result direction=next` |
| `g p` | open the previous result | `view.goto target=result direction=prev` |
| `g f` | find a file by a few letters of its name | `prompt.open kind=files` |
| `g t` | find a heading of this document, or a definition of this file | `prompt.open kind=headings` |

The project search lists its results as a document of its own: one line
for each match, each a link. Move with `j` and `k`, open with `enter`,
and `H` comes back to the list. The two finders show a list as you type.
`up` and `down` move in it, `enter` goes to the choice (and `H` comes
back to where you were) and `esc` leaves things as they were.

## Help

`f1`, or `g ?`, opens the help. The first screen is a key sheet for the
place you opened it from. Page down for the reference of every key and
every command. Press `q` to leave it.

<!-- keys: help -->
| Key | What it does | Command |
| --- | --- | --- |
| `f1` | leave the help | `nav.back` |
| `g ?` | leave the help | `nav.back` |
| `q` | leave the help | `nav.back` |

The help is a document like any other: it scrolls, and `/` searches it.

## Symbols

In a source file, `g d` goes to where the name under the cursor is
defined, and `g r` lists where it is used.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `g d` | go to the definition | `sym.definition` |
| `g r` | list the uses | `sym.references` |

The name is the one under the cursor mode (see "Copying"): press `v`,
move onto the name with `w` or `f`, and press `g d`. If the name has
several definitions, they are listed, the ones in your file first. Move
to one with `tab`, open it with `enter`, and `H` goes back.

How well this works depends on the language. The default build reads
the symbols of ten languages with a grammar, through tree-sitter: Bash,
C, C++, Go, Java, JavaScript, Python, Rust, TOML and TypeScript. That
gives the outline its nesting, and definitions are found by what the
grammar says they are. Every other language that has a rule file (the
scope tier) is read by the highlighter's scopes: the outline and the
definitions are good for most of them, but without nesting. A file in a
language with neither has no definitions to find. References are found
by the name alone, with no check of scope or type, so a common name lists
the uses of every definition that has it. The first time, the project is
indexed in the background, and the status line says so. A list you ask
for meanwhile is filled in when that is done. pathlamp built
without tree-sitter uses the scope tier for all of them. The details
are in `docs/configuration.md`, under "Symbols in prose", "Rule files",
"Going to a definition" and "Finding references".

## When a file changes

pathlamp watches the files you have open. When one changes on disk, for
example because an agent is writing it, the document is read again,
once the changes have settled (a tenth of a second). You stay at the
same place: the position, the history and the marks are found again by
their text, so you do not lose your place if lines are added above.
The status line says `reloaded`. A file that is deleted stays on the
screen as it was. Standard input and a pipe are no files to read again;
more of their text is shown as it arrives.

When another program, such as a file server, holds a lease on a file,
pathlamp waits at most two seconds for it to be given back. If it is not,
the file does not open; if it was open already, it stays as it was, and the
status line says why. It is read again when it changes the next time, or
when you reload it.

## Asking git

`:` opens the prompt, and four commands there ask git: `git.status`
lists the changed files, `git.diff` shows what changed in this file,
`git.blame` shows who last changed each line, and `git.show` with an id
shows a commit. They have no keys. Once you have asked, the changed
lines of every file of that repository are marked beside the text, in
source, text and markdown files and in CSV and TSV tables.

A project that somebody else wrote can name programs in its git
configuration. pathlamp does not let git run them, so you can ask about
any project. Programs that your own configuration names do run, such as
Git LFS. A filter that only the project's configuration names is left
out. A diff may then show a short pointer in the place of a large file.
A program that you run yourself, `git` too, is not covered.

A project can also have a file that git waits for without end, a named
pipe. pathlamp ends a git that gets no further for 30 seconds, and the
status line says so. The changed lines are not marked then until a git
command has succeeded there. A git that is only slow is not ended, and
one that waits for a program of your own, such as Git LFS, gets ten
minutes.

When git fails, no document opens and the status line says why: the
file is not in a repository, for instance, or there is no such commit.
Only the marks of the changed lines are left out without a word, and a
git command that the output of a command of your own has run.
More is in `docs/configuration.md`, under "Git".

## Copying

Copying has two steps: choose the text, then copy it. `v` starts the
cursor mode: one character is highlighted, and the keys of the table
below move it. Move it with `h`, `l`, `j`, `k`, `w`, `b` and so on, press
`v` again to start a selection, and press `y` to copy it. You are then
back at the start of what you copied. The selection is still there while
`:` or another prompt is open, and after `esc` there, so that a command
typed after `:` can use it.
Selecting and copying work in the record view (`x`) too: a selection
there covers the values only, never the column names, and `y` copies
the selected part of each value, one per line.

Lines that you select with `V` are copied, and sent, whole. A long line
that the window wraps takes several rows, and `V` marks one of them, but
`y` and `S` take the whole line of the file, with what the rows do not
show, such as the marker of a list item. It is the same for every line
that a marked row shows a part of. In the record view a row is a
field's, not a line of the file: there each value marked is taken whole,
also when it takes several rows and only one is marked. A triple click
selects a line as `V` does, also when you drag on from it, but leaves the
last line end out, so that a command pasted into a shell does not run by
itself. A selection
by characters (`v`, or a drag with the mouse) is taken as it is marked,
and so are the rows of [a formatted file](#formatted-json-and-xml),
since the file may be one long line.

You can go to another pane and come back with the mouse without losing the
selection: a click that only brings you back to the viewer does nothing else.
The next click ends the selection. Inside tmux, and in a terminal that does
not tell the viewer when its pane has the focus, a click never ends it; there
`esc` does. More about the mouse is in
[Mouse](configuration.md#mouse).

A diagram that is shown as a drawing is selected as a whole. As soon as the
selection touches it, by keys or with the mouse, it is highlighted with its
frame, and what is copied is the text it was drawn from, the lines with the
fences included, so that what you paste is a diagram again. `Y` on a drawing
copies that text too.

<!-- keys: cursor -->
| Key | What it does | Command |
| --- | --- | --- |
| `y` | copy the selection, and leave the cursor mode | `sel.yank target=selection` |
| `esc` | leave the cursor mode, and copy nothing | `view.column enabled=false` |

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `v` | start the cursor mode | `view.column enabled=true` |
| `V` | select whole lines | `sel.start mode=line` |
| `Y` | copy the cursor line | `sel.yank target=line` |
| `g y` | copy the place, as `file:line` | `sel.yank target=location` |

Where the copy goes is chosen for you: pathlamp looks at where it runs
(on your own machine, over `ssh`, inside `tmux` or `zellij`) and picks a
way that works there. For the cases where it cannot know, see [the
terminal set-up guide](terminal-setup.md).

### Sending to an agent

When a coding agent runs in another pane of the same zellij or tmux
session, `S` sends it what you have selected, lines selected with `V`
whole. Select some lines (`V`, then
`j`) and press `S`. The first time, a list of the panes opens, the agents
first: `enter` takes the row selected, and typing narrows the list. After
that `S` sends to that pane at once, and the status line says where the
text went. If the pane is gone, or zellij or tmux says that it runs another
program now, nothing is sent and the list opens again. The text arrives in
the agent's prompt with a short instruction before it and its `path:line`
after it, and you press Enter there yourself. [Sending to a
terminal](configuration.md#sending-to-a-terminal) has the rest: other
instructions, other terminals, and what to be careful with.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `S` | send the selection to another pane | `view.send` |

## Formatted JSON and XML

A JSON or XML document is often one long line: an agent's answer, a
lock file, a compact API reply, an SVG. Such a file, one with a line over 200 bytes that
splits into rows, opens formatted by itself; an indented file opens as
written. The option `format.auto` (`minified`, `always`, `never`) and
`format.auto_min_line` decide it. `view.format` shows a document as rows, one
value to a row, indented by two spaces for each level, and shows it as
written again when you ask a second time. The key `=` runs it in every
profile; it is also a command, so you can run `view.format` from the `:`
prompt, or with `pathlamp ctl view.format` against a running session.

The file is never changed, and every position stays a position in the
file: the cursor, the search matches, the selection and the line you
open in your editor are where they were. The view stays on the place it
showed when you switch. A JSON Lines file (`.jsonl`, `.ndjson`) shows
each line as its own rows; a line that is not one value is shown as
written behind a `!`. A text that is not valid stays as written, and
the message line says where the check stopped: `not formatted: invalid
JSON at 3:3: ...`. Invalid XML does the same: `not formatted: invalid
XML at 2:7: ...`.

A record is a source line, so a JSON Lines log reads as a list of
objects with one blank row between them: `:120` goes to record 120, the
gutter numbers the records, and the status line counts them. A log
piped in on standard input, or a file with no known type, is taken as
JSON Lines when it starts with `{` or `[` and every line that is not
blank is one JSON value. A log that grows keeps its formatting when it
is reloaded (with `user.follow`, as it grows), and the new records are
formatted.

XML (`.xml`, `.svg`, `.xsd`, `.xsl`, `.xslt`, `.plist`, `.rss`,
`.atom`, or a file without a known type that starts with `<`; never
HTML) is shown one element per row. An element with text, or with text
beside child elements, or with `xml:space="preserve"`, is shown as
written on one row, its white space included; so are comments, CDATA
sections, processing instructions and the DOCTYPE. A tag, comment or
such element that spans lines in the file keeps those lines: the later
ones are shown as written, without indent. The status line says `formatted` while the
rows are shown.

A large file is formatted by a job: the file shows as written until it
is done, with `formatting…` on the status line, `view.format` answers with
`reason: "pending"` and the job (so a script can `job.wait` on it), and the
view then switches on the place it was on. A job that is cancelled
(`job.cancel`) or fails leaves the file as written, and is not started again
by itself: press `=` to try once more. A line longer than `format.max_line` (64 KiB) is never formatted.
A JSON Lines file of any size is formatted at once.

Your choice holds for the file until you change it: when the file is
reloaded because it changed, when you come back to it from the help or
another file, and when it was closed and is opened again. A file you
chose to see formatted that is not valid when you come back is shown as
written, with the reason, and formatted when it is valid again. A file
you have not chosen for is shown as `format.auto` says. Nothing is
remembered when pathlamp is closed. `pathlamp render` and a pipe print the file as written.

Known limits:

- Search runs on the file's text, so a pattern typed as the formatted
  view shows it (`"a": 1`) does not match `"a":1`.
- A fenced `json` block inside a markdown file is not formatted.
- A `.jsonc` file with comments is not valid JSON, so it stays as
  written.
- XML entities are not resolved and no DTD is read: `&amp;` is shown
  as written.

## Diagrams in markdown

A fenced block in the language `mermaid` is drawn as its diagram: a
flowchart, or a sequence, class, state, entity relationship or gantt
diagram. The drawing is text, so it is there in every terminal, also over
ssh and inside tmux and zellij, and `pathlamp render` prints it too.

You see the source, as it is written:

- for a moment, until the drawing is ready;
- of a diagram of another kind, such as a pie chart or a mind map, of one
  with an error in it, and of a very large one; there is no message;
- while a search has led into it, until you clear the search with `esc`;
- of all of them with the key `=`, which shows the file
  [as it is written](#markdown-as-it-is-written), and after you turn
  drawings off: `view.draw = false` in the settings, or
  `config.toggle name=view.draw` in a running viewer. That turns off the
  formulas and the images too.

A diagram is drawn for the width of the window, and again when that
changes. One that needs more room is wider than the window: `.` and `,`, or
`shift-right` and `shift-left`, scroll sideways, as in a wide table.

A search finds the text of the source, not the drawn lines: see [Moving and
searching](#moving-and-searching). A drawing is selected and copied as a
whole, and you get its source with the fences: see [Copying](#copying). The
[configuration guide](configuration.md#diagrams) has its colours and
characters.

## Formulas in markdown

A formula in TeX is known as one in a markdown file, wherever text can be:

- `$x^2$` and `` $`x^2`$ `` within text;
- `$$x^2$$`, which is a formula of its own when it begins its line and ends
  one, and can go over many lines;
- a fenced block in the language `math`.

A formula is drawn as mathematics in a terminal that can show pictures: one
with kitty's graphics protocol, such as kitty itself, and zellij 0.45 inside
it. Its source is on the screen first, and the picture takes its place when it
is ready, a moment later. The picture is made for the size of your letters, and again when you
change the font size, and it has the colour of your text. A formula right
under a line of text, with no empty line between, is drawn between the rows
of the text.

A formula within a line of text, in a heading, a list or a table too, is drawn
in its line, and the words are wrapped round it. It is as high as one row, so
`$x_1$`, `$E = mc^2$`, `$\sqrt{x}$` and `$\sum_{i=1}^n i$` are drawn, some a
little smaller or higher than the letters beside them. A fraction or a matrix
would be too small to read, and stays its source.

You see the source, as it is written, where there is no picture:

- in tmux, GNU screen and a terminal without that protocol;
- of a formula within a line of text that is too high for one row, or, outside
  a table, wider than the text;
- of one with a command that is not known or an error in it, and one far
  wider than the window; one that is a little too wide is made smaller;
- while a search has led into it, until you clear the search with `esc`;
- of all of them with the key `=`, which shows the file
  [as it is written](#markdown-as-it-is-written), and after you turn
  drawings off: `view.draw = false` in the settings, or
  `config.toggle name=view.draw` in a running viewer. That turns off the
  diagrams too.

A formula that is drawn is selected and copied as a whole, as a diagram is:
what you copy is its TeX, with the marks around it. The selection and the
column cursor are seen at the left and right edge of a formula of its own. One
within a line of text is underlined instead. The line the cursor is on is not
marked at a formula of its own; the status line says where you are.

If you change the colours of your terminal while pathlamp runs, the formulas
keep the colour they had until you suspend with `ctrl-z` and come back with `fg`.

The source has a colour of its own (the theme classes `math.inline` and
`math.block`), and its commands, numbers and operators those of LaTeX code
(`token.*`). Nothing in it is read as markdown: `$a_1 + b_1$` has no
emphasis. A script finds its TeX in `doc.blocks`.

Prices and shell variables are left alone: `$5 and $10`, `$HOME/bin:$PATH`
and `kill $$ and $$` have no formula. A dollar sign opens one only when no
letter or digit is right before it, and closes one only when no letter,
digit, `{` or `(` is right after it; Chinese, Japanese and Korean letters
can stand on both sides. A sign in quotes or brackets, as in `"$@" or "$*"`
and `($) and ($)`, is only a sign: a formula does not begin with `)`, `}` or
a quote, nor end with `(`, `{` or `"` without a backslash. There is no blank
just inside the dollar signs, but for `$$` that begin a line and end one.
`\$` is always a dollar sign, and in code there are no formulas. `\(…\)` and
`\[…\]` are not read.

## Images in markdown

An image in a markdown file is shown as a picture when it is alone on its line
in a paragraph, also in a list, a quote or a footnote, and your terminal can
show pictures, as for formulas above. A PNG, JPEG, GIF or WebP file can be
shown; of an animation you see the first picture. Everywhere else, and where
there is no picture, you see its text, `[image: alt]`. pathlamp opens only
files within the project of the document, and fetches nothing from the network.
The [configuration guide](configuration.md#images) has the size limits.

A picture is a link: `tab` moves to it, and `enter` follows the link round it.
With no link round it there is nothing to open: the status line says what the
file is, as `green.png: image, 100 x 80`.
When it has the focus, the left and right edge of the picture are highlighted. A picture is selected and copied
as a whole: you get its markdown. The key `=` shows the file
[as it is written](#markdown-as-it-is-written), with no pictures, and
`config.toggle name=view.images` turns images off and on.

## Markdown as it is written

A markdown file opens rendered: a link shows its text and not its target,
a table is drawn, front matter and link definitions are not shown. The
key `=` (`view.format`) shows the file as it is written, one source line to
a line, and rendered again when you press it a second time. So you see
where a link goes, how a table is typed, and the source of a diagram or a
formula. A search that leads into one of these shows the source of that one by
itself.

Should the part of pathlamp that reads markdown ever fail on a file, you see
its text as it is written, and the status line says `shown as text: the
markdown parser failed on this file`. `pathlamp render` prints the text and
says the same on standard error. That is a fault of pathlamp, not of the file.

It has the colours of the rendered view: a heading with its `#`, emphasis,
inline code, formulas and links with their marks, front matter as a comment,
and the code of a fence and the TeX of a formula as in an editor. The mark
of a list item, the `>` of a quote and the bars of a table are plain.

It is the same document. The cursor stays on its line, and in the cursor
mode on its character. Search, copying, headings, the contents pane, marks
and `t` work as before, and links are selected and followed in either view.
Line numbers (`view.line_numbers`) and wrapping (`view.wrap`) are those of a
source file. The status line says `source` while the file is shown so.

Your choice is kept for the file as long as pathlamp runs: it is shown as you
left it after the help, after another file, and when you closed it and opened
it again, until you press `=` once more. Another markdown file opens
rendered. Nothing is remembered between sessions, and `pathlamp render`
prints the file rendered. The options `format.*` are for JSON and XML only.

A document of any other kind has only one view, and `=` says so.

## The status line

The last row of the screen is the status line. From the left it shows the
path of the file, a word for the state (`mouse` when the mouse works,
`mouse off` after you pressed `M`, `no mouse` when this terminal cannot
report it, `cursor`, `select` or `lines` in the cursor mode), the line
you are on of how many, and how far down the file you are in percent. A
short message appears there for a moment after something happens:
`reloaded`, how much was copied. The next key clears it. While the
session reads the project for symbols the line says `indexing…`, and while
the rows of a large JSON or XML file are made `formatting…`.

A file of more than 256 KiB opens at once as plain text, and the line says
`reading…` until the file has been parsed. You can move, search and select
meanwhile. Then the document takes the place of the text by itself, with its
colours, tables, headings and links, and you stay on the line you were on.
What you choose with `=` meanwhile holds for the document that comes. If the
file cannot be parsed the message line says why, and the text stays; type
`:doc.reload`, or close the file and open it again, to try once more. A large
file of plain text has nothing to be parsed, and says nothing.

When such a file changes on the disk, what you read stays on the screen, whole,
and the line says `reading…` until the new text has been parsed. Then that is
shown, with your place in it, as after any reload. A file that goes on changing
meanwhile is read once more after that, so you see it newer and newer.

On a narrow terminal the state goes first.

## Other key profiles

The keys in this guide are the vi profile. There are two more: `emacs`
and `less`, which keeps the keys of the `less` program. Choose one for a
single run with `--keys`, or for good in your configuration file:

```bash
pathlamp --keys less README.md
```

```toml
[keys]
profile = "emacs"
```

The keys that differ most are the project search and the finders, which
the less profile reaches with `esc` first, because `g` is `less`'s own
key: `esc /` for `g /`, `esc f` for `g f` and `esc t` for `g t`. In the
less profile `f` is a page forward, and `m a` and `' a` set and jump to
a mark. `enter` there is a line down, as in `less`, until there is
something to follow: it follows the link you selected with `tab` or
`shift-tab` while you can see that link, and opens the entry you are on
in a list of results or a directory; `j` and `e` still go a line down.
`&` there asks for a pattern, a regular expression as after `/`,
and shows only the lines that match it; from any profile that is
`:prompt.open kind=lines`. `&` there searches the list again, and `&`
with an empty line gives the whole file back, at the line you are on;
`left` returns to the list. With a selection, as you make one with the
mouse, `y` copies it and `esc` ends it; without one `y` is a line up.
With a selection `esc` only ends it; `esc u`, `esc v` and the others work
once there is none. With no selection a lone `esc` ends the choice of a
link, and `esc u`, `esc v` and the others work as before; a key after
`esc` that goes on with none of them is itself. `v` opens the file in your editor, as `E` does in every
profile; in the cursor mode it starts a selection. In the emacs profile, `ctrl-n` and `ctrl-p` are aliases of the
vi motions, and `D` and `R` are the definition and the references.
The full tables of the three profiles are in the [key sheet](keys.md).
Inside the program, `f1` shows the same sheet for your profile.

A key profile is not a configuration profile: `--profile emacs` does not
choose the emacs keys. Under "Profile" in "Words used" the two are told
apart.

## Editing

pathlamp does not edit. It hands the file to a program that does:
pathlamp gives the terminal to the program, waits until it ends, and
then takes the screen back. When the file was changed, you see it as it
is now.

<!-- keys: document -->
| Key | What it does | Command |
| --- | --- | --- |
| `E` | open the file in your editor, at the line you are at | `user.open_editor` |

The editor is the one `VISUAL` or `EDITOR` names, and there are
defaults for when neither is set; "The editor" in
[`configuration.md`](configuration.md#the-editor) tells which, and what
a graphical editor needs.

For another program, or other arguments, declare a user command in
`foreground` mode. Write a small script, say
`~/.config/pathlamp/bin/edit.sh`, and make it executable:

```bash
#!/bin/sh
exec "${EDITOR:-vi}" "+$PATHLAMP_LINE" "$PATHLAMP_FILE"
```

Declare it in your configuration file, and bind it to a key you choose:

```toml
[commands.edit]
run  = "~/.config/pathlamp/bin/edit.sh"
mode = "foreground"

[keys.document]
"e" = "user.edit"
```

`PATHLAMP_FILE` and `PATHLAMP_LINE` tell the program which file and
which line you were at. The program runs with your own authority, so
declare only programs you trust. The fields of a user command, and the
other variables, are in `docs/configuration.md` under "User commands".

## Words used

Each word is explained once, here. Words that only matter to people who
work on pathlamp itself are not in this list; they are in the other
documents of the `docs/` directory.

- **Command**: one thing the program does, with a name such as
  `pane.toggle` and sometimes parameters, such as `name=toc`. Every key,
  every item you type at the `:` prompt and every call from a script is a
  command. A command string is the name and its parameters on one line.
- **Key context**: the place a key is read in. The same key can do
  different things in the document, in the table of contents (`toc`), in
  the directory pane (`dir`), in a list of results (`results`), in a
  prompt, in the help, in the cursor mode and where there is a link to
  follow (`link`). A context that has no
  binding for a key lets the document's binding work.
- **Document**: what the viewer shows: a file, a directory listing, a
  list of results, the help or standard input.
- **Results document**: a document of one line per entry, each line a
  link. A project search, a list of definitions and the history pane are
  results documents.
- **Pane**: a part of the screen beside the document that shows a list:
  the table of contents, the directory or the history.
- **Mark**: a place in a file with a one-letter name, that you can jump
  back to.
- **Bookmark**: a name for a directory or a file of a project. It is
  kept between sessions, one set for each project.
- **History**: the list of the places you have jumped from. `H` goes back
  in it and `L` forward.
- **Hook**: a program of your own that pathlamp starts when an event
  happens, for example when a document is opened.
- **User command**: a program of your own that you give a name in the
  configuration file, so that it is a command like the built-in ones.
- **Job**: work that runs in the background and reports when it is done,
  so that the viewer never freezes. A project search and the symbol index
  are jobs.
- **Watcher**: the part of pathlamp that notices that an open file has
  changed on disk and reads it again. This is the live reload.
- **Status line**: the last row of the screen, with the path, the state,
  the position and short messages.
- **Profile**: the word means two things. A key profile is a set of keys:
  `vi`, `emacs` or `less`, chosen with `--keys` or `keys.profile`. A
  configuration profile is a file of options that you layer over your
  base file, chosen with `--profile`. They are not the same: `--profile
  emacs` does not choose the emacs keys.
