//! Guard (release 2, search-only-what-is-shown): over random texts,
//! searches and moves, search answers as a model that keeps the full list
//! of matches: the location, `wrapped`, the history and what
//! `search.matches` gives.

mod search_model;

use proptest::prelude::*;
use search_model::{ops, run, spans, texts};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn search_answers_as_a_full_list_would(
        source in texts(),
        ops in ops(),
        spans in spans(),
    ) {
        run(&source, &ops, &spans, false);
    }
}
