//! The images of a markdown document as pictures in the viewer (markdown 6,
//! images-in-the-terminal): real files, read and decoded by the core, on a
//! terminal that shows pictures. On any other, and where there is no picture to
//! have, an image is the text it was.

#[path = "../draw_common/mod.rs"]
mod draw_common;
#[path = "../drawn_search_common/mod.rs"]
mod drawn_search_common;
#[path = "../image_common/mod.rs"]
mod image_common;
#[path = "../mouse_select_common/mod.rs"]
mod mouse_select_common;
mod none;

use draw_common::mouse_common;

#[cfg(feature = "pictures")]
mod copy;
#[cfg(feature = "pictures")]
mod focus;
#[cfg(feature = "pictures")]
mod ink;
#[cfg(feature = "pictures")]
mod late;
#[cfg(feature = "pictures")]
mod links;
#[cfg(feature = "pictures")]
mod quiet;
#[cfg(feature = "pictures")]
mod refused;
#[cfg(feature = "pictures")]
mod search;
#[cfg(feature = "pictures")]
mod shown;
#[cfg(feature = "pictures")]
mod waiting;
#[cfg(feature = "pictures")]
mod walk;

#[cfg(feature = "pictures")]
/// `lines` with `first` before the first and `others` before the others.
fn inside(lines: &str, first: &str, others: &str) -> String {
    let lines = lines.lines().enumerate();
    lines
        .map(|(n, line)| format!("{}{line}\n", if n == 0 { first } else { others }))
        .collect()
}
