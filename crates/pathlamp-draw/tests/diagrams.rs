//! What a reader must find in a drawing of each type. The tests look for
//! labels, lines and order, not for one picture, so that another library
//! could pass them.

mod common;

use common::{CLASS, DIAGRAMS, ER, FLOWCHART, GANTT, Grid, SEQUENCE, STATE, check, drawn, texts};
use pathlamp_draw::{Glyphs, Role};

#[test]
fn every_type_gives_rows_no_wider_than_asked() {
    for (name, source) in DIAGRAMS {
        for glyphs in [Glyphs::Unicode, Glyphs::Ascii] {
            let answer = check(source, 80, glyphs).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(answer.is_ok(), "{name}: {answer:?}");
        }
    }
}

#[test]
fn a_node_is_a_box_round_its_label() {
    let drawing = drawn("flowchart LR\n  a[Write]", 80, Glyphs::Unicode);
    assert_eq!(texts(&drawing), ["┌───────┐", "│ Write │", "└───────┘"]);
    assert_eq!(drawing.width, 9);
}

#[test]
fn the_runs_say_what_they_are_part_of() {
    let grid = Grid::of(FLOWCHART, 80);
    let write = grid.place("Write");
    for column in write.start..write.end {
        assert_eq!(grid.role(write.row, column), Role::Label, "\n{grid}");
    }
    let outline = grid.outline(write);
    assert_eq!(grid.role(outline.top, write.start), Role::Node, "\n{grid}");
    assert_eq!(grid.role(write.row, outline.left), Role::Node, "\n{grid}");
    let good = grid.place("good");
    assert_eq!(grid.role(good.row, good.start), Role::Label, "\n{grid}");
    assert!(grid.count(Role::Edge) > 0, "\n{grid}");
    assert!(grid.count(Role::Group) > 0, "\n{grid}");
}

#[test]
fn a_flowchart_shows_its_labels_and_not_its_ids() {
    let grid = Grid::of("flowchart LR\n  zz1[Write] --> zz2[Ship]", 80);
    assert!(grid.has("Write") && grid.has("Ship"), "\n{grid}");
    assert!(!grid.has("zz"), "\n{grid}");
}

#[test]
fn a_flowchart_joins_its_nodes() {
    let grid = Grid::of(FLOWCHART, 80);
    for word in ["Write", "Check", "Ship", "Fix", "good", "bad"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    for (from, to) in [("Write", "Check"), ("Check", "Ship"), ("Check", "Fix")] {
        assert!(grid.joined(from, to), "{from} to {to}\n{grid}");
    }
}

#[test]
fn nodes_without_an_edge_are_not_joined() {
    let apart = Grid::of("flowchart LR\n  a[Write]\n  b[Ship]", 80);
    assert!(apart.has("Write") && apart.has("Ship"), "\n{apart}");
    assert_eq!(apart.count(Role::Edge), 0, "\n{apart}");
    let joined = Grid::of("flowchart LR\n  a[Write] --> b[Ship]", 80);
    assert!(joined.joined("Write", "Ship"), "\n{joined}");
}

#[test]
fn an_arrow_shows_which_way_it_points() {
    let forward = drawn("flowchart LR\n  a[Write] --> b[Ship]", 80, Glyphs::Unicode);
    let plain = drawn("flowchart LR\n  a[Write] --- b[Ship]", 80, Glyphs::Unicode);
    let both = drawn("flowchart LR\n  a[Write] <--> b[Ship]", 80, Glyphs::Unicode);
    assert_ne!(texts(&forward), texts(&plain));
    assert_ne!(texts(&forward), texts(&both));
}

#[test]
fn a_subgraph_is_a_frame_round_its_nodes() {
    let grid = Grid::of(FLOWCHART, 80);
    assert!(grid.has("Later"), "\n{grid}");
    assert!(grid.is_in_group(grid.place("Rest")), "\n{grid}");
    assert!(!grid.is_in_group(grid.place("Write")), "\n{grid}");
}

#[test]
fn a_sequence_has_its_participants_side_by_side_in_order() {
    let grid = Grid::of(SEQUENCE, 80);
    let heads = ["Reader", "Viewer", "Disk"].map(|name| grid.place(name));
    assert!(heads.iter().all(|h| h.row == heads[0].row), "\n{grid}");
    assert!(heads.is_sorted_by(|a, b| a.end < b.start), "\n{grid}");
}

#[test]
fn a_sequence_has_its_messages_from_the_top_in_order() {
    let grid = Grid::of(SEQUENCE, 80);
    let rows = ["open", "read", "bytes", "page"].map(|word| grid.place(word).row);
    assert!(rows.is_sorted_by(|a, b| a < b), "{rows:?}\n{grid}");
}

#[test]
fn a_message_is_a_line_between_its_two_participants() {
    let grid = Grid::of(SEQUENCE, 80);
    let messages = [
        ("open", "Reader", "Viewer"),
        ("read", "Viewer", "Disk"),
        ("bytes", "Viewer", "Disk"),
        ("page", "Reader", "Viewer"),
    ];
    for (word, left, right) in messages {
        let row = grid.place(word).row;
        let (left, right) = (grid.place(left).middle(), grid.place(right).middle());
        // Beside its label, or on the row below or above it.
        let line = (row.saturating_sub(1)..=row + 1).any(|row| {
            let columns = grid.columns(row, Role::Edge);
            let between = columns.iter().filter(|&&c| c > left && c < right).count();
            between * 2 >= right - left - 1
        });
        assert!(line, "{word}\n{grid}");
    }
}

#[test]
fn a_message_shows_which_way_it_goes() {
    let names = "sequenceDiagram\n  participant A\n  participant B\n";
    let there = drawn(&format!("{names}  A->>B: hi"), 80, Glyphs::Unicode);
    let back = drawn(&format!("{names}  B->>A: hi"), 80, Glyphs::Unicode);
    assert_ne!(texts(&there), texts(&back));
}

#[test]
fn a_class_shows_its_members() {
    let grid = Grid::of(CLASS, 80);
    for word in ["Shape", "sides", "area()", "Square", "length", "extends"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    assert!(grid.place("Shape").row < grid.place("sides").row);
    assert!(grid.place("sides").row < grid.place("area()").row);
    assert!(grid.place("Square").row < grid.place("length").row);
}

#[test]
fn a_class_relation_is_a_line_that_says_its_kind() {
    let relation = |arrow: &str| format!("classDiagram\n  Shape {arrow} Square\n");
    let mut seen = Vec::new();
    for arrow in ["<|--", "*--", "o--", "<--", "--"] {
        let grid = Grid::of(&relation(arrow), 80);
        assert!(grid.joined("Shape", "Square"), "{arrow}\n{grid}");
        let picture = grid.to_string();
        assert!(!seen.contains(&picture), "{arrow} looks like another");
        seen.push(picture);
    }
}

#[test]
fn a_state_diagram_joins_its_states() {
    let grid = Grid::of(
        "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : begin\n  Busy --> Done : finish\n",
        80,
    );
    for word in ["Idle", "Busy", "Done", "begin", "finish"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    assert!(grid.joined("Idle", "Busy"), "\n{grid}");
    assert!(grid.joined("Busy", "Done"), "\n{grid}");
}

#[test]
fn a_composite_state_is_a_frame_round_its_states() {
    let grid = Grid::of(STATE, 80);
    for word in ["Idle", "Busy", "begin", "finish"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    assert!(grid.is_in_group(grid.place("Load")), "\n{grid}");
    assert!(grid.is_in_group(grid.place("Show")), "\n{grid}");
    assert!(grid.joined("Load", "Show"), "\n{grid}");
    assert!(!grid.is_in_group(grid.place("Idle")), "\n{grid}");
}

#[test]
fn an_entity_shows_its_attributes() {
    let grid = Grid::of(ER, 80);
    for word in ["AUTHOR", "BOOK", "PK", "writes"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    assert!(grid.place("AUTHOR").row < grid.place("number").row);
    assert!(grid.place("number").row < grid.place("name").row);
    assert!(grid.place("BOOK").row < grid.place("title").row);
    // The type of an attribute is on its row.
    assert_eq!(grid.place("int").row, grid.place("number").row, "\n{grid}");
}

#[test]
fn an_er_relation_is_a_line_that_says_how_many() {
    let mut seen = Vec::new();
    for ends in ["||--||", "||--o{", "||--|{", "}o--o{"] {
        let source = format!("erDiagram\n  AUTHOR {ends} BOOK : writes\n");
        let grid = Grid::of(&source, 80);
        assert!(grid.has("writes"), "{ends}\n{grid}");
        assert!(grid.joined("AUTHOR", "BOOK"), "{ends}\n{grid}");
        let picture = grid.to_string();
        assert!(!seen.contains(&picture), "{ends} looks like another");
        seen.push(picture);
    }
}

#[test]
fn a_gantt_diagram_has_a_bar_for_each_task_in_the_order_of_time() {
    let grid = Grid::of(GANTT, 80);
    for word in ["Garden", "Spring", "Summer"] {
        assert!(grid.has(word), "{word}\n{grid}");
    }
    assert!(grid.place("Spring").row < grid.place("Dig").row);
    assert!(grid.place("Sow").row < grid.place("Summer").row);
    let bars = ["Dig", "Sow", "Water", "Pick"].map(|task| {
        // Beside the name of the task, or on the row below it.
        let row = grid.place(task).row;
        let beside = grid.columns(row, Role::Node);
        let bar = if beside.is_empty() {
            grid.columns(row + 1, Role::Node)
        } else {
            beside
        };
        assert!(!bar.is_empty(), "{task} has no bar\n{grid}");
        bar
    });
    // Each task starts where the one before it ends, or in the same cell.
    for pair in bars.windows(2) {
        assert!(
            pair[0].first() < pair[1].first() && pair[0].last() < pair[1].last(),
            "\n{grid}"
        );
    }
    // Nine days are longer than three.
    assert!(bars[2].len() > bars[3].len(), "\n{grid}");
}
