//! The list of panes in columns, laid out to the width it is drawn in: the
//! id and `(paired)`, the command, the directory and the title, under a
//! heading that names them.
//!
//! A command and a directory are whole where there is room. Where there is
//! not they are cut, no further than to [`COMMAND_LIMIT`] and
//! [`DIRECTORY_LIMIT`] unless the titles would have less than
//! [`TITLE_LEAST`] columns: then the directory gives way first, then the
//! command, to [`LEAST`] each. A command is cut at its end and a directory
//! at its beginning. A command that an interpreter runs keeps the
//! interpreter's name, the end of the script's path and then what fits of
//! the arguments, where the script is known: the first word after the
//! interpreter and the flags that take no value.
//!
//! Where that would show alike two commands that differ, or two panes, the
//! place where they part is shown. It is one place in the columns there
//! are: panes that part in several places, or by little in a long text, can
//! still look alike, and their ids tell them apart.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Arc, Mutex, PoisonError};

use pathlamp_layout::Glyphs;

use super::FIELDS;
use crate::prompt::finder::Candidate;
use crate::status::{ellipsis, text_width};

/// What a command and a directory are cut to before the titles give way.
const COMMAND_LIMIT: usize = 24;
const DIRECTORY_LIMIT: usize = 32;

/// What either is cut to at the least, for the titles.
const LEAST: usize = 16;

/// The columns the titles keep, where a pane has a longer one.
const TITLE_LEAST: usize = 12;

/// What the heading names the columns, in their order; the first is of the
/// id and the mark of the paired pane.
const HEADINGS: [&str; 4] = ["pane", "command", "directory", "title"];

/// What parts two columns.
const GAP: usize = 2;

/// The programs that run a script, whose path says what runs.
const INTERPRETERS: [&str; 6] = ["node", "nodejs", "bun", "deno", "ruby", "perl"];

/// The characters that matched of each field of a pane.
type Positions = [Vec<usize>; FIELDS];

/// The panes of one listing, each as its fields made safe, and their
/// columns as last laid out: what is typed changes the rows listed and not
/// the columns, which every pane counts in.
#[derive(Debug, Default)]
pub(crate) struct Listed {
    panes: Vec<[String; FIELDS]>,
    last: Mutex<Option<(usize, Glyphs, Arc<Columns>)>>,
}

/// The columns on a row of some width: the command and the directory of
/// every pane as they are shown, and how wide the columns are.
#[derive(Debug)]
struct Columns {
    cut: Vec<[Shown; 2]>,
    widths: Widths,
}

/// What the list of panes is drawn from: the panes and the rows listed,
/// each a pane and what matched of it.
#[derive(Debug, Default)]
pub(crate) struct Table {
    listed: Arc<Listed>,
    rows: Vec<(usize, Positions)>,
}

/// The columns `text` takes in the list, which draws one character after
/// the other.
pub(crate) fn cells(text: &str) -> usize {
    text.chars().map(cell).sum()
}

fn cell(c: char) -> usize {
    text_width(c.encode_utf8(&mut [0; 4]))
}

/// The ranges of a field's characters that are shown, in their order; an
/// ellipsis stands where characters are left out.
type Kept = Vec<Range<usize>>;

/// A field as it is shown: its text, and the character of the whole field
/// that each character of the text is, the ellipses none.
#[derive(Debug)]
struct Shown {
    text: String,
    from: Vec<Option<usize>>,
}

impl Shown {
    fn new(whole: &[char], kept: &Kept, dots: &str) -> Shown {
        let mut shown = Shown {
            text: String::new(),
            from: Vec::new(),
        };
        let mut at = 0;
        let end = whole.len()..whole.len();
        for range in kept.iter().chain(std::iter::once(&end)) {
            if range.start > at {
                shown.text.push_str(dots);
                shown.from.extend(dots.chars().map(|_| None));
            }
            let from = range.start.max(at);
            for (index, &c) in whole.iter().enumerate().take(range.end).skip(from) {
                shown.text.push(c);
                shown.from.push(Some(index));
            }
            at = at.max(range.end);
        }
        shown
    }

    fn whole(text: &str) -> Shown {
        let chars: Vec<char> = text.chars().collect();
        Shown::new(&chars, &all(chars.len()), "")
    }
}

/// All of a field of `len` characters.
fn all(len: usize) -> Kept {
    std::iter::once(0..len).collect()
}

/// Where the longest head of `whole` from `start` on that fits `room` ends.
fn head(whole: &[char], start: usize, room: usize) -> usize {
    let mut used = 0;
    let fits = whole[start..].iter().take_while(|&&c| {
        used += cell(c);
        used <= room
    });
    start + fits.count()
}

/// Where the longest tail of `whole` that fits `room` begins; not with a
/// mark cut from its base.
fn tail(whole: &[char], room: usize) -> usize {
    let mut used = 0;
    let fits = whole.iter().rev().take_while(|&&c| {
        used += cell(c);
        used <= room
    });
    let mut start = whole.len() - fits.count();
    while whole.get(start).is_some_and(|&c| cell(c) == 0) {
        start += 1;
    }
    start
}

/// Where the file name of the program that `command` begins with starts,
/// and where its first word ends.
fn program(command: &[char]) -> Range<usize> {
    let end = command
        .iter()
        .position(|&c| c == ' ')
        .unwrap_or(command.len());
    let name = command[..end]
        .iter()
        .rposition(|&c| c == '/')
        .map_or(0, |at| at + 1);
    name..end
}

/// The name of the program that `command` runs, with the blank after it,
/// when it is one that runs a script.
fn interpreter(command: &[char]) -> Option<Range<usize>> {
    let name = program(command);
    let word: String = command[name.clone()].iter().collect();
    let runs = INTERPRETERS.contains(&word.as_str()) || word.starts_with("python");
    (runs && name.end < command.len()).then_some(name.start..name.end + 1)
}

/// Whether `option` of the interpreter `name` is known to take no word
/// after it, so that the script is not that word.
fn stands_alone(name: &str, option: &str) -> bool {
    if option.starts_with("--") && option.contains('=') {
        return true;
    }
    if name.starts_with("python") {
        return ["-u", "-B", "-E", "-I", "-O", "-OO", "-s", "-S"].contains(&option);
    }
    ["--no-warnings", "--no-deprecation", "--enable-source-maps"].contains(&option)
}

/// The path of the script that the interpreter at `program` runs: the first
/// word after it that is no option. None where that is not certain: after
/// an option that may take a value, as `-m`, `-c` and `-e` do, or where the
/// path may hold a blank.
fn script(command: &[char], program: &Range<usize>) -> Option<Range<usize>> {
    let text = |range: Range<usize>| -> String { command[range].iter().collect() };
    let name = text(program.start..program.end - 1);
    let mut words = Vec::new();
    let mut start = program.end;
    for word in command[program.end..].split(|&c| c == ' ') {
        words.push(start..start + word.len());
        start += word.len() + 1;
    }
    let mut words = words.into_iter().filter(|word| !word.is_empty()).peekable();
    while let Some(word) = words.next() {
        let said = text(word.clone());
        if said.starts_with('-') {
            if !stands_alone(&name, &said) {
                return None;
            }
        } else if !(said == "run" && (name == "bun" || name == "deno")) {
            // A path with no suffix, and a path after it: one path, maybe,
            // with a blank in it.
            let file = said.rsplit('/').next().unwrap_or(&said);
            let goes_on = words.peek().is_some_and(|next| {
                let next = text(next.clone());
                !next.starts_with('-') && next.contains('/')
            });
            return (file.contains('.') || !goes_on).then_some(word);
        }
    }
    None
}

/// What is kept of a script's command in `room` columns: the interpreter's
/// name, the script's path or its end, and what fits of the arguments.
fn cut_script(command: &[char], room: usize, dots: usize) -> Option<Kept> {
    let program = interpreter(command)?;
    let script = script(command, &program)?;
    let taken = |range: Range<usize>| -> usize { command[range].iter().map(|&c| cell(c)).sum() };
    let lead = if program.start > 0 { dots } else { 0 };
    let before = if script.start > program.end { dots } else { 0 };
    let after = if script.end < command.len() { dots } else { 0 };
    let room = room.checked_sub(lead + taken(program.clone()))?;
    let path = taken(script.clone());
    let kept = if path + before + taken(script.end..command.len()) <= room {
        script.start..command.len()
    } else if let Some(more) = room.checked_sub(before + path + after) {
        script.start..head(command, script.end, more)
    } else {
        let left = room.checked_sub(dots + after).filter(|&left| left > 0)?;
        tail(&command[..script.end], left).max(script.start)..script.end
    };
    Some(vec![program, kept])
}

/// What is kept of a command in `room` columns.
fn cut_command(command: &[char], room: usize, dots: usize) -> Kept {
    if head(command, 0, room) == command.len() {
        return all(command.len());
    }
    cut_script(command, room, dots)
        .unwrap_or_else(|| all(head(command, 0, room.saturating_sub(dots))))
}

/// What is kept of a directory in `room` columns.
fn cut_directory(directory: &[char], room: usize, dots: usize) -> Kept {
    if head(directory, 0, room) == directory.len() {
        return all(directory.len());
    }
    let start = tail(directory, room.saturating_sub(dots));
    std::iter::once(start..directory.len()).collect()
}

/// Where to begin showing `whole` so that its character `at` is seen within
/// `room` columns: at the part it is in, after a `/` or a blank, else some
/// way before it.
fn before(whole: &[char], at: usize, room: usize) -> usize {
    let at = at.min(whole.len().saturating_sub(1));
    let part = whole[..at]
        .iter()
        .rposition(|&c| c == '/' || c == ' ')
        .map_or(0, |found| found + 1);
    if head(whole, part, room) > at {
        part
    } else {
        at.saturating_sub(room / 2)
    }
}

/// What is kept of the command or the directory `whole`, the field
/// `field`, to show its character `at` in `room` columns: a command keeps
/// the name of its program, or the head of a long one, and a directory its
/// end.
fn cut_apart(whole: &[char], field: usize, at: usize, room: usize, dots: usize) -> Kept {
    if field == COMMAND {
        let name = program(whole);
        let lead = if name.start > 0 { dots } else { 0 };
        // Besides the program: an ellipsis before and after the place.
        let room = room.saturating_sub(lead + 2 * dots);
        let blank = (name.end + 1).min(whole.len());
        let kept = if head(whole, name.start, room.saturating_sub(1)) >= blank {
            name.start..blank
        } else {
            name.start..head(whole, name.start, room / 2)
        };
        let taken: usize = whole[kept.clone()].iter().map(|&c| cell(c)).sum();
        let left = room.saturating_sub(taken);
        let start = before(whole, at, left).max(kept.end);
        vec![kept, start..head(whole, start, left)]
    } else {
        let room = room.saturating_sub(2 * dots);
        let end = room / 3;
        let left = room - end;
        let start = before(whole, at, left);
        let to = head(whole, start, left);
        vec![start..to, tail(whole, end).max(to)..whole.len()]
    }
}

/// The fields that are cut, by their place among [`FIELDS`].
const COMMAND: usize = 2;
const DIRECTORY: usize = 3;

/// How wide the columns before the title are.
#[derive(Clone, Copy, Debug)]
struct Widths([usize; 3]);

impl Widths {
    /// The blanks after a field of `column` that takes `taken` columns.
    fn after(&self, column: usize, taken: usize) -> usize {
        self.0[column].saturating_sub(taken) + GAP
    }
}

/// What the column of the id takes: the id, and `(paired)` after it.
fn id_cells(fields: &[String; FIELDS]) -> usize {
    let mark = &fields[1];
    cells(&fields[0]) + if mark.is_empty() { 0 } else { 1 + cells(mark) }
}

/// For each of `group`, the most characters that its whole field shares
/// with one that differs: the place where it parts from all of them. The
/// nearest of a sorted list share the most.
fn partings(group: &mut [(usize, &[char])]) -> Vec<(usize, usize)> {
    group.sort_by(|a, b| a.1.cmp(b.1));
    let same: Vec<&[(usize, &[char])]> = group.chunk_by(|a, b| a.1 == b.1).collect();
    let shared = |a: &[char], b: &[char]| a.iter().zip(b).take_while(|(a, b)| a == b).count();
    let mut partings = Vec::new();
    for (at, run) in same.iter().enumerate() {
        let near = [at.checked_sub(1), Some(at + 1)];
        let most = near
            .into_iter()
            .flatten()
            .filter_map(|other| same.get(other))
            .map(|other| shared(run[0].1, other[0].1))
            .max();
        if let Some(most) = most {
            partings.extend(run.iter().map(|&(pane, _)| (pane, most)));
        }
    }
    partings
}

impl Listed {
    pub(super) fn new(panes: Vec<[String; FIELDS]>) -> Listed {
        Listed {
            panes,
            last: Mutex::default(),
        }
    }

    /// The columns for the command and the directory on a row `width`
    /// columns wide.
    fn limits(&self, width: usize) -> [usize; 2] {
        let widest = |column: usize, of: fn(&[String; FIELDS]) -> usize| {
            let panes = self.panes.iter().map(of);
            panes.fold(cells(HEADINGS[column]), usize::max)
        };
        let id = widest(0, id_cells);
        let command = widest(1, |fields| cells(&fields[COMMAND]));
        let directory = widest(2, |fields| cells(&fields[DIRECTORY]));
        let titles = self.panes.iter().map(|fields| cells(&fields[4])).max();
        let title = match titles.unwrap_or(0) {
            0 => 0,
            longest => longest.max(cells(HEADINGS[3])).min(TITLE_LEAST),
        };
        // A blank at either side of the row.
        let room = width.saturating_sub(2 + id + 3 * GAP + title);
        if command + directory <= room {
            return [command, directory];
        }
        let least = [command.min(COMMAND_LIMIT), directory.min(DIRECTORY_LIMIT)];
        if let Some(more) = room.checked_sub(least[0] + least[1]) {
            // Half each, and what one does not need to the other.
            let wanted = [command - least[0], directory - least[1]];
            let first = wanted[0].min((more / 2).max(more.saturating_sub(wanted[1])));
            return [least[0] + first, least[1] + wanted[1].min(more - first)];
        }
        let directory = room
            .saturating_sub(least[0])
            .clamp(least[1].min(LEAST), least[1]);
        let command = room
            .saturating_sub(directory)
            .clamp(least[0].min(LEAST), least[0]);
        [command, directory]
    }

    /// The command and the directory of every pane as they are shown within
    /// `limits`.
    fn cut(&self, limits: [usize; 2], dots: &str) -> Vec<[Shown; 2]> {
        let marks = cells(dots);
        let wholes: Vec<[Vec<char>; 2]> = self
            .panes
            .iter()
            .map(|fields| [COMMAND, DIRECTORY].map(|at| fields[at].chars().collect()))
            .collect();
        let mut shown: Vec<[Shown; 2]> = wholes
            .iter()
            .map(|[command, directory]| {
                [
                    Shown::new(command, &cut_command(command, limits[0], marks), dots),
                    Shown::new(directory, &cut_directory(directory, limits[1], marks), dots),
                ]
            })
            .collect();
        let mut alike: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (pane, [command, directory]) in shown.iter().enumerate() {
            let as_shown = (command.text.as_str(), directory.text.as_str());
            alike.entry(as_shown).or_default().push(pane);
        }
        // Commands shown alike, in whatever directory, and directories
        // of panes shown alike.
        let mut commands: HashMap<&str, Vec<usize>> = HashMap::new();
        for (pane, [command, _]) in shown.iter().enumerate() {
            commands.entry(&command.text).or_default().push(pane);
        }
        let groups = commands
            .values()
            .map(|panes| (0, COMMAND, panes))
            .chain(alike.values().map(|panes| (1, DIRECTORY, panes)));
        let mut again = Vec::new();
        for (column, field, panes) in groups.filter(|(.., panes)| panes.len() > 1) {
            let mut group: Vec<(usize, &[char])> = panes
                .iter()
                .map(|&pane| (pane, wholes[pane][column].as_slice()))
                .collect();
            for (pane, at) in partings(&mut group) {
                if shown[pane][column].from.contains(&None) {
                    let whole = &wholes[pane][column];
                    let kept = cut_apart(whole, field, at, limits[column], marks);
                    again.push((pane, column, Shown::new(whole, &kept, dots)));
                }
            }
        }
        for (pane, column, apart) in again {
            shown[pane][column] = apart;
        }
        shown
    }

    /// The columns on a row `width` columns wide, laid out once for it.
    fn columns(&self, width: usize, glyphs: Glyphs) -> Arc<Columns> {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((for_width, for_glyphs, columns)) = last.as_ref()
            && (*for_width, *for_glyphs) == (width, glyphs)
        {
            return Arc::clone(columns);
        }
        let cut = self.cut(self.limits(width), ellipsis(glyphs));
        let mut widths = Widths([0, 1, 2].map(|column| cells(HEADINGS[column])));
        for (fields, [command, directory]) in self.panes.iter().zip(&cut) {
            let taken = [
                id_cells(fields),
                cells(&command.text),
                cells(&directory.text),
            ];
            for (width, taken) in widths.0.iter_mut().zip(taken) {
                *width = (*width).max(taken);
            }
        }
        let columns = Arc::new(Columns { cut, widths });
        *last = Some((width, glyphs, Arc::clone(&columns)));
        columns
    }
}

impl Table {
    pub(super) fn new(listed: Arc<Listed>, rows: Vec<(usize, Positions)>) -> Table {
        Table { listed, rows }
    }

    /// The heading on a screen `width` columns wide.
    pub(crate) fn heading(&self, width: usize, glyphs: Glyphs) -> String {
        let widths = self.listed.columns(width, glyphs).widths;
        let mut heading = String::new();
        for (column, name) in HEADINGS[..3].iter().enumerate() {
            heading.push_str(name);
            heading.push_str(&" ".repeat(widths.after(column, cells(name))));
        }
        heading.push_str(HEADINGS[3]);
        heading
    }

    /// The row `at` of those listed, on a screen `width` columns wide.
    pub(crate) fn row(&self, at: usize, width: usize, glyphs: Glyphs) -> Candidate {
        let Some((pane, positions)) = self.rows.get(at) else {
            return Candidate::default();
        };
        let columns = self.listed.columns(width, glyphs);
        let widths = columns.widths;
        let fields = &self.listed.panes[*pane];
        let [id, mark, .., title] = fields;
        let [command, directory] = &columns.cut[*pane];
        let mut row = Candidate::default();
        let mut add = |shown: &Shown, matched: &[usize]| {
            let before = row.text.chars().count();
            row.text.push_str(&shown.text);
            let marked = shown.from.iter().enumerate().filter_map(|(at, from)| {
                from.is_some_and(|from| matched.contains(&from))
                    .then_some(before + at)
            });
            row.positions.extend(marked);
        };
        let blanks = |count: usize| Shown::whole(&" ".repeat(count));
        add(&Shown::whole(id), &positions[0]);
        if !mark.is_empty() {
            add(&blanks(1), &[]);
            add(&Shown::whole(mark), &positions[1]);
        }
        add(&blanks(widths.after(0, id_cells(fields))), &[]);
        add(command, &positions[COMMAND]);
        add(&blanks(widths.after(1, cells(&command.text))), &[]);
        add(directory, &positions[DIRECTORY]);
        add(&blanks(widths.after(2, cells(&directory.text))), &[]);
        add(&Shown::whole(title), &positions[4]);
        // Blanks at the end would have a row cut that shows all it has.
        row.text.truncate(row.text.trim_end().len());
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(command: &str, directory: &str) -> [String; FIELDS] {
        ["%1", "", command, directory, "title"].map(str::to_owned)
    }

    /// The command and the directory of each pane, cut within `limits`.
    fn cut(panes: &[(&str, &str)], limits: [usize; 2]) -> Vec<[String; 2]> {
        let panes = panes.iter().map(|(c, d)| fields(c, d)).collect();
        let shown = Listed::new(panes).cut(limits, "…");
        shown
            .into_iter()
            .map(|cut| cut.map(|shown| shown.text))
            .collect()
    }

    #[test]
    fn a_row_marks_what_matched_where_it_is_shown() {
        let mut pane = fields("claude", "/srv/a");
        pane[1] = "(paired)".to_owned();
        let positions = [vec![8], vec![1], vec![0, 1], vec![5], vec![0]];
        let listed = Arc::new(Listed::new(vec![pane]));
        let table = Table::new(listed, vec![(0, positions)]);
        let heading = table.heading(80, Glyphs::Unicode);
        assert_eq!(heading, "pane         command  directory  title");
        let row = table.row(0, 80, Glyphs::Unicode);
        assert_eq!(row.text, "%1 (paired)  claude   /srv/a     title");
        assert_eq!(row.positions, [4, 13, 14, 27, 33]);
    }

    #[test]
    fn a_command_loses_its_end_and_a_directory_its_beginning() {
        let command = format!("claude {}", "x".repeat(60));
        let directory = format!("/{}/end", "日".repeat(40));
        assert_eq!(
            cut(&[(&command, &directory)], [24, 32]),
            [[
                format!("claude {}…", "x".repeat(16)),
                format!("…{}/end", "日".repeat(13)),
            ]]
        );
    }

    #[test]
    fn a_script_keeps_the_end_of_its_path() {
        for (command, shown) in [
            (
                "node /usr/lib/node_modules/codex/bin/codex.js",
                "node …bin/codex.js",
            ),
            (
                "/usr/bin/python3 /opt/tools/agent/main.py",
                "…python3 …/main.py",
            ),
            ("vim /usr/lib/node_modules/codex", "vim /usr/lib/node…"),
        ] {
            assert_eq!(cut(&[(command, "/a")], [18, 32])[0][0], shown, "{command}");
        }
    }

    #[test]
    fn commands_that_differ_show_where_they_part() {
        let command = |name: &str| format!("cargo test -p tui --test pane_{name} -- --nocapture");
        let [a, b] = [command("finder"), command("filter")];
        let shown = cut(&[(&a, "/a"), (&b, "/a")], [24, 32]);
        assert_eq!(shown[0][0], "cargo …pane_finder -- -…");
        assert_eq!(shown[1][0], "cargo …pane_filter -- -…");
    }

    /// The command of one pane, cut within `limit`.
    fn command(command: &str, limit: usize) -> String {
        cut(&[(command, "/a")], [limit, 32])[0][0].clone()
    }

    #[test]
    fn a_script_is_cut_at_its_own_end_and_its_arguments_after_it() {
        let agent =
            "node /usr/lib/node_modules/@anthropic-ai/claude-code/cli.js --some-long-option";
        let other = "python3 /tmp/evil.py /usr/local/bin/claude";
        for (whole, limit, shown) in [
            (agent, 16, "node …de/cli.js…"),
            (agent, 24, "node …laude-code/cli.js…"),
            (agent, 200, agent),
            (other, 16, "python3 …vil.py…"),
            (other, 24, "python3 /tmp/evil.py /u…"),
            (other, 200, other),
            // A flag that takes no value is passed over.
            (
                "python3 -u /opt/tools/agent/main.py",
                24,
                "python3 …s/agent/main.py",
            ),
        ] {
            assert_eq!(command(whole, limit), shown, "{whole} in {limit}");
        }
    }

    #[test]
    fn a_command_whose_script_is_not_known_is_cut_at_its_end() {
        for whole in [
            "python3 -m http.server --directory /srv/www/site",
            "python3 -c print(open('/srv/www/site/a').read())",
            "node -e require('/usr/local/lib/claude/cli.js')",
            "node --require /opt/hooks/trace.js /srv/app/main.js",
            "node /opt/My Tools/agent/main.js --verbose",
        ] {
            let head: String = whole.chars().take(23).collect();
            assert_eq!(command(whole, 24), format!("{head}…"), "{whole}");
        }
    }

    #[test]
    fn commands_shown_where_they_part_keep_their_program() {
        for program in [
            "claude",
            "/opt/bin/claude",
            "a-program-with-a-very-long-name",
        ] {
            let run =
                |model: &str| format!("{program} --dangerously-skip-permissions --model {model}");
            let shown = cut(&[(&run("opus"), "/a"), (&run("haiku"), "/a")], [16, 32]);
            let name = program.rsplit('/').next().unwrap_or(program);
            let head: String = name.chars().take(5).collect();
            for (pane, model) in shown.iter().zip(["opus", "haik"]) {
                let command = pane[0].trim_start_matches('…');
                assert!(command.starts_with(&head), "{shown:?}");
                assert!(command.contains(model), "{shown:?}");
                assert!(cells(&pane[0]) <= 16, "{shown:?}");
            }
        }
    }

    #[test]
    fn commands_alike_are_told_apart_in_directories_that_differ() {
        let codex = "node /usr/lib/node_modules/@openai/codex/dist/cli.js";
        let claude = "node /usr/lib/node_modules/@anthropic-ai/claude-code/dist/cli.js";
        let shown = cut(&[(codex, "/a"), (claude, "/b")], [16, 32]);
        assert_ne!(shown[0][0], shown[1][0]);
    }

    #[test]
    fn a_field_is_measured_as_it_is_drawn() {
        let family = "👨\u{200d}👩\u{200d}👧".repeat(12);
        let shown = cut(&[("sh", &family)], [24, 32]);
        assert!(cells(&shown[0][1]) <= 32, "{shown:?}");
    }
}
