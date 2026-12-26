//! A quoted field of many line breaks and doubled quotes is laid out in
//! time in proportion to its length.
//!
//! A timing test, so its file name ends in `_budget` and it runs alone
//! (`cargo xtask ci`).

#[path = "../../../test-support/in_turns.rs"]
mod in_turns;
#[path = "../../../test-support/thread_time.rs"]
mod thread_time;

mod csv_field_common;

use std::time::Duration;

use csv_field_common::laid_out;
use in_turns::in_turns;
use thread_time::thread_time;

const SHORT: usize = 500;
const TIMES: usize = 16;

/// Sixteen times the field may take this many times the time: half again
/// three times over, where a quadratic cost takes 256.
const MOST: u32 = 48;

fn time(part: &str, repeats: usize) -> Duration {
    let text = format!("k,wide\nb,\"{}\"\n", part.repeat(repeats));
    let (layout, took) = thread_time(|| laid_out("t.csv", &text, 80));
    assert!(layout.lines.len() > 2);
    took
}

#[test]
fn a_field_of_many_breaks_and_quotes_takes_time_in_proportion_to_its_length() {
    for part in [
        "word \"\"q\"\" more\n",
        "word \"\"q\"\" more\r\n",
        // No space in the source for the space a break is drawn as.
        "ab\ncd\n",
        "\"\"\n",
        "\n",
        "\"\"",
        "a\t\"\"中\r\n\r\n",
    ] {
        let times = in_turns(
            2,
            || [time(part, SHORT), time(part, SHORT * TIMES)],
            |&[short, long]| long < short * MOST,
        );
        let [short, long] = times.unwrap_or_else(|[short, long]| {
            panic!("{part:?}: {long:?} for {TIMES} times what takes {short:?}")
        });
        println!("{part:?}: {short:?}, {long:?}");
    }
}
