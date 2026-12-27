//! The drawn blocks that a search has *opened*: shown as their source, so
//! that the match in them can be seen.
//!
//! Which blocks are open follows from what the searches have done
//! ([`SearchTrail`]) alone:
//!
//! * the block of a match is opened when a search leads there, and stays
//!   open while the search goes on elsewhere;
//! * another pattern of the search in progress begins with the blocks that
//!   were open when that search began, and giving the search up gives those
//!   back;
//! * a clear closes them all, those that a search in progress would give
//!   back too.

use std::collections::BTreeMap;

use pathlamp_core::SearchTrail;
use pathlamp_layout::BlockId;

/// Blocks that are open, by their id in the text shown, each with the one
/// it had when it was opened.
type Blocks = BTreeMap<BlockId, BlockId>;

/// Which blocks of the document shown are open.
#[derive(Debug, Clone, Default)]
pub(crate) struct Opened {
    blocks: Blocks,
    /// Those that were when the search in progress began.
    before: Option<Blocks>,
    /// What the searches had done when the view last looked.
    seen: SearchTrail,
}

impl Opened {
    /// Whether the block `id` is open.
    pub(crate) fn has(&self, id: &str) -> bool {
        self.blocks.contains_key(id)
    }

    /// Takes in what the searches have done since the view last looked: they
    /// have led to the block `led`, last.
    pub(crate) fn advance(&mut self, now: SearchTrail, led: Option<BlockId>) {
        let was = std::mem::replace(&mut self.seen, now);
        if now.clears != was.clears {
            self.blocks.clear();
            self.before = self.before.take().map(|_| Blocks::new());
        }
        if now.begun != was.begun && now.begun.is_some() {
            self.before = Some(self.blocks.clone());
        } else if let Some(before) = &self.before
            && (now.patterns, now.aborts) != (was.patterns, was.aborts)
        {
            self.blocks.clone_from(before);
        }
        if now.begun.is_none() {
            self.before = None;
        }
        if let Some(id) = led {
            self.blocks.entry(id.clone()).or_insert(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A view of the searches of a session that is told of each at once.
    #[derive(Default)]
    struct Searches {
        trail: SearchTrail,
        begun: u64,
        opened: Opened,
    }

    impl Searches {
        fn look(&mut self, led: Option<&str>) -> Vec<&str> {
            self.opened.advance(self.trail, led.map(str::to_owned));
            self.opened.blocks.keys().map(String::as_str).collect()
        }

        /// `search.start`, also over a search in progress.
        fn start(&mut self, led: Option<&str>) -> Vec<&str> {
            self.begun += 1;
            self.trail.begun = Some(self.begun);
            self.look(led)
        }

        /// `search.update` with another pattern.
        fn update(&mut self, led: Option<&str>) -> Vec<&str> {
            self.trail.patterns += 1;
            self.look(led)
        }

        /// `search.next` and `search.prev`.
        fn step(&mut self, led: Option<&str>) -> Vec<&str> {
            self.look(led)
        }

        fn abort(&mut self) -> Vec<&str> {
            self.trail.begun = None;
            self.trail.aborts += 1;
            self.look(None)
        }

        fn clear(&mut self) -> Vec<&str> {
            self.trail.clears += 1;
            self.look(None)
        }

        fn accept(&mut self, led: Option<&str>) -> Vec<&str> {
            self.trail.begun = None;
            self.look(led)
        }
    }

    #[test]
    fn another_pattern_of_a_search_closes_what_only_the_last_one_led_into() {
        let mut searches = Searches::default();
        assert_eq!(searches.start(Some("1")), ["1"]);
        assert_eq!(searches.accept(Some("1")), ["1"]);
        assert_eq!(searches.start(Some("2")), ["1", "2"]);
        assert_eq!(searches.step(Some("3")), ["1", "2", "3"]);
        assert_eq!(searches.update(Some("4")), ["1", "4"]);
        assert_eq!(searches.update(None), ["1"]);
        assert_eq!(searches.update(Some("1")), ["1"]);
        assert_eq!(searches.update(Some("2")), ["1", "2"]);
        assert_eq!(searches.accept(Some("2")), ["1", "2"]);
        assert_eq!(searches.start(None), ["1", "2"]);
        assert_eq!(searches.update(None), ["1", "2"]);
    }

    const NONE: [&str; 0] = [];

    /// The clear stands when the search is given up after it, also for what
    /// an earlier search had opened.
    #[test]
    fn an_abort_gives_back_what_was_open_but_for_what_was_cleared_since() {
        let mut searches = Searches::default();
        searches.start(Some("1"));
        searches.accept(Some("1"));
        assert_eq!(searches.start(Some("2")), ["1", "2"]);
        assert_eq!(searches.abort(), ["1"]);
        assert_eq!(searches.step(Some("2")), ["1", "2"]);
        assert_eq!(searches.start(Some("3")), ["1", "2", "3"]);
        assert_eq!(searches.clear(), NONE);
        assert_eq!(searches.step(Some("2")), ["2"]);
        assert_eq!(searches.update(Some("3")), ["3"]);
        assert_eq!(searches.abort(), NONE);
        searches.step(Some("1"));
        assert_eq!(searches.clear(), NONE);
    }

    /// By `search.start`, and by the prompt, which gives the search in
    /// progress up first.
    #[test]
    fn a_search_begun_over_another_begins_with_what_that_had_open() {
        for by_prompt in [false, true] {
            let mut searches = Searches::default();
            searches.start(Some("1"));
            if by_prompt {
                searches.trail.aborts += 1;
            }
            assert_eq!(searches.start(Some("2")), ["1", "2"], "{by_prompt}");
            assert_eq!(searches.update(Some("3")), ["1", "3"], "{by_prompt}");
            assert_eq!(searches.abort(), ["1"], "{by_prompt}");
        }
    }
}
