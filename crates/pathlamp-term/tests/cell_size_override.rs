//! A cell size with a zero, which only an override can give, is none:
//! nothing can be measured in such cells.

use pathlamp_term::{CellSize, Overrides, Source, detect};

fn overridden(width: u16, height: u16) -> (Option<CellSize>, Source) {
    let overrides = Overrides {
        cell_size: Some(CellSize { width, height }),
        ..Overrides::default()
    };
    let report = detect(&|_| None, &overrides);
    (report.caps.cell_size, report.sources.cell_size)
}

#[test]
fn a_cell_size_with_a_zero_is_no_cell_size() {
    let nothing = detect(&|_| None, &Overrides::default());
    let default = (nothing.caps.cell_size, nothing.sources.cell_size);
    for (width, height) in [(0, 20), (10, 0), (0, 0)] {
        assert_eq!(overridden(width, height), default, "{width}x{height}");
    }
    // The control.
    let size = CellSize {
        width: 1,
        height: 1,
    };
    assert_eq!(overridden(1, 1), (Some(size), Source::Override));
}
