# Changelog

What a user notices in each version of pathlamp, newest first.

## 0.2.1 (not published yet)

A security fix. If you open files of repositories that others wrote, update.

* **A project can no longer make pathlamp use up the computer's memory.** pathlamp reads `.editorconfig`,
  `.gitignore`, `.ignore` and `.git/info/exclude` of a project without being asked. In a repository each of
  them can be a link to something else, or very large, and pathlamp read whatever it was, to its end. A link
  to a device without an end made it take memory until the system stopped it, as soon as a file beside it was
  opened or the project was searched. Nothing was leaked and nothing was run. Now such a file is read only when
  it is a regular file of at most 1 MiB; anything else counts as not there.
* **A small markdown file can no longer take gigabytes of memory because of a table.** The empty cells that a
  table's short rows lack are drawn only as long as there are not very many of them for the size of the file.
  If the tables of a file lack more than 500,000 cells together, the table that goes past that is shown as it
  is written, and the message line, or `pathlamp render` on standard error, says so. A table with all its cells
  is shown as before, however large it is.
* **A markdown file with very deep nesting can no longer keep pathlamp busy without end**, and its text is no
  longer left out. At most 16 quotes and list levels are drawn inside each other on a line; the marks of further
  ones are shown as text.
* `fs.classify` answers for a named pipe, a socket and a device with an error that says what it is
  (1003 `fs.unreadable`). It waited for ever on a pipe.
