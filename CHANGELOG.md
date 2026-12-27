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
* A code block at the very start of a file with a byte order mark no longer loses a space at the start of its
  lines.
* `fs.classify` answers for a named pipe, a socket and a device with an error that says what it is
  (1003 `fs.unreadable`). It waited for ever on a pipe.
