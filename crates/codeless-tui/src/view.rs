//! The view: what a client shows, and the `view.*` commands on it.
//!
//! View state belongs to the client (`docs/architecture.md`, "Views and
//! clients"), but the view commands are dispatched by the session like
//! every other command, so the state lives in a registry slot of type
//! [`ViewState`] that [`register`] inserts. It starts detached: until a
//! client attaches with its size, every view command is error `1006`,
//! kind `view.no_client` (as under `codeless run`).
//!
//! [`render`] is the one renderer: the terminal client and the virtual
//! client both draw its buffer, and `view.render` returns its text.

use codeless_core::command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A client's size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub width: u16,
    pub height: u16,
}

/// The view of the client attached to the session.
#[derive(Debug, Default)]
pub struct ViewState {
    /// The attached client's size; `None` while no client is attached.
    size: Option<Size>,
    /// PLACEHOLDER: the lines the view shows, one per screen row, until
    /// the document view (tui milestone 1, `document-view`) shows the
    /// current document's layout instead.
    text: Vec<String>,
}

impl ViewState {
    /// The attached client's size, or `None` when there is no client.
    pub fn size(&self) -> Option<Size> {
        self.size
    }

    /// Attaches a client of `size`, or changes the size of the attached
    /// one.
    pub fn attach(&mut self, size: Size) {
        self.size = Some(size);
    }

    /// PLACEHOLDER until `document-view`: sets the lines the view shows.
    pub fn set_text(&mut self, lines: Vec<String>) {
        self.text = lines;
    }

    /// The attached client's size, or error `1006` for a view command.
    fn client_size(&self) -> Result<Size, Error> {
        self.size.ok_or_else(|| {
            Error::no_client(
                "view.no_client",
                "no client is attached to this session: view commands need one",
            )
        })
    }
}

/// Renders the view at `size`. Pure: the same state gives the same
/// buffer, whichever client draws it.
pub fn render(view: &ViewState, size: Size) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, size.width, size.height));
    for (y, line) in (0..size.height).zip(&view.text) {
        buffer.set_stringn(0, y, line, usize::from(size.width), Style::default());
    }
    buffer
}

/// The text of each row of `buffer`, trailing blanks trimmed.
pub fn text_lines(buffer: &Buffer) -> Vec<String> {
    let area = buffer.area;
    (area.top()..area.bottom())
        .map(|y| {
            let line: String = (area.left()..area.right())
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            line.trim_end_matches(' ').to_owned()
        })
        .collect()
}

#[derive(Deserialize, JsonSchema)]
struct NoParams {}

#[derive(Serialize, JsonSchema)]
struct RenderResult {
    /// The screen, one string per row from the top, trailing blanks
    /// trimmed.
    lines: Vec<String>,
}

/// Inserts the detached [`ViewState`] and registers the view commands.
/// A client passes this to `Session::with_extensions`.
pub fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(ViewState::default())?;
    registry.register_with_state(
        CommandSpec::new(
            "view.render",
            Layer::View,
            Stability::Unstable,
            "Returns the attached client's screen as text: one line per row, \
             trailing blanks trimmed. Error 1006 (view.no_client) when no \
             client is attached.",
        ),
        |view: &mut ViewState, _: NoParams| {
            let size = view.client_size()?;
            Ok::<_, Error>(RenderResult {
                lines: text_lines(&render(view, size)),
            })
        },
    )
}
