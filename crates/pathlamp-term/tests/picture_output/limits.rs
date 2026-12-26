//! What the terminal keeps of the pictures, counted as it counts, and a
//! cell size that is none.

use pathlamp_term::CellSize;

use crate::bench::{Bench, picture, whole};

#[test]
fn a_cell_without_a_width_or_a_height_shows_nothing() {
    for (width, height) in [(0, 20), (10, 0), (0, 0)] {
        let mut bench = Bench::new();
        bench.caps.cell_size = Some(CellSize { width, height });
        let bytes = bench.show(&[whole(&picture(10, 5, 900), 0, 2)]);
        assert!(!bytes.contains("\x1b_G"), "{width}x{height}: {bytes:?}");
    }
}
