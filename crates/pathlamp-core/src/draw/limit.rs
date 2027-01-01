//! How many bytes the drawings of a document's diagrams may take.
//!
//! **What is kept.** A source of 11 kB can be rows of 9 MB, so a drawing has a
//! limit and all of a document have one together ([`Limits`]). There is room for
//! them in this order: those on the screen, then the others from there
//! outwards. One that does not fit is passed over on the screen; beside it, it is
//! the end, and what is farther away is not drawn beforehand. With no screen
//! (`pathlamp render`) the order is that of the document, and each that does not
//! fit is passed over.
//!
//! **What a drawing takes is known once it is made.** One that is dropped leaves
//! its size behind ([`Known::Dropped`]), so it is made again only when there is
//! room for it: the order is that of the screen, and what comes before a drawing
//! in it is not pushed out by it.
//!
//! **Never without end.** That order alone does not see to it, since what is on
//! the screen depends on what is drawn: a drawing has other rows than its source.
//! So one that was dropped rests until the reader moves. The client says when that
//! is, as it says what is on the screen; nothing here finds it out. Between two
//! moves each is then made once at a size, and once more if the first of them had
//! it dropped.

use std::collections::HashSet;

use pathlamp_draw::{Glyphs, Run, TextDrawing};
use pathlamp_layout::DrawnId;

use super::formulas::Screen;
use super::{Diagrams, Known, Size, drawn_with};

/// The most bytes of drawings that are kept for a document.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// Of one of them.
    pub(super) one: usize,
    /// Of all together, those on the screen too.
    pub(super) all: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            one: 16_000_000,
            all: 32_000_000,
        }
    }
}

/// The drawings there is room for.
#[derive(Default)]
pub(super) struct Plan {
    /// Of each the place of its text, and its width.
    room_for: HashSet<(usize, usize)>,
    /// What they are all drawn with.
    glyphs: Option<Glyphs>,
    /// Those that are to be made, the first first: the place of the block, that
    /// of its text, and the size.
    pub(super) to_make: Vec<(usize, usize, Size)>,
}

/// The bytes that `drawing` takes at the least: its runs and their texts.
pub(super) fn bytes(drawing: &TextDrawing) -> usize {
    let runs = drawing.rows.iter().flatten();
    runs.map(|run| size_of::<Run>() + run.text.len()).sum()
}

impl Diagrams {
    /// The bytes of all drawings that are kept.
    pub(super) fn drawn_bytes(&self) -> usize {
        let answers = self.texts.iter().flat_map(|text| &text.answers);
        let bytes = answers.map(|(_, known)| match known {
            Known::Drawn { bytes, .. } => *bytes,
            _ => 0,
        });
        bytes.sum()
    }

    /// Which drawings there is room for within `limits`, in the rooms measured,
    /// and which of them are to be made.
    pub(super) fn plan(&self, limits: Limits) -> Plan {
        let mut plan = Plan::default();
        let Some(rooms) = &self.rooms else {
            return plan;
        };
        let glyphs = drawn_with(rooms.glyphs, rooms.measured);
        plan.glyphs = Some(glyphs);
        let screen = Screen::of(&self.blocks, &self.on_screen);
        let (mut seen, mut taken) = (HashSet::new(), 0);
        // Whether one was passed whose size is not known.
        let mut is_open = false;
        let mut has_dropped = false;
        for nth in screen.outwards(self.blocks.len()) {
            let (id, at) = &self.blocks[nth];
            let Some(&width) = rooms.cells.get(&id.block) else {
                continue;
            };
            let text = &self.texts[*at];
            let size = text.room(Size { width, glyphs });
            if !seen.insert((*at, size.width)) {
                continue;
            }
            let is_on_screen = screen.distance(nth) == 0;
            let (bytes, is_made) = match text.at(size) {
                None => {
                    plan.to_make.push((nth, *at, size));
                    is_open = true;
                    continue;
                }
                Some(Known::Drawn { bytes, .. }) => (*bytes, true),
                Some(Known::Dropped { bytes, rests }) => {
                    has_dropped = true;
                    if *rests {
                        continue;
                    }
                    (*bytes, false)
                }
                Some(Known::Not(_)) => continue,
            };
            if bytes > limits.one {
                continue;
            }
            if taken + bytes > limits.all {
                if is_on_screen || self.on_screen.is_empty() {
                    continue;
                }
                break;
            }
            taken += bytes;
            plan.room_for.insert((*at, size.width));
            // Beside the screen one waits for those before it, which may take
            // its room.
            if !is_made && (is_on_screen || !is_open) {
                plan.to_make.push((nth, *at, size));
            }
        }
        if !has_dropped {
            // There may be room for all: beside the screen they are made in the
            // order of the document.
            (plan.to_make).sort_by_key(|(nth, ..)| (screen.distance(*nth) > 0, *nth));
        }
        plan
    }

    /// Drops all drawings but those there is room for within `limits`. They rest
    /// until [`let_dropped_return`](Diagrams::let_dropped_return).
    pub(super) fn drop_drawings_over(&mut self, limits: Limits) {
        let plan = self.plan(limits);
        for (at, text) in self.texts.iter_mut().enumerate() {
            for (size, known) in &mut text.answers {
                let has_room =
                    plan.glyphs == Some(size.glyphs) && plan.room_for.contains(&(at, size.width));
                if let Known::Drawn { bytes, .. } = known
                    && !has_room
                {
                    *known = Known::Dropped {
                        bytes: *bytes,
                        rests: true,
                    };
                }
            }
        }
    }

    /// Has the drawings that were dropped made again where there is room for
    /// them. Whether one rested.
    pub(super) fn let_dropped_return(&mut self) -> bool {
        let answers = self.texts.iter_mut().flat_map(|text| &mut text.answers);
        answers.fold(false, |rested, (_, known)| match known {
            Known::Dropped { rests, .. } => std::mem::take(rests) || rested,
            _ => rested,
        })
    }

    /// Drops the drawings that alone take more than `one`, in bytes.
    pub(super) fn drop_larger_than(&mut self, one: usize) {
        let answers = self.texts.iter_mut().flat_map(|text| &mut text.answers);
        for (_, known) in answers {
            if let Known::Drawn { bytes, .. } = known
                && *bytes > one
            {
                *known = Known::Dropped {
                    bytes: *bytes,
                    rests: false,
                };
            }
        }
    }

    /// Whether the drawing of the block `id` is known to take more bytes
    /// than `one` drawing may, in the room it has.
    pub(super) fn is_too_large(&self, id: &DrawnId, one: usize) -> bool {
        let block = self.blocks.iter().find(|(of, _)| *of == *id);
        let Some(((id, at), rooms)) = block.zip(self.rooms.as_ref()) else {
            return false;
        };
        let glyphs = drawn_with(rooms.glyphs, rooms.measured);
        rooms.cells.get(&id.block).is_some_and(|&width| {
            let text = &self.texts[*at];
            let known = text.at(text.room(Size { width, glyphs }));
            matches!(known, Some(Known::Dropped { bytes, .. }) if *bytes > one)
        })
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_layout::Glyphs as LayoutGlyphs;
    use pathlamp_model::Document;
    use pathlamp_text::WidthOptions;
    use serde_json::json;

    use super::super::Drawings;
    use super::*;
    use crate::Session;

    const SMALL: &str = "```mermaid\nflowchart TD\n    a[Alpha] --> b[Beta]\n```\n\n";
    const LARGE: &str = "```mermaid\nflowchart TD\n    a --> b\n    b --> c\n    c --> d\n    \
                         d --> e\n    e --> f\n    f --> g\n    g --> h\n    h --> i\n```\n\n";

    /// A session with `text` open, and the document.
    fn opened(text: &str) -> (Session, Document, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let mut session = Session::new();
        session.dispatch("doc.open", json!({"path": path})).unwrap();
        let document = session.current_plain().unwrap().clone();
        (session, document, dir)
    }

    /// The bytes kept of `document`.
    fn kept(session: &Session, document: &Document) -> usize {
        let slot = session.registry().state::<Drawings>().unwrap();
        slot.of[&document.path].drawn_bytes()
    }

    fn command(session: &mut Session, params: serde_json::Value) -> serde_json::Value {
        let handle = session.dispatch("doc.draw", params).unwrap();
        session
            .wait_job(handle["job"].as_str().unwrap(), None)
            .unwrap()
    }

    /// With no client that asks, as in `pathlamp serve`.
    #[test]
    fn what_commands_have_drawn_is_within_the_limit_too() {
        let (mut session, document, _dir) = opened(SMALL);
        let draw = |session: &mut Session, width: usize| {
            let told = command(session, json!({"block": "b1", "width": width}));
            assert_eq!(told["rows"].as_array().map(Vec::len), Some(9), "{told}");
        };
        draw(&mut session, 40);
        // Its answer is taken when the next begins.
        draw(&mut session, 40);
        let one = kept(&session, &document);
        assert!(one > 0, "the premise");
        session.limit_diagrams(one, one * 2);
        for width in 41..48 {
            draw(&mut session, width);
            assert!(kept(&session, &document) <= one * 2, "at {width}");
        }
        // One that was dropped is drawn again.
        draw(&mut session, 40);
    }

    /// A drawing over the limit of one cannot be drawn; one that had no room
    /// may be, on another screen. For neither is anything under way.
    #[test]
    fn only_what_is_larger_than_one_may_be_cannot_be_drawn() {
        let text = [LARGE, SMALL, &SMALL.replace("Alpha", "Gamma")].concat();
        let (mut session, document, _dir) = opened(&text);
        let all = |session: &mut Session| {
            let measured = WidthOptions::default();
            session.all_drawings(&document, 40, measured, LayoutGlyphs::Unicode)
        };
        let drawn = all(&mut session);
        let small = drawn.get(&DrawnId::from("b2")).expect("the premise");
        let pathlamp_layout::Drawing::Text(small) = small else {
            panic!("a picture of a diagram");
        };
        let small = bytes(small);
        session.limit_diagrams(small, small);
        let drawn = all(&mut session);
        let ids: Vec<&str> = drawn.keys().map(|id| id.block.as_str()).collect();
        assert_eq!(ids, ["b2"]);
        let cannot = ["b1", "b2", "b3"].map(|id| session.cannot_be_drawn(&document, id));
        assert_eq!(cannot, [true, false, false]);
        assert!(!session.drawings_under_way(&document));
    }
}
