//! The marks at the end of a line and in the place of a node, and small
//! diagrams that have them.

use pathlamp_draw::{Role, TextDrawing};

/// A mark as the library draws it, as we draw it, and in ASCII, where a
/// filled diamond at the end of a line is not the one that is a node.
pub const MARKS: [(char, char, &str); 10] = [
    ('▴', '▲', "^"),
    ('▸', '▶', ">"),
    ('▾', '▼', "v"),
    ('◂', '◀', "<"),
    ('▵', '△', "^"),
    ('▹', '▷', ">"),
    ('▿', '▽', "v"),
    ('◃', '◁', "<"),
    ('⬥', '◆', "#?"),
    ('⬦', '◇', "o"),
];

pub fn is_small(c: char) -> bool {
    MARKS.iter().any(|mark| mark.0 == c)
}

/// The marks of a drawing, small and large, with their roles, from the
/// top left. The labels of the diagram must have none.
pub fn marks(drawing: &TextDrawing) -> Vec<(char, Role)> {
    let runs = drawing.rows.iter().flatten();
    runs.flat_map(|run| run.text.chars().map(|c| (c, run.role)))
        .filter(|(c, _)| MARKS.iter().any(|mark| mark.0 == *c || mark.1 == *c))
        .collect()
}

/// Between them every mark there is, in every type that is drawn. No
/// label has one.
pub const MARKED: [(&str, &str); 19] = [
    ("down", "flowchart TD\n  a[A] --> b[B]\n"),
    ("right", "flowchart LR\n  a[A] --> b[B]\n"),
    ("up", "flowchart BT\n  a[A] --> b[B]\n"),
    ("left", "flowchart RL\n  a[A] --> b[B]\n"),
    (
        "messages",
        "sequenceDiagram\n  A->>B: hi\n  B-->>A: yo\n  A->>A: me\n  A-xB: no\n  A<<->>B: both\n",
    ),
    (
        "relations down",
        "classDiagram\n  direction TB\n  A <|-- B\n  A *-- C\n  A o-- D\n  A <|.. E\n",
    ),
    (
        "relations right",
        "classDiagram\n  direction LR\n  A <|-- B\n  A *-- C\n  A o-- D\n  A <|.. E\n",
    ),
    ("inherits up", "classDiagram\n  direction TB\n  A <|-- B\n"),
    (
        "inherits left",
        "classDiagram\n  direction LR\n  A <|-- B\n",
    ),
    (
        "inherits down",
        "classDiagram\n  direction BT\n  A <|-- B\n",
    ),
    (
        "inherits right",
        "classDiagram\n  direction RL\n  A <|-- B\n",
    ),
    (
        "choice",
        "stateDiagram-v2\n  state pick <<choice>>\n  [*] --> pick\n  pick --> A\n  pick --> B\n  A --> [*]\n",
    ),
    (
        "entities",
        "erDiagram\n  A |o--o| B : has\n  A }|..|{ C : holds\n",
    ),
    (
        "milestones",
        "gantt\n  dateFormat YYYY-MM-DD\n  Half :a, 2026-03-02, 3d\n  Mark :milestone, m, after a, 0d\n  Done :milestone, done, n, after a, 0d\n  Act :milestone, active, o, after a, 0d\n  Hot :milestone, crit, p, after a, 0d\n  Rest :crit, after m, 5d\n",
    ),
    (
        "commits",
        "gitGraph\n  commit id: \"one\"\n  branch side\n  commit id: \"two\" type: HIGHLIGHT\n  checkout main\n  commit id: \"three\" type: REVERSE\n  merge side\n",
    ),
    (
        "timeline",
        "timeline\n  title Trip\n  section Out\n  Monday : fly\n  Tuesday : walk\n",
    ),
    (
        "block arrows",
        "block-beta\n  columns 2\n  a<[\"One\"]>(right) b[\"B\"]\n  c<[\"All\"]>(up, down, left) d\n  a --> d\n",
    ),
    (
        "services",
        "architecture-beta\n  service a(server)[Alpha]\n  service b(disk)[Beta]\n  service c(disk)[Ceta]\n  a:R --> L:b\n  a:B <--> T:c\n",
    ),
    (
        "into a group",
        "flowchart LR\n  a[A] --> b[B]\n  subgraph g [Late]\n    c[C]\n  end\n  b --> c\n",
    ),
];
