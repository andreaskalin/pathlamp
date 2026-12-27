#![allow(dead_code)]

pub mod marks;

use pathlamp_draw::{Glyphs, NotDrawn, Role, Run, TextDrawing, mermaid_text};
use pathlamp_text::{WidthOptions, grapheme_width, graphemes, is_unsafe, width_of};

pub const FLOWCHART: &str = "\
flowchart LR
    w[Write] --> c{Check}
    c -->|good| s([Ship])
    c -->|bad| f[Fix]
    subgraph later [Later]
        r[Rest]
    end
";

pub const SEQUENCE: &str = "\
sequenceDiagram
    participant r as Reader
    participant v as Viewer
    participant d as Disk
    r->>v: open
    v->>d: read
    d-->>v: bytes
    v-->>r: page
";

pub const CLASS: &str = "\
classDiagram
    class Shape {
        +int sides
        +area() int
    }
    class Square {
        -int length
    }
    Shape <|-- Square : extends
";

pub const STATE: &str = "\
stateDiagram-v2
    [*] --> Idle
    Idle --> Busy : begin
    Busy --> Idle : finish
    state Busy {
        [*] --> Load
        Load --> Show
    }
";

pub const ER: &str = "\
erDiagram
    AUTHOR ||--o{ BOOK : writes
    AUTHOR {
        int number PK
        string name
    }
    BOOK {
        string title
    }
";

pub const GANTT: &str = "\
gantt
    title Garden
    dateFormat YYYY-MM-DD
    section Spring
    Dig   :done, g1, 2026-03-02, 4d
    Sow   :active, g2, after g1, 6d
    section Summer
    Water :g3, after g2, 9d
    Pick  :crit, g4, after g3, 3d
";

/// The six types that are drawn, by name.
pub const DIAGRAMS: [(&str, &str); 6] = [
    ("flowchart", FLOWCHART),
    ("sequence", SEQUENCE),
    ("class", CLASS),
    ("state", STATE),
    ("er", ER),
    ("gantt", GANTT),
];

/// The width of `text` in cells.
pub fn cells(text: &str) -> usize {
    width_of(text, WidthOptions::default())
}

pub fn row_text(row: &[Run]) -> String {
    row.iter().map(|run| run.text.as_str()).collect()
}

/// The rows as text, without the spaces at their ends.
pub fn texts(drawing: &TextDrawing) -> Vec<String> {
    drawing
        .rows
        .iter()
        .map(|row| row_text(row).trim_end().to_owned())
        .collect()
}

pub fn drawn(source: &str, width: usize, glyphs: Glyphs) -> TextDrawing {
    mermaid_text(source, width, glyphs)
        .unwrap_or_else(|why| panic!("not drawn at {width}: {why:?}\n{source}"))
}

/// What holds of every answer, whatever the source. An error says what
/// does not.
pub fn check(
    source: &str,
    width: usize,
    glyphs: Glyphs,
) -> Result<Result<TextDrawing, NotDrawn>, String> {
    let answer = mermaid_text(source, width, glyphs);
    match &answer {
        Ok(drawing) => check_drawing(drawing, width)?,
        Err(NotDrawn::TooNarrow { needs }) => {
            if *needs <= width {
                return Err(format!("needs {needs}, but {width} was too narrow"));
            }
            match mermaid_text(source, *needs, glyphs) {
                Ok(drawing) => check_drawing(&drawing, *needs)?,
                Err(why) => return Err(format!("{why:?} at the width {needs} it needs")),
            }
        }
        Err(_) => {}
    }
    Ok(answer)
}

fn check_drawing(drawing: &TextDrawing, width: usize) -> Result<(), String> {
    let widest = drawing.rows.iter().map(|row| cells(&row_text(row))).max();
    if widest != Some(drawing.width) {
        return Err(format!(
            "the widest row is {widest:?}, not {}",
            drawing.width
        ));
    }
    if drawing.width > width {
        return Err(format!("{} cells wide in {width}", drawing.width));
    }
    for run in drawing.rows.iter().flatten() {
        if let Some(c) = run.text.chars().find(|&c| is_unsafe(c)) {
            return Err(format!("{c:?} in {run:?}"));
        }
        if run.role == Role::Blank && run.text.chars().any(|c| c != ' ') {
            return Err(format!("not blank: {run:?}"));
        }
    }
    Ok(())
}

/// A part of a drawing: its row, its first column and the one after its
/// last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub row: usize,
    pub start: usize,
    pub end: usize,
}

impl Place {
    pub fn middle(self) -> usize {
        usize::midpoint(self.start, self.end - 1)
    }
}

/// The outline round a label: the first cell of it on each side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Outline {
    pub top: usize,
    pub bottom: usize,
    pub left: usize,
    pub right: usize,
}

/// A drawing as a grid of cells. The second cell of a wide character
/// holds an empty text.
pub struct Grid {
    rows: Vec<Vec<(String, Role)>>,
}

impl Grid {
    pub fn new(drawing: &TextDrawing) -> Self {
        let row = |row: &Vec<Run>| {
            let mut out = Vec::new();
            for run in row {
                for grapheme in graphemes(&run.text) {
                    let width = grapheme_width(grapheme, WidthOptions::default());
                    if width > 0 {
                        out.push((grapheme.to_owned(), run.role));
                    }
                    if width > 1 {
                        out.push((String::new(), run.role));
                    }
                }
            }
            out.resize(drawing.width, (" ".to_owned(), Role::Blank));
            out
        };
        Self {
            rows: drawing.rows.iter().map(row).collect(),
        }
    }

    pub fn of(source: &str, width: usize) -> Self {
        Self::new(&drawn(source, width, Glyphs::Unicode))
    }

    pub fn role(&self, row: usize, column: usize) -> Role {
        self.rows[row][column].1
    }

    /// Every place `word` is written, from the top.
    pub fn places(&self, word: &str) -> Vec<Place> {
        let mut out = Vec::new();
        for (row, line) in self.rows.iter().enumerate() {
            for start in 0..line.len() {
                let rest: String = line[start..].iter().map(|(t, _)| t.as_str()).collect();
                if !line[start].0.is_empty() && rest.starts_with(word) {
                    let end = start + cells(word);
                    out.push(Place { row, start, end });
                }
            }
        }
        out
    }

    /// The first place `word` is written, which must be there.
    pub fn place(&self, word: &str) -> Place {
        *self
            .places(word)
            .first()
            .unwrap_or_else(|| panic!("no {word:?} in\n{self}"))
    }

    pub fn has(&self, word: &str) -> bool {
        !self.places(word).is_empty()
    }

    pub fn count(&self, role: Role) -> usize {
        self.rows
            .iter()
            .flatten()
            .filter(|cell| cell.1 == role)
            .count()
    }

    /// The outline round the text at `place`, whatever its role is.
    pub fn outline(&self, place: Place) -> Outline {
        let solid = |row: usize, column: usize| {
            !matches!(self.role(row, column), Role::Blank | Role::Label)
        };
        let none = || panic!("no outline round {place:?} in\n{self}");
        let (row, column) = (place.row, place.start);
        Outline {
            top: (0..row)
                .rev()
                .find(|&r| solid(r, column))
                .unwrap_or_else(none),
            bottom: (row + 1..self.rows.len())
                .find(|&r| solid(r, column))
                .unwrap_or_else(none),
            left: (0..column)
                .rev()
                .find(|&c| solid(row, c))
                .unwrap_or_else(none),
            right: (place.end..self.rows[row].len())
                .find(|&c| solid(row, c))
                .unwrap_or_else(none),
        }
    }

    /// Whether a line runs from the node named `from` to the one named
    /// `to`. The label of an edge may stand in the line.
    pub fn joined(&self, from: &str, to: &str) -> bool {
        let from = self.outline(self.place(from));
        let to = self.outline(self.place(to));
        let touches = |o: Outline, row: usize, column: usize| {
            let near = (o.top..=o.bottom + 2).contains(&(row + 1))
                && (o.left..=o.right + 2).contains(&(column + 1));
            let inside =
                (o.top + 1..o.bottom).contains(&row) && (o.left + 1..o.right).contains(&column);
            near && !inside
        };
        let mut seen = vec![vec![false; self.rows.first().map_or(0, Vec::len)]; self.rows.len()];
        let mut queue = Vec::new();
        for (r, line) in self.rows.iter().enumerate() {
            for (c, cell) in line.iter().enumerate() {
                if cell.1 == Role::Edge && touches(from, r, c) {
                    seen[r][c] = true;
                    queue.push((r, c));
                }
            }
        }
        while let Some((r, c)) = queue.pop() {
            if self.role(r, c) == Role::Edge && touches(to, r, c) {
                return true;
            }
            for (r, c) in self.around(r, c) {
                let line = matches!(self.role(r, c), Role::Edge | Role::Label);
                if line && !seen[r][c] {
                    seen[r][c] = true;
                    queue.push((r, c));
                }
            }
        }
        false
    }

    /// The cell at `row` and `column` and those beside it, corners too.
    fn around(&self, row: usize, column: usize) -> impl Iterator<Item = (usize, usize)> {
        let rows = row.saturating_sub(1)..(row + 2).min(self.rows.len());
        let columns = column.saturating_sub(1)..(column + 2).min(self.rows[row].len());
        rows.flat_map(move |r| columns.clone().map(move |c| (r, c)))
    }

    /// Whether a group's frame stands on all four sides of the text at
    /// `place`.
    pub fn is_in_group(&self, place: Place) -> bool {
        let group = |row: usize, column: usize| self.role(row, column) == Role::Group;
        // The frame's title may leave a gap in it: any cell over the text.
        let across = |row: usize| (place.start..place.end).any(|c| group(row, c));
        (0..place.row).any(across)
            && (place.row + 1..self.rows.len()).any(across)
            && (0..place.start).any(|c| group(place.row, c))
            && (place.end..self.rows[place.row].len()).any(|c| group(place.row, c))
    }

    /// The columns of `row` that have `role`.
    pub fn columns(&self, row: usize, role: Role) -> Vec<usize> {
        self.rows.get(row).map_or_else(Vec::new, |line| {
            (0..line.len()).filter(|&c| line[c].1 == role).collect()
        })
    }
}

impl std::fmt::Display for Grid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for line in &self.rows {
            for (text, _) in line {
                f.write_str(text)?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}
