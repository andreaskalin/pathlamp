# Changelog

What a user notices in each version of pathlamp, newest first.

## 0.3.0 (not released)

### What works differently

* **Your settings, bookmarks, visited files and search history from 0.2.2 are read as they are.** No setting and no
  command is renamed or gone. The symbol index is made anew: until `sym.index` has run again,
  `pathlamp run sym.search` answers from nothing, with `complete: false`. The viewer indexes by itself when you ask for a
  definition. What follows is what works differently with the same files.
* **The diagrams, formulas and images of a markdown file are drawn**, where the terminal can show them (diagrams are
  text and need no more than any terminal). To see the source as before, set `view.draw = false`; `view.images = false`
  turns off the images alone. 0.2.2 knows neither setting and says so if you go back to it.
* **`pathlamp render` prints diagrams as drawings too**, and an image as `[image: alt]`, where it printed the bare
  alternative text. `view.draw = false` in your settings gives the source of the diagrams. Formulas are printed as their
  source.
* **Lines selected with `V` are sent and copied whole.** In a narrow window `V` marks one row of a long line, and `y` or
  `user.send` took only that row, cut in the middle of a word. Now they take every line of the file that a marked row
  shows a part of, from its start to its end. In the record view they take each value marked whole. A triple click
  counts as `V`, also when you drag on from it, but without the last line end, so that a command pasted into a shell
  does not run by itself (`sel.set` takes a `mode` for a script to do the same). A selection by characters,
  a double click or a drag is taken as marked, and so are the rows of a formatted JSON or XML file. A script finds the
  lines at `taken` in what `sel.get` answers; a declared command with `stdin = "selection"` gets them too.
* **A click that only brings you back to the viewer leaves your selection as it is.** When you marked lines, went to
  another pane and came back with a click, the selection could reach to where you had clicked, and the next `y` copied
  something else than you had marked. Now such a click does nothing else than bring you back, also when nothing is
  selected. The click after it ends the selection, also one made with `v` or `V`, which it used to extend; the
  cursor then goes where you clicked. Inside tmux, and in a terminal that does not tell which pane has the focus, a
  click leaves the selection as it is; `esc` ends it.
* **The wheel scrolls the text and leaves what you have selected.** One step of it used to stretch the selection, or to
  move its end. Now you can look further and come back: `y` and `S` take what you marked, on the screen or not, and
  the next key that moves the cursor, or scrolls, comes back and goes on from where it was, after a drag from the end
  of the selection. A script scrolls the same way with `view.scroll` and `keep_selection`.
* **`:` and the other prompts keep your selection and the cursor mode.** They ended both, so a command typed after `:`
  could not use what you had selected with `v` or `V`. Now it can, and `esc` in the prompt gives back what was there.
* **In the less profile `enter` follows a link and opens an entry of a list**, and `tab` and `shift-tab` select the
  links on the screen. Where there is nothing to follow, `enter` is a line down as before. For a line down always, put
  `"enter" = "view.scroll unit=line"` under `[keys.link]`.
* **A link you chose with `tab` is let go when you move on**, in every profile, so that `enter` never follows a link
  you have left behind. After `tab` and `j` in a list, `enter` opens the entry you are on; it opened the one chosen. A key
  or a click that moves the cursor, the page or the document ends the choice, and so does `esc`. The wheel leaves it, and
  while the link is off the screen `enter` does not follow it. In
  less, a lone `esc` now does that, and a key after it that begins no `esc` sequence acts as itself: `esc` then `tab`
  chooses a link. A script ends the choice with `view.clear_link`; `search.clear` ends it too, and `view.scroll` keeps it
  with `keep_selection`.
* **In the less profile `y` copies what you selected with the mouse.** It scrolled a line up and copied nothing. Now
  `y` copies a selection and `esc` ends it, as in the vi profile. With a selection `esc` does only that: press it
  again for `esc u`, `esc v` and the other `esc` keys. `v` opens the editor, as in `less`.
* **In the less profile `&` asks for a pattern and shows only the lines that match**, as in `less`. The key only gave an
  error. `&` with an empty line shows the whole file again, at the line you were on in the list; `left` goes back to the
  list. In the other profiles it is `:prompt.open kind=lines`. A pattern that takes long does not hold the viewer, nor does
  `:search.filter_lines`: the status line says `searching…`, and `esc` ends it.
* **A file of more than 256 KiB opens at once as plain text**, and takes its colours, tables and links when it has been
  read. You can move, search and select meanwhile; the status line says `reading…`. When such a file changes, the old
  text stays until the new one is ready.
* **Scripts and large files:** `doc.open`, `nav.goto` and `doc.reload` over the socket still answer when the file has
  been read. Only in an array of requests do they answer at once, with `complete: false` and a `job` to wait for.
  Send one request on each line instead (`docs/scripting-guide.md`). A hook on `doc.opened` starts when the file has been
  read, and the lines that a hook or a command of your own prints wait for it. Only a program that you start while the
  status line says `reading…`, and that asks back with `pathlamp ctl`, is answered about the plain text
  (`docs/configuration.md`, "A large file and your programs").
* **Scripts that read the links of a list of results** (`doc.links`) get `%` as `%25` and `#` as `%23` in every target,
  and mostly `:LINE:COL` at its end. Give a target to `fs.resolve` and do not cut it yourself.
* **Ignore files are read as git reads them**, a `.ignore` too. `{a,b}` is the name of a file and leaves out neither `a`
  nor `b`, a tab at the end of a line belongs to the rule, and a rule after a line that is not UTF-8 holds. A line `*.{o,a}`,
  which left out both kinds, is to be written as two lines. What still differs from git is in `docs/configuration.md`.
* **`fs.list` with `ignore=true` is a job**, so that a project with many or slow ignore files does not hold up the
  viewer, and `job.cancel` ends it. A script that uses it has to change: it gets `{"job":"j1","state":"running"}` where
  it got `entries`. On the command line, add `--wait`: `pathlamp run --wait fs.list path=. ignore=true` prints
  `{"entries":[...]}` as before. A program that talks to the socket asks `job.wait` for the result, and so does
  `pathlamp run --batch`. Without `ignore` the answer comes at once, as before, and a `path` that cannot be listed is an
  error at once in both.
* **The choice you make with `=` is kept for the file** while pathlamp runs, for JSON and XML too: after the help, after
  another file, and when you close the file and open it again. It ended when you looked at something else.
* **A send template gets `{selection}` without its last line end where the template goes on with one**, so that whole
  lines are followed by one blank line and not two. A template of your own that relied on the second blank line needs
  one more `\n` after `{selection}`.
* **A copy that Ptyxis, GNOME Terminal and other VTE terminals would drop is refused, with a message.** They ignore the
  sequence that a copy over ssh uses (OSC 52), and pathlamp said that it had copied. The message says what to do
  instead; `clip.copy` gives error 1004 `clip.osc52_unsupported`.
* **Building needs Rust 1.92**, and not 1.90. A build with `--no-default-features` draws diagrams, but no formulas or
  images; add `--features pictures` for them.

### New

* **Mermaid diagrams are drawn as text**, in every terminal: flowcharts, sequence, class, state, entity relationship and
  gantt diagrams. Other kinds, and a diagram with an error in it, are shown as their source. A search that leads into a
  drawing shows its source, and copying a drawing copies its source. A diagram whose drawing would take
  more than 16 MB is shown as its source too, and so are those past 32 MB in one document until you scroll to them;
  `pathlamp render` leaves those as source.
* **Formulas in TeX are drawn**, in a terminal with kitty's graphics protocol: `$…$` within a line, `$$…$$`, and a `math`
  block. In other terminals, and in tmux, you see the source, with colours. Prices and shell variables such as `$5` and
  `$HOME` are left alone, and nothing in a formula is read as markdown any more.
* **Images in markdown are shown** in the same terminals, when an image is alone on its line. PNG, JPEG, GIF and WebP
  files within the document's project are opened; nothing is fetched from the network. `enter` on an image follows the
  link round it, or says its name and size.
* **`=` shows a markdown file as it is written**, with colours, and rendered again when you press it once more. So you
  see where a link goes and how a table is typed. Search, copying, links and the contents pane work in both views.
* **`S` sends what is selected to another pane**, in all three key profiles (`view.send`). The first time, in zellij and
  tmux, a list of the panes opens, with the agents first: type to narrow it, and `enter` picks a pane and sends. After
  that `S` sends there at once. A key of your own on `S` stays yours, and so does a sequence
  that begins with it, as `"S a"`: `S` then waits for the `a`, and alone it does nothing unless you bind `S` too. The
  same goes for the other keys that are new since 0.2 (`keys.lint` lists them; `docs/configuration.md`).
* **The list of panes has a heading over its columns**, and what you type is looked for in all that a row shows, the
  title too. Panes matched by their title alone come last, since a program can choose its title.
* **Sending and pairing say what happened**, such as `sent to terminal_2 (claude)`, or why nothing was sent.
  `:prompt.open kind=panes` opens the list of panes to pick another one.
* **`pathlamp <(command)` shows what the command prints**, also for several commands at once. The text of a pipe is shown
  as it arrives, and the keys work meanwhile. The viewer said that there was no such file. `doc.reload` of a pipe is no
  error any more: it shows what has arrived since, as for standard input.
* **A list of definitions, references, callers or callees fills itself in** when the project has been indexed, also when
  you have moved in it. 0.2.2 did so for definitions and references only, and not when you had pressed a key.
* **The lines that have changed since the last commit are marked in CSV and TSV files too**, once you have asked git.
* **`W` cuts a list of results to one row for each result**, and `,` and `.` scroll it sideways. The key did nothing
  there. A list starts wrapped, also with `view.wrap = false`, as before.
* **For your own keys in the less profile:** a key or a sequence under `[keys.document]` gives way while there is
  something to follow (`enter`) or text is selected (`y`, `esc`). To have it there too, bind `enter` under `[keys.link]`,
  and `y` or `esc` under `[keys.select]`.
* **For your own keys and themes:** the key context `link` is in effect where there is something to follow. The theme
  classes `math.inline`, `math.block`, `diagram.node`, `diagram.edge`, `diagram.label` and `diagram.group` are new.
* **For scripts:** `doc.draw` gives a diagram as rows of text and a formula as SVG. `doc.links` takes a `range`,
  `user.send_panes` takes `open=false`, `view.cursor` takes an `index`, and `term.caps` has `images` and `cell_size`.

### Mended faults

* **The row you are on is seen in a directory, on a folder too.** It was marked in bold only, which a folder's name is
  already: from one folder to the next nothing changed but the status line. Now the row is in reversed colours, in a
  directory you have open and in the directory pane while it has the focus.
* **The line you are on is seen when it is empty.** After a jump to an empty line, such as `enter` on an empty entry of
  a list, no row had a mark. Now its row has one reversed cell.
* **An empty line at either end of a selection is marked** in files shown as text or source, in code blocks and in
  lists of results. A drag from or to an empty line or an empty entry marked the rows with text only, though `y` copied
  the empty line too.
* **What you mark in the help with the mouse can be copied.** `y` did nothing there, or scrolled a line up in the less
  profile, and `esc` left the selection. Now they copy it and end it, as in a document.
* **A damaged file of bookmarks, visited files or search history is no longer written over.** One that cannot be
  parsed is kept as `<name>.json.damaged` and the status line says where; one that cannot be read stays as it is, and
  the `bookmark.*` commands say why. A write that fails is told of too. 0.2.2 and older took such a file as empty and
  replaced it, and said nothing of a write that failed.
* **Two viewers in one project no longer lose each other's bookmarks, visited files and searches.** Each command reads
  the file anew, and a write adds only what its own viewer did, so what you set or delete in one is so in the other at
  its next command. 0.2.2 and older wrote the whole list they had in memory, and the last to write won.
  A viewer of 0.2.2 that is still open does so also after the upgrade: quit all viewers and open them again.
* **An application that you opened with `user.open_with` goes on when you quit pathlamp.** On a desktop that `xdg-open`
  does not know, such as i3, the application was ended the next time it wrote a message, with what you had not saved in
  it. The same went for the program of an `[open_with.EXT]` rule. That opening failed is still shown, with the exit
  status; what the program wrote about it is no longer in the status line or the result, unless the rule has
  `stdout = "status"` or `"commands"`.
* **A small markdown file can no longer use up the memory with one very wide table cell.** This is the known fault of
  0.2.2. In such a table the wide cell is wrapped, and the table scrolls sideways.
* **A small markdown file can no longer take gigabytes of memory because of short lines deep in lists and quotes.** Every
  row held a copy of every bar and indent before it, so that 300 KB of such lines took over a gigabyte in
  the viewer and in `pathlamp render`. Now the rows of a block share them, and take about what they take outside a list.
* **A project can no longer make git wait for ever** with a named pipe in the place of a file that git reads. pathlamp
  ends a git that gets no further for 30 seconds (on Linux and macOS), with error 1005 `git.timeout`, and leaves no git
  behind when it ends itself. A program that git started and left behind does not hold the answer either.
* **Your terminal is given back in more cases:** when another program interrupts the viewer (`SIGINT`, `SIGQUIT`), when
  pathlamp crashes while it draws, when it is ended while the terminal takes no output, and when taking the terminal at
  start fails part way. After the last of these you had to type `reset`.
* **Lines read straight from the control socket are safe to print.** A program that reads the socket itself and prints
  the raw lines got DEL, C1 controls, bidi controls and tag characters unescaped: those of a viewed file in the answers
  of `job.wait` and in events, and its own in the answers of `events.subscribe` and `events.unsubscribe`. `pathlamp ctl`
  was not affected. Now all of them are escaped.
* **Messages about a session or its socket are safe to print.** A session name or a path
  that holds control characters was written to standard error as it was, and could clear or colour your terminal.
* **A `tags` file or an `.editorconfig` made to be slow costs little.** Many tags for one place on a very long line, or
  number ranges with very long numbers, could still hold the viewer for some time.
* **Large CSV files and tables open and scroll fast.** A CSV file of 5 MB could hold the viewer for several seconds and
  take more than a gigabyte of memory. Tables with hundreds of columns scroll faster too.
* **A hit opens its file, whatever the file is called.** Enter in a list of results, and `pathlamp FILE:LINE`, failed
  or opened another file for names such as `c#/a.txt` or `My%20notes.md`. In a markdown link, `%23` and `%3A` are now
  a `#` and a `:` of the file's name, no longer the start of a heading or a line. An entry whose line is empty, and one
  of a list that was filtered twice, can be opened too.
* **A list of hits narrowed with `&` keeps its links.** Its entries open their hits, `&` with an empty line shows the
  whole list again at that entry, and the next and previous result (`g n` and `g p`; `esc n` and `esc p` in less) step
  through what the narrowed list shows. In 0.2.2 the entries of such a list opened nothing.
* **The hits of a search stay highlighted while more input arrives**, from standard input or a pipe, those in the new
  lines too, and when a large file that was searched while it was read has been parsed. In 0.2.2 the highlights were
  gone at the next piece of the input, until `n`.
* **Following goes on to the last of two quick writes.** When a file was written twice in quick succession,
  `user.follow` could stay at the first change, or go on to line 1 a second later, and the list of changes said the
  same. Both now have the line of the last text.
* **Following a large source file that is written often no longer fills the memory.** After each write the colouring of
  the text before went on to its end; it stops at once now.
* **A batch of `pathlamp run --batch` can wait for a job.** `job.wait` for a job that is running was error 1004
  there; now it waits and answers with the result, and keeps `timeout_ms`. So `search.tree` and `job.wait` in one batch
  give the result every time.
* **A command typed at the `:` prompt says what it did, as its key does.** `:view.follow` on a link to the network or
  on an image, `:sel.yank target=line` and `:config.toggle` left an empty message line. What they say stays until the
  next key.
* **A search shows a hit that is off the screen to the side**, in a wide table or in lines that are not wrapped, as
  `less` does. `tab` scrolls sideways to the link it selects in the same way.
* **A click no longer scrolls the text away.** In a line taller than the screen it jumped to the start of the line, and
  in the directory pane the rows could move, so that a second click hit another file.
* **Git is asked in your directory also when its name is not UTF-8.** `git.status` and the other git commands failed
  there, or answered for another directory: one with the replacement character U+FFFD where yours has the bytes that are
  no text.
* **The diff and the change marks of a file are its own.** For a renamed file they could also show files of a new
  directory with the old name, and mark the first line as added. `git.diff` now shows the asked file only, also with
  `diff.relative` set and in a repository whose `core.worktree` names a directory above it. A file that is outside its
  repository's work tree shows `no changes`.
* **The viewer says why a git command gave nothing**, for instance that a file is in no repository. It said nothing.
* **Nothing of a strange markdown file is dropped or taken for something else.** A footnote's reference within more than
  16 levels of emphasis and links was not shown, and a NUL counted as a space, so that a damaged line could become a
  heading or a list. It is shown as `^@` now, as in any text file.
* **The code of a block that is never closed is shown in a list and in a footnote too.** The frame could be empty.
* **Lists are drawn up to 48 levels deep**, where two columns of indent are one level. The limit was 16. At most 16 marks
  on one line still count.
* **Long CSV records are read like other text.** In a record that takes several rows, `j`, `n`, `Y`, marks and clicks
  could go to another line of it. After a line break or doubled quotes in a field, a search and a click found the wrong
  word, and a row copied with `V` could lose its last quote.
* **The first line of a file is copied without its byte order mark**, a character that is not seen and that can break
  what you paste it into.
* **A code block or a table is shown past column 65,535** when you scroll sideways. It was blank there.
* **A jump to a blank line of a markdown file or a table goes to one place**, by `:`, by a typed number and after a
  reload. The screen could show one line while marks and `n` went by another.
* **The new links and the outline come after a reload**, also when the file changed while pathlamp still looked through
  the text before.
* **A file that another program keeps to itself no longer holds the viewer** (a lease, as file servers take them).
  pathlamp waits two seconds and then says so.
* **A send to tmux that is cancelled or takes too long leaves no text in a tmux buffer.**
* **A search or a finder that you cancel stops also among files that the ignore files leave out.** It went on until it
  came to a file that they do not, which could take seconds in a directory with many of them.
* **A name in an empty list of results is looked up in the project that the list is about**, not in the one indexed last.
* **Smaller things in the viewer:** the history of `:` has the commands that open another prompt; the history pane shows
  the line you are on; link hints of two letters are shown whole; `n` and a click in a tall table row go to the row that
  shows the text.
* **Closing the file finder at once no longer leaves `walking: N files` on the status line.** When you closed it
  before it had read through the project, the words stayed until another message took their place.
* **`kill %1` ends a viewer that you have just stopped with `ctrl-z`.** When the command was typed within a twentieth of
  a second after the stop, as a script does, the viewer could stay stopped: on a Mac, and on Linux when something more
  was typed after the command.

## 0.2.4 (2027-01-01)

A security fix for Windows. All versions before have the fault. If you use pathlamp on Windows in folders that others
made, such as an unpacked archive or a shared disk, update. Linux and macOS do not have it.

* **On Windows a link in a folder no longer makes pathlamp contact another computer before you open it.** A symbolic
  link or a junction can lead to a folder on a server. pathlamp looked through such links by itself, when it opened a
  document in the folder or listed it, and Windows then contacts that server and normally offers to sign you in: the
  server learns that you were there, your user name, and an answer from which a weak password can be guessed. No file
  was sent, and no program was run. Now pathlamp reads what a link says before it looks behind it, and follows none to
  another server until you open it. A listing shows where it leads.

  What you may notice on Windows: git is not started for a project whose `.git` is, or names, a repository on another
  server than the project's; an `.editorconfig`, `.gitignore` or `tags` file behind such a link is left out, and you are
  told; the same goes for a link of which pathlamp cannot tell where it leads. Links that stay on your computer, or on
  the server that the project is on, work as before. Not covered is what git itself follows once you have asked
  pathlamp about a project's git: links and names inside a `.git` directory, and the `.git` of folders below the
  project. Nor is, in every case, a file or a folder that somebody replaces with such a link while you have it open.
  See `docs/configuration.md`.

Also new, as text only: instructions that you can give to Codex or Claude Code, so that the agent shows you code in the
pathlamp you have open. They are in `examples/agents/`, and `docs/scripting-guide.md` says how to use them. Thanks to
bernhauser on GitHub, who wrote them.

## 0.2.3 (2026-12-31)

A security fix. All versions before have the fault. If you open files with `pathlamp *` in folders that others made, such
as an unpacked archive or a cloned project, update.

* **File names are no longer taken for options or commands.** With `pathlamp *` the shell gives pathlamp the names of
  the files, and pathlamp could read them as an option, or as a subcommand and its command. Whoever made the folder could
  so have a program run with your rights, either as soon as the viewer opened, or in another pathlamp that you had open.
  You had to run `pathlamp *` there, or another pattern such as `*/*`; opening its files by name, or the folder itself,
  was safe. Now pathlamp stops with status 2 before it reads anything, and says which names it means, when
  * an argument that starts with a `-` is also the name of a file in the working directory, or
  * after `run` or `ctl`, both that word and the command are names of files there.

  To open such files write `pathlamp ./*`, and `./*/*` for `*/*`. With an older version write it always.

  What you may notice: an option or a command that you do mean is refused in a folder that has files of the same
  names, or that you may not enter; start pathlamp in another directory then. Not covered are names that another
  program lists, also of this folder, as in `pathlamp $(ls)` or with `xargs`: pathlamp cannot always tell them from
  what you typed. Put `--` before them.

## 0.2.2 (2026-12-28)

* **A named pipe that you open by its path no longer stops the viewer.** pathlamp took its own reading of the pipe for a
  change of the file, read it again and waited for another writer, and no key ended the viewer. This was so in all
  versions before. Now a pipe is read once, and `doc.reload` of it is an error (1003 `doc.unreadable`).

**A known fault that remains in 0.2.2:** a small markdown file can use up the memory with a table that has one very wide
cell, about 1.3 GB for 128 KB and 5 GB for 256 KB. It comes mended with 0.3. Until then, do not open markdown files you do
not trust without a memory limit (`ulimit -v`).

## 0.2.1 (2026-12-27, not on crates.io: 0.2.2 has all of it)

A security fix. All versions from 0.1.0 to 0.2.0 have the faults with git and with a project's settings files. If you
open files of projects that others wrote, update, above all if you use `git.status`, `git.diff`, `git.blame` or
`git.show` there. The mends were tried on Linux and macOS;
on Windows the one of git was tried with an unpacked folder.

* **Asking git about a file no longer runs a program that the project chose.** A project can name programs in a git
  configuration of its own: in the `.git` of a folder that was unpacked from an archive, in a submodule, or in a
  directory that has the files of a bare repository, which `git clone` brings along. When you asked pathlamp for
  `git.status`, `git.diff`, `git.blame` or `git.show` there, git ran such a program, with your rights. For the change
  marks it did so again each time a file of that repository was opened or reloaded later in the session. Opening
  files without having asked git ran nothing. Now pathlamp asks git first what the project's own configuration sets,
  and switches off all that is not known to be harmless; no hook is run and nothing is fetched. What you may notice:
  * A `filter` that only the project's configuration names does not run, so a diff may show a short pointer in the
    place of a large file, or the whole file as changed. What your own configuration names, such as Git LFS, runs as
    before.
  * A submodule is listed when it is at another commit, and no longer for changes inside it.
  * A directory that has the files of a bare repository but no `.git` is no repository; name it in `GIT_DIR` to look
    into it.
  * The git commands need git 2.26 or later, and 2.31 or later where a project sets something that must be switched
    off. With an older git, and when git does not answer what is configured, the command ends with an error
    (1000 `git.failed`) and git does no more.
  * A project can still make git wait, with a named pipe in the place of a file that git reads. Nothing is run then.
    Cancel the job.
* **A project's settings files can no longer use up the computer's memory or stop pathlamp.** pathlamp reads
  `.editorconfig`, `.gitignore`, `.ignore` and `.git/info/exclude` of a project without being asked. Each of them can
  be a link to a device without an end, a pipe, or very large, and pathlamp read whatever it was, to its end: it took
  memory until the system stopped it, or waited for ever, as soon as a file beside it was opened or the project was
  searched. This fault leaked nothing and ran nothing. Now such a file is read only when it is a regular file of at
  most 128 KiB, with a limit for several together (`docs/configuration.md`). One that is left out is named in the
  status line of the viewer, and on standard error elsewhere; so is one that is there and cannot be read, for want of
  permission or because another program keeps it to itself.
* **An `.editorconfig` with patterns made to be slow no longer stops pathlamp.** A small file could hold it for ever,
  take hundreds of megabytes or make it crash. pathlamp now matches the patterns itself, in a time that the size of
  the file bounds. Sections now hold that were passed over by mistake, such as `[src/*/x.rs]`, `[?/x]`, `[!a]` and
  `[part-{1..3}]`, and `[\]` is for no file instead of every file.
* **An ignore file with rules made to be costly no longer stops a search or takes the memory.** One file of 128 KiB
  could take many gigabytes, and one rule too many made all rules of its file count for nothing, without a word. Now
  the first 2,000 rules with a wildcard (`*`, `?`, `[` or `{`) of a file hold, and the first 4,000 that are in force
  in one directory. Rules without a wildcard hold in any number. A line that is longer than 4,096 bytes or opens more
  than 32 braces is no rule; many thousands of braces made pathlamp crash. When a part of a file is left out, pathlamp
  says so, as it does for a whole file.
* **A `tags` file can no longer stop pathlamp or take the memory.** A line without an end held it, a tag that named a
  huge file had that file read whole, and a name very many times on one line took minutes. Now a question reads at
  most 8 MiB of the `tags` file, source files of at most 8 MiB each (2 MiB to look for a pattern), and at most 32 MiB
  of them together. What is above gives no answer from `tags`, and is said to be left out; so is a `tags` file that is
  a pipe, a socket or a device, or may not be read. A sorted `tags` file may have any size, as before. One above 8 MiB
  that is not sorted never gave an answer, and now pathlamp says so.
* `sym.callers` and `sym.callees` answer soon in a file with very many calls. The time grew with the square of them.
* **A link to a named pipe no longer stops the viewer.** Following such a link in a document, Enter on a pipe in a
  directory list, the step to the next file of a directory and `doc.links` with `check=true` waited for ever, and a
  preview of a pipe never came. Now the answer is an error that says what it is
  (1003 `doc.unreadable`), for a socket and a device too, and nothing is opened. `doc.links` with `check=true` says
  `broken` of such a link, and the step to the next file of a directory passes over a pipe. A pipe whose path you type
  is read as before.
* A file that says it is empty and never ends, such as `/proc/self/pagemap`, is refused with an error.
* **A small markdown file can no longer take gigabytes of memory because of a table.** Short rows of a table are
  filled up with empty cells, and pathlamp now does that only as long as there are not very many of them for the
  size of the file. A file whose tables lack more than 500,000 cells together is shown as it is written, in one
  code block, so it has no headings, links or outline. The message line, or `pathlamp render` on standard error,
  says so. Cells that are there do not count, however large the table is, but some lines right after a table
  count as short rows of it if no empty line is between.
* **A markdown file with very deep nesting can no longer keep pathlamp busy without end.** At most 16 quotes and
  list levels are drawn inside each other. Deep indent counts too, two columns as one level, so a list that is
  indented by four columns or by tabs has at most 8 levels. What is nested deeper is shown as text with its marks;
  before, text more than 100 levels deep was left out.
* **A small CSV file can no longer take hundreds of megabytes or more.** One very wide row beside many short ones had
  every row filled up to that width. Now a row is drawn as far as it has cells.
* A code block at the very start of a file with a byte order mark no longer loses a space at the start of its
  lines.
* `fs.classify` answers for a named pipe, a socket and a device with an error that says what it is
  (1003 `fs.unreadable`). It waited for ever on a pipe.
* A configuration file of your own that is a pipe, a socket or a device is reported like other faults in the
  configuration, and is not opened. `/dev/null` is an empty one.
* The symbol index leaves out files over 8 MiB, as a project search does.
* Building pathlamp needs Rust 1.90. The documents said 1.88, with which the build failed.
