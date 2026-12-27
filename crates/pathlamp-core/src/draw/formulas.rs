//! The bitmaps of a document's formulas, for a client that shows pictures.
//!
//! **Of a TeX, not of a width.** A formula that fits its room is the same in
//! every room it fits, and is made once. One that is wider is made smaller
//! for its room, and only then does a bitmap belong to a number of columns.
//! All of them are for one [`PictureLook`]; for another, all is made anew.
//!
//! **Many to a job.** A formula takes about a millisecond, and each job that
//! ends is a layout of the document. Those on the screen are one job, with
//! nothing else in it. The others come after them, in one job at a time that
//! ends when it has taken [`LONGEST`]; what it did not come to is missing
//! still, and is in the next.
//!
//! The jobs are the client's own and tell nothing: nobody waits for one.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use pathlamp_draw::{Bitmap, NotDrawn, PictureLook, formula_bitmap, formula_svg};
use pathlamp_layout::{self as layout, BlockId, PictureSize};
use serde_json::Value;

use super::{Begin, COMMAND};
use crate::jobs::{Jobs, State, Work, number};

/// How long a job goes on to begin formulas that are not on the screen.
const LONGEST: Duration = Duration::from_millis(50);

/// How many it draws however long they take: on a slow machine too a long
/// document is not laid out for every few of them.
const LEAST: usize = 25;

/// How many it is given at the most. The others can be on the screen before
/// it ends, and then they do not wait for it.
const MOST: usize = 100;

/// A formula as a picture in a room.
#[derive(Debug, Clone, PartialEq)]
enum Made {
    /// As large as it gets: it is the same in every room that holds it.
    Whole(Arc<Bitmap>),
    /// Made smaller, for that room.
    Smaller(Arc<Bitmap>),
}

type Answer = Result<Made, NotDrawn>;

/// What is known of a formula in a room.
#[derive(Debug, PartialEq)]
enum Known<'a> {
    Picture(&'a Arc<Bitmap>),
    /// It has no picture there, and stays its source.
    Source,
    Nothing,
}

/// The TeX of one or more formulas of a document, and what is known of it.
struct Text {
    tex: Arc<str>,
    /// How many blocks have it.
    blocks: usize,
    whole: Option<Arc<Bitmap>>,
    /// Those made smaller and the columns they are for, the last made at the
    /// end.
    smaller: Vec<(usize, Arc<Bitmap>)>,
    /// The least columns it fits, once it was too wide for its room.
    needs: usize,
    /// Whether it cannot be drawn, in any room.
    never: bool,
    /// Whether a job has it.
    under_way: bool,
}

impl Text {
    fn new(tex: Arc<str>) -> Text {
        Text {
            tex,
            blocks: 0,
            whole: None,
            smaller: Vec::new(),
            needs: 0,
            never: false,
            under_way: false,
        }
    }

    fn known(&self, cols: usize) -> Known<'_> {
        let fits = |whole: &&Arc<Bitmap>| usize::from(whole.cols) <= cols;
        let whole = self.whole.as_ref().filter(fits);
        let smaller = || self.smaller.iter().find(|(of, _)| *of == cols);
        match whole.or_else(|| smaller().map(|(_, bitmap)| bitmap)) {
            Some(bitmap) => Known::Picture(bitmap),
            None if self.never || cols < self.needs => Known::Source,
            None => Known::Nothing,
        }
    }

    /// Keeps the answer for a room of `cols` columns. Of those made smaller
    /// two are kept for each block, for two widths of the client.
    fn keep(&mut self, cols: usize, answer: &Answer) {
        match answer {
            Ok(Made::Whole(bitmap)) => self.whole = Some(Arc::clone(bitmap)),
            Ok(Made::Smaller(bitmap)) => {
                self.smaller.push((cols, Arc::clone(bitmap)));
                if self.smaller.len() > 2 * self.blocks {
                    self.smaller.remove(0);
                }
            }
            Err(NotDrawn::TooNarrow { needs }) => self.needs = *needs,
            Err(_) => self.never = true,
        }
    }
}

/// What a job is to draw, and what it has.
struct Batch {
    look: PictureLook,
    /// Whether they are those on the screen: it draws them all.
    on_screen: bool,
    /// Each TeX with the columns of its room.
    wanted: Vec<(Arc<str>, usize)>,
    /// The answers there are, in the same order.
    made: Vec<OnceLock<Answer>>,
}

impl Batch {
    /// Draws one after another, until it `is_cancelled` or has taken as long
    /// as it may.
    fn draw(&self, is_cancelled: impl Fn() -> bool) {
        let begun = Instant::now();
        for (n, ((tex, cols), made)) in self.wanted.iter().zip(&self.made).enumerate() {
            let long = !self.on_screen && n >= LEAST && begun.elapsed() >= LONGEST;
            if long || is_cancelled() {
                return;
            }
            made.get_or_init(|| drawn(tex, self.look, *cols));
        }
    }
}

/// The formula `tex` in a room of `cols` columns.
fn drawn(tex: &str, look: PictureLook, cols: usize) -> Answer {
    let set = formula_svg(tex, true)?;
    // Given a column more, one that leaves it empty is as large as it gets.
    let bitmap = formula_bitmap(&set, look, cols.saturating_add(1))?;
    if usize::from(bitmap.cols) <= cols {
        return Ok(Made::Whole(Arc::new(bitmap)));
    }
    let bitmap = formula_bitmap(&set, look, cols)?;
    Ok(Made::Smaller(Arc::new(bitmap)))
}

/// A job that draws a [`Batch`].
struct Running {
    number: u64,
    batch: Arc<Batch>,
    /// The place of each TeX of the batch in the document as it is now.
    places: Vec<Option<usize>>,
}

/// A formula that is to be drawn: its block, the place of its TeX, and the
/// columns of its room.
pub(super) struct Missing {
    block: BlockId,
    at: usize,
    cols: usize,
}

/// The formulas that are blocks of one revision of a document.
#[derive(Default)]
pub(super) struct Formulas {
    /// Each in document order, and the place in `texts` of its TeX.
    blocks: Vec<(BlockId, usize)>,
    texts: Vec<Text>,
    running: Vec<Running>,
}

impl Formulas {
    /// Those of `blocks`, each with its TeX, of which nothing is known.
    pub(super) fn of(blocks: Vec<(BlockId, &str)>) -> Formulas {
        let mut places: HashMap<&str, usize> = HashMap::new();
        let mut formulas = Formulas::default();
        for (block, tex) in blocks {
            let texts = &mut formulas.texts;
            let at = *places.entry(tex).or_insert_with(|| {
                texts.push(Text::new(tex.into()));
                texts.len() - 1
            });
            texts[at].blocks += 1;
            formulas.blocks.push((block, at));
        }
        formulas
    }

    /// Each block with its TeX, in document order.
    pub(super) fn blocks(&self) -> impl Iterator<Item = (&BlockId, &str)> {
        let blocks = self.blocks.iter();
        blocks.map(|(id, at)| (id, &*self.texts[*at].tex))
    }

    /// Takes over what `before` knows of each TeX that is here too, with the
    /// jobs that draw one. Returns the numbers of the other jobs.
    pub(super) fn take_over(&mut self, before: Formulas) -> Vec<u64> {
        let texts = self.texts.iter().enumerate();
        let places: HashMap<Arc<str>, usize> = texts
            .map(|(at, text)| (Arc::clone(&text.tex), at))
            .collect();
        let moved = before.texts.into_iter().map(|known| {
            let at = *places.get(&known.tex)?;
            let blocks = self.texts[at].blocks;
            self.texts[at] = Text { blocks, ..known };
            Some(at)
        });
        let moved: Vec<Option<usize>> = moved.collect();
        let mut gone = Vec::new();
        for mut running in before.running {
            for place in &mut running.places {
                *place = place.and_then(|at| moved[at]);
            }
            if running.places.iter().any(Option::is_some) {
                self.running.push(running);
            } else {
                gone.push(running.number);
            }
        }
        gone
    }

    /// Forgets every bitmap. Returns the numbers of the jobs that were making
    /// more.
    pub(super) fn forget(&mut self) -> Vec<u64> {
        for text in &mut self.texts {
            *text = Text {
                blocks: text.blocks,
                ..Text::new(Arc::clone(&text.tex))
            };
        }
        self.running.drain(..).map(|r| r.number).collect()
    }

    /// The numbers of the jobs under way.
    pub(super) fn jobs(&self) -> impl Iterator<Item = u64> {
        self.running.iter().map(|running| running.number)
    }

    /// Takes what the jobs that have ended made; `state` is that of a job.
    /// Whether one had.
    pub(super) fn settle(&mut self, state: impl Fn(u64) -> Option<State>) -> bool {
        let ended = |r: &mut Running| state(r.number) != Some(State::Running);
        let ended: Vec<Running> = self.running.extract_if(.., ended).collect();
        for Running {
            number,
            batch,
            places,
        } in &ended
        {
            // What such a job did not come to is not started again and again.
            let given_up = matches!(state(*number), Some(State::Cancelled | State::Error));
            for ((place, (_, cols)), made) in places.iter().zip(&batch.wanted).zip(&batch.made) {
                let Some(text) = place.map(|at| &mut self.texts[at]) else {
                    continue;
                };
                text.under_way = false;
                match made.get() {
                    Some(answer) => text.keep(*cols, answer),
                    None => text.never |= given_up,
                }
            }
        }
        !ended.is_empty()
    }

    /// Adds to `drawn` the size of each formula that has a picture in its room
    /// among `rooms`. Returns those that nothing is known of, in document
    /// order.
    pub(super) fn look(
        &self,
        rooms: &BTreeMap<BlockId, usize>,
        drawn: &mut layout::Drawings,
    ) -> Vec<Missing> {
        let mut missing = Vec::new();
        for (id, at) in &self.blocks {
            let Some(&cols) = rooms.get(id) else {
                continue;
            };
            match self.texts[*at].known(cols) {
                Known::Picture(bitmap) => {
                    let size = PictureSize {
                        cols: bitmap.cols,
                        rows: bitmap.rows,
                    };
                    drawn.insert(id.clone().into(), layout::Drawing::Picture(size));
                }
                Known::Source => {}
                Known::Nothing => missing.push(Missing {
                    block: id.clone(),
                    at: *at,
                    cols,
                }),
            }
        }
        missing
    }

    /// The bitmap of the block `id` in its room among `rooms`, if there is one.
    pub(super) fn bitmap(&self, rooms: &BTreeMap<BlockId, usize>, id: &str) -> Option<Arc<Bitmap>> {
        let (_, at) = self.blocks.iter().find(|(of, _)| of == id)?;
        match self.texts[*at].known(*rooms.get(id)?) {
            Known::Picture(bitmap) => Some(Arc::clone(bitmap)),
            Known::Source | Known::Nothing => None,
        }
    }

    /// Whether it is known that the block `id` cannot be drawn in any room.
    pub(super) fn cannot_be_drawn(&self, id: &str) -> bool {
        let block = self.blocks.iter().find(|(of, _)| of == id);
        block.is_some_and(|(_, at)| self.texts[*at].never)
    }

    /// Starts the job of those `missing` that are `on_screen`. Whether there
    /// are any.
    pub(super) fn begin_on_screen(
        &mut self,
        missing: &[Missing],
        on_screen: &[BlockId],
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        let on_screen: HashSet<&BlockId> = on_screen.iter().collect();
        let first = missing.iter().filter(|m| on_screen.contains(&m.block));
        let taken = self.take(first, usize::MAX);
        self.begin(taken, true, look, begin, jobs)
    }

    /// Starts a job of the first of those `missing`, unless there is one of
    /// that kind. Whether it did.
    pub(super) fn begin_others(
        &mut self,
        missing: &[Missing],
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        if self.running.iter().any(|running| !running.batch.on_screen) {
            return false;
        }
        let taken = self.take(missing.iter(), MOST);
        self.begin(taken, false, look, begin, jobs)
    }

    /// The first `most` of `missing` whose TeX no job has, each TeX once, with
    /// the columns of the first room: they are under way now.
    fn take<'a>(
        &mut self,
        missing: impl Iterator<Item = &'a Missing>,
        most: usize,
    ) -> Vec<(usize, usize)> {
        let mut taken = Vec::new();
        for Missing { at, cols, .. } in missing {
            let under_way = &mut self.texts[*at].under_way;
            if taken.len() < most && !*under_way {
                *under_way = true;
                taken.push((*at, *cols));
            }
        }
        taken
    }

    /// Starts the job of those `taken`, if there are any.
    fn begin(
        &mut self,
        taken: Vec<(usize, usize)>,
        on_screen: bool,
        look: PictureLook,
        begin: &Begin,
        jobs: &mut Jobs,
    ) -> bool {
        if taken.is_empty() {
            return false;
        }
        let wanted = taken.iter();
        let wanted = wanted.map(|(at, cols)| (Arc::clone(&self.texts[*at].tex), *cols));
        let batch = Arc::new(Batch {
            look,
            on_screen,
            wanted: wanted.collect(),
            made: taken.iter().map(|_| OnceLock::new()).collect(),
        });
        let work: Work = {
            let (begin, batch) = (begin.clone(), Arc::clone(&batch));
            Box::new(move |worker| {
                // Dropped before the end of the job is told, also by a panic.
                let _thread = begin.thread;
                if let Some(hold) = begin.hold {
                    hold();
                }
                batch.draw(|| worker.is_cancelled());
                Ok(Value::Null)
            })
        };
        let job = jobs.spawn_own(COMMAND, work);
        self.running.push(Running {
            number: number(&job.job).expect("a job's id has a number"),
            batch,
            places: taken.into_iter().map(|(at, _)| Some(at)).collect(),
        });
        true
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use pathlamp_draw::{CellPixels, Ink};

    use super::*;

    const LOOK: PictureLook = PictureLook {
        cell: CellPixels {
            width: 9,
            height: 17,
        },
        ink: Ink {
            red: 200,
            green: 200,
            blue: 200,
        },
    };

    fn bitmap(cols: u16) -> Arc<Bitmap> {
        Arc::new(Bitmap {
            png: Vec::new(),
            cols,
            rows: 1,
        })
    }

    fn text(blocks: usize) -> Text {
        Text {
            blocks,
            ..Text::new("x".into())
        }
    }

    #[test]
    fn a_whole_formula_is_known_in_every_room_that_holds_it() {
        let (mut text, whole) = (text(1), bitmap(20));
        assert_eq!(text.known(20), Known::Nothing);
        text.keep(30, &Ok(Made::Whole(Arc::clone(&whole))));
        for cols in [20, 30, usize::MAX] {
            assert_eq!(text.known(cols), Known::Picture(&whole), "{cols}");
        }
        assert_eq!(text.known(19), Known::Nothing);
    }

    #[test]
    fn a_smaller_one_is_known_in_its_own_room_and_none_below_what_it_needs() {
        let (mut text, smaller) = (text(1), bitmap(15));
        text.keep(15, &Ok(Made::Smaller(Arc::clone(&smaller))));
        text.keep(3, &Err(NotDrawn::TooNarrow { needs: 10 }));
        assert_eq!(text.known(15), Known::Picture(&smaller));
        for cols in [10, 14, 16] {
            assert_eq!(text.known(cols), Known::Nothing, "{cols}");
        }
        assert_eq!(text.known(9), Known::Source);
    }

    #[test]
    fn of_the_smaller_ones_two_are_kept_for_each_block() {
        let mut text = text(2);
        for cols in 10..=14 {
            text.keep(usize::from(cols), &Ok(Made::Smaller(bitmap(cols))));
        }
        let kept: Vec<_> = text.smaller.iter().map(|(cols, _)| *cols).collect();
        assert_eq!(kept, [11, 12, 13, 14]);
    }

    fn batch(count: usize, on_screen: bool) -> Batch {
        Batch {
            look: LOOK,
            on_screen,
            // Refused at once: no time goes to drawing.
            wanted: vec![(r"\nosuch".into(), 80); count],
            made: (0..count).map(|_| OnceLock::new()).collect(),
        }
    }

    fn count(batch: &Batch) -> usize {
        batch
            .made
            .iter()
            .filter(|made| made.get().is_some())
            .count()
    }

    #[test]
    fn a_job_that_is_cancelled_stops_between_two_formulas() {
        for on_screen in [false, true] {
            let (batch, asked) = (batch(5, on_screen), Cell::new(0));
            batch.draw(|| asked.replace(asked.get() + 1) == 2);
            assert_eq!(count(&batch), 2, "{on_screen}");
        }
    }

    /// Each question is long: a machine that is slow.
    #[test]
    fn a_job_ends_after_its_time_but_not_before_the_least_or_what_is_on_the_screen() {
        for (on_screen, drawn) in [(false, LEAST), (true, LEAST + 5)] {
            let batch = batch(LEAST + 5, on_screen);
            batch.draw(|| {
                std::thread::sleep(LONGEST / 20);
                false
            });
            assert_eq!(count(&batch), drawn, "{on_screen}");
        }
    }

    /// Large ones: the least would take seconds.
    #[test]
    fn a_job_ends_after_half_a_second_however_few_it_has_drawn() {
        for (on_screen, drawn) in [(false, 1..LEAST / 2), (true, LEAST..LEAST + 1)] {
            let batch = batch(LEAST, on_screen);
            batch.draw(|| {
                std::thread::sleep(Duration::from_millis(60));
                false
            });
            assert!(drawn.contains(&count(&batch)), "{on_screen}");
        }
    }

    /// That fills its room to the last column, and so is no smaller one.
    #[cfg(feature = "pictures")]
    #[test]
    fn a_formula_that_just_fits_is_whole() {
        let cols = |cols| match drawn(r"\rule{20em}{1em}", LOOK, cols).unwrap() {
            Made::Whole(bitmap) => (true, bitmap.cols),
            Made::Smaller(bitmap) => (false, bitmap.cols),
        };
        assert_eq!(
            [35, 36, 37].map(cols),
            [(false, 35), (true, 36), (true, 36)]
        );
        assert_eq!(cols(usize::MAX), (true, 36));
    }

    fn formulas(of: &[&str]) -> Formulas {
        let blocks = of.iter().enumerate();
        Formulas::of(blocks.map(|(n, tex)| (format!("b{n}"), *tex)).collect())
    }

    #[test]
    fn a_reload_gives_a_job_the_new_places_of_what_it_draws() {
        let mut before = formulas(&["a", "b", "c"]);
        for (number, places) in [(1, [0, 1]), (2, [1, 1])] {
            before.running.push(Running {
                number,
                batch: Arc::new(batch(2, false)),
                places: places.map(Some).to_vec(),
            });
        }
        before.texts[0].under_way = true;
        let mut now = formulas(&["c", "a", "a"]);
        assert_eq!(now.take_over(before), [2], "nothing of it is there");
        assert_eq!(now.jobs().collect::<Vec<_>>(), [1]);
        assert_eq!(now.running[0].places, [Some(1), None]);
        assert!(now.texts[1].under_way && !now.texts[0].under_way);
        assert_eq!(now.texts[1].blocks, 2);
    }

    /// What it did not come to is missing still, or given up when it failed or
    /// was cancelled.
    #[test]
    fn what_a_job_has_drawn_is_kept_however_it_ends() {
        for (state, given_up) in [
            (State::Done, false),
            (State::Cancelled, true),
            (State::Error, true),
        ] {
            let mut formulas = formulas(&["a", "b"]);
            let batch = Arc::new(batch(2, false));
            let whole = bitmap(3);
            batch.made[0]
                .set(Ok(Made::Whole(Arc::clone(&whole))))
                .unwrap();
            formulas.running.push(Running {
                number: 1,
                batch,
                places: vec![Some(0), Some(1)],
            });
            formulas.texts.iter_mut().for_each(|t| t.under_way = true);
            assert!(!formulas.settle(|_| Some(State::Running)));
            assert!(formulas.settle(|_| Some(state)));
            assert_eq!(formulas.texts[0].known(80), Known::Picture(&whole));
            assert_eq!(formulas.cannot_be_drawn("b1"), given_up, "{state:?}");
            assert!(formulas.texts.iter().all(|t| !t.under_way));
            assert!(!formulas.settle(|_| Some(state)), "told once");
        }
    }
}
