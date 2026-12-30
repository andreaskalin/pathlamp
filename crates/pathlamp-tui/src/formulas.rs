//! The formulas and images of a markdown document as pictures: what they are
//! made for, and those the terminal is given.
//!
//! The core draws the formulas, in the ink and for the cells the client says
//! ([`tell`], `Session::show_pictures`), with the diagrams
//! ([`crate::drawings`]), and reads the images for the height of the document
//! area (`Session::show_images`). The layout has a room for each. The core gives a
//! PNG, and a terminal knows a picture by an id of its own, so each bitmap is
//! made a [`Picture`] once and kept while it may be seen again
//! ([`refresh`]): one made anew would be sent anew.
//!
//! **The ink** is the colour the theme has for a formula if that is one in
//! RGB. What a named colour looks like the terminal decides, so for one the
//! ink is the terminal's own colour of text, or a grey that suits the
//! background while the terminal has not told it. The front end says what the
//! terminal has answered ([`ViewState::set_terminal`]) before anything asks
//! for drawings, so the turn of an answer starts the pictures.
//!
//! **Never an old one.** With another size of a cell everything kept is
//! dropped, and with another ink all but the pictures of images, and nothing is
//! asked of a session that has not been told yet: a room is empty rather than of
//! another colour.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use pathlamp_core::{Bitmap, CellPixels, Document, Drawable, Edition, Ink, PictureLook, Session};
use pathlamp_layout::{Drawing, DrawnId, PictureSize};
use pathlamp_term::pictures::Picture;
use pathlamp_term::query::Rgb;
use pathlamp_term::{Background, CellSize};
use pathlamp_theme::Color;

use crate::view::{ViewState, view_state};

/// The inks where the terminal does not tell the colour of its text, on a
/// dark background and on a light one.
const LIGHT_GREY: Ink = Ink {
    red: 0xd0,
    green: 0xd0,
    blue: 0xd0,
};
const DARK_GREY: Ink = Ink {
    red: 0x30,
    green: 0x30,
    blue: 0x30,
};

/// What of the client's terminal pictures are made for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Terminal {
    /// The size of a cell where pictures are shown.
    pub(crate) cell: Option<CellSize>,
    /// The colour of text without one, if it has told it.
    pub(crate) foreground: Option<Rgb>,
    pub(crate) background: Background,
    /// Whether colours are drawn at all.
    pub(crate) coloured: bool,
}

/// The picture there is of a formula of a document, as a test gives it.
type Given = Arc<dyn Fn(&Document, &DrawnId) -> Option<Picture> + Send + Sync>;

/// What a view knows of the pictures of formulas and images.
#[derive(Default)]
pub(crate) struct Formulas {
    /// `None` while no client has told.
    terminal: Option<Terminal>,
    /// What the session makes them for, as it was told last.
    told: Option<PictureLook>,
    /// The height it was told that images are shown in; `None` for no images.
    rows: Option<u16>,
    /// The pictures on the screen or near it.
    kept: HashMap<DrawnId, Kept>,
    given: Option<Given>,
}

/// The picture of a formula or an image.
#[derive(Clone)]
struct Kept {
    /// The text it is in.
    of: Edition,
    /// Whether it is that of an image, which depends on no ink.
    is_image: bool,
    drawn: Drawn,
    picture: Picture,
}

/// The bytes at each end of a PNG that its hash is made of. The last ones have
/// the sums of all that is before them, and a photograph has megabytes.
const HASHED: usize = 4096;

/// What a picture is made of, to look for the picture by: two are equal when
/// all their bytes are. The hash is made once, with this, so that no frame
/// goes through the bytes of all that it shows.
#[derive(Clone)]
struct Drawn {
    bitmap: Arc<Bitmap>,
    hash: u64,
}

impl Drawn {
    fn new(bitmap: Arc<Bitmap>) -> Drawn {
        let mut hasher = DefaultHasher::new();
        let png = &bitmap.png;
        let ends = [
            &png[..png.len().min(HASHED)],
            &png[png.len().saturating_sub(HASHED)..],
        ];
        (ends, png.len(), bitmap.cols, bitmap.rows).hash(&mut hasher);
        let hash = hasher.finish();
        Drawn { bitmap, hash }
    }

    fn is(&self, bitmap: &Arc<Bitmap>) -> bool {
        Arc::ptr_eq(&self.bitmap, bitmap)
    }
}

impl PartialEq for Drawn {
    fn eq(&self, other: &Drawn) -> bool {
        self.is(&other.bitmap) || (self.hash == other.hash && self.bitmap == other.bitmap)
    }
}

impl Eq for Drawn {}

impl Hash for Drawn {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.hash.hash(state);
    }
}

impl Formulas {
    /// Drops the pictures that are not for `look`, which is another than the
    /// session was told: all with another size of a cell, and with another ink
    /// those of formulas.
    fn keep_for(&mut self, look: Option<PictureLook>) {
        let cell = |look: Option<PictureLook>| look.map(|look| look.cell);
        let is_same_cell = look.is_some() && cell(look) == cell(self.told);
        self.kept.retain(|_, kept| is_same_cell && kept.is_image);
    }
}

/// A room in the layout, on the screen or near it.
struct Near {
    id: DrawnId,
    size: PictureSize,
    is_seen: bool,
}

fn size_of(bitmap: &Bitmap) -> PictureSize {
    PictureSize {
        cols: bitmap.cols,
        rows: bitmap.rows,
    }
}

impl ViewState {
    /// Has the pictures be for `terminal` from now on.
    pub(crate) fn set_terminal(&mut self, terminal: Terminal) {
        self.formulas.terminal = Some(terminal);
    }

    /// Gives each formula of a document the picture that stands in its room,
    /// where `of` has one, the same each time it is asked, in the place of
    /// those that are drawn. The size of the room is the session's to say
    /// (`Session::set_pictures`); the room of a formula without a picture is
    /// empty. For the tests.
    #[doc(hidden)]
    pub fn set_pictures(
        &mut self,
        of: impl Fn(&Document, &DrawnId) -> Option<Picture> + Send + Sync + 'static,
    ) {
        self.formulas.given = Some(Arc::new(of));
    }

    /// The picture there is of the drawing `id` of the document in the
    /// document area. Public for a test that times it.
    #[doc(hidden)]
    pub fn picture_of(&self, id: &DrawnId) -> Option<Picture> {
        if let Some(given) = &self.formulas.given {
            return given(&*self.area().document_shown()?, id);
        }
        let of = self.area().edition()?;
        let kept = self.formulas.kept.get(id)?;
        (kept.of == of).then(|| kept.picture.clone())
    }

    /// What pictures are to be made for now; `None` when the terminal shows
    /// none.
    fn picture_look(&self) -> Option<PictureLook> {
        let terminal = self.formulas.terminal?;
        let CellSize { width, height } = terminal.cell?;
        let ink = match self.theme.resolve("math.block").fg {
            Some(Color::Rgb(red, green, blue)) if terminal.coloured => Ink { red, green, blue },
            _ => match (terminal.foreground, terminal.background) {
                (Some(Rgb { r, g, b }), _) => Ink {
                    red: r,
                    green: g,
                    blue: b,
                },
                (None, Background::Dark) => LIGHT_GREY,
                (None, Background::Light) => DARK_GREY,
            },
        };
        Some(PictureLook {
            cell: CellPixels { width, height },
            ink,
        })
    }

    /// The rooms with a row on the screen, or less than a screen above or
    /// below it, and the pictures within such rows.
    fn rooms_near(&self) -> Vec<Near> {
        let area = self.area();
        let rows = self.doc_rows().unwrap_or(0);
        let screen = area.top..area.top + rows;
        let first = area.top.saturating_sub(rows);
        let lines = area.layout.lines.iter().enumerate();
        let mut near: Vec<Near> = Vec::new();
        for (index, line) in lines.skip(first).take(screen.end + rows - first) {
            let is_seen = screen.contains(&index);
            let room = line.picture.iter().map(|on| &on.of);
            for id in room.chain(line.inline.iter().map(|on| &on.of)) {
                // The rows of a room follow each other.
                if let Some(last) = near.last_mut().filter(|last| last.id == *id) {
                    last.is_seen |= is_seen;
                } else if let Some(Drawing::Picture(size)) = area.options.drawings.get(id) {
                    near.push(Near {
                        id: id.clone(),
                        size: *size,
                        is_seen,
                    });
                }
            }
        }
        near
    }
}

/// Tells the session what pictures are to be made for, and how high the area is
/// that shows images, before it is asked for drawings. Of another ink or size of
/// a cell than before, or of none, no picture made before is shown, but for
/// those of images with another ink.
pub(crate) fn tell(session: &mut Session) {
    let view = view_state(session);
    let look = view.picture_look();
    let rows = look.and(view.doc_rows().ok());
    let rows = rows.map(|rows| u16::try_from(rows).unwrap_or(u16::MAX));
    let is_as_told = (view.formulas.told == look, view.formulas.rows == rows);
    if !is_as_told.0 {
        view.formulas.keep_for(look);
        view.formulas.told = look;
        session.show_pictures(look);
    }
    if !is_as_told.1 {
        view_state(session).formulas.rows = rows;
        session.show_images(rows);
    }
}

/// Takes the pictures for the next frame. The session is asked for those on
/// the screen each time, since one that it did not have can come with no
/// other change. Where it has none, for a text that it has no more or because
/// it does not keep them all, the one shown before stays. Those less than a
/// screen away are kept, so that a scroll there and back sends nothing.
/// Public for a test that times it.
#[doc(hidden)]
pub fn refresh(session: &mut Session) {
    let view = view_state(session);
    let look = view.picture_look();
    // A session not told yet has only those for what was before.
    if look != view.formulas.told {
        view.formulas.keep_for(look);
        return;
    }
    let had = std::mem::take(&mut view.formulas.kept);
    let Some(look) = look else {
        return;
    };
    let area = view.area();
    let Some((document, of)) = area.document_shown().zip(area.edition()) else {
        return;
    };
    let mut kept = HashMap::with_capacity(had.len());
    // The pictures by what they are, once there is one that is not known by
    // its formula.
    let mut pictures: Option<HashMap<Drawn, Picture>> = None;
    for Near { id, size, is_seen } in view.rooms_near() {
        let before = had.get(&id).filter(|kept| kept.of == of);
        let bitmap = is_seen.then(|| session.bitmap(&document, &id)).flatten();
        let made = match (bitmap, before) {
            (None, _) => before
                .filter(|kept| size_of(&kept.drawn.bitmap) == size)
                .cloned(),
            (Some(bitmap), Some(before)) if before.drawn.is(&bitmap) => Some(before.clone()),
            (Some(bitmap), _) => {
                // The same formula twice, or in the text before, or drawn again.
                let pictures = pictures.get_or_insert_with(|| {
                    let had = had.values();
                    had.map(|kept| (kept.drawn.clone(), kept.picture.clone()))
                        .collect()
                });
                let drawn = Drawn::new(bitmap);
                let same = pictures.entry(drawn.clone());
                let picture = same.or_insert_with(|| new_picture(&drawn.bitmap, look.cell));
                let picture = picture.clone();
                let kind = pathlamp_core::drawable(&document, id.clone());
                Some(Kept {
                    of,
                    is_image: kind == Some(Drawable::Image),
                    drawn,
                    picture,
                })
            }
        };
        if let Some(made) = made {
            kept.entry(id).or_insert(made);
        }
    }
    view_state(session).formulas.kept = kept;
}

/// `bitmap`, made for cells of `cell`, as a picture the terminal has not had.
fn new_picture(bitmap: &Bitmap, cell: CellPixels) -> Picture {
    let pixels = |cells: u16, each: u16| u32::from(cells) * u32::from(each);
    Picture::shared(
        Arc::clone(&bitmap.png),
        pixels(bitmap.cols, cell.width),
        pixels(bitmap.rows, cell.height),
    )
}

#[cfg(test)]
mod tests {
    use pathlamp_term::ColorDepth;
    use pathlamp_theme::Theme;

    use super::*;

    const TOLD: Rgb = Rgb { r: 1, g: 2, b: 3 };

    /// The ink where a formula is of `class` and the terminal has told
    /// [`TOLD`].
    fn ink(class: &str, coloured: bool) -> Ink {
        let theme = format!("[classes.\"math.block\"]\n{class}\n");
        let mut view = ViewState::default();
        view.set_theme(Theme::from_toml(&theme).unwrap());
        view.set_terminal(Terminal {
            cell: Some(CellSize {
                width: 9,
                height: 17,
            }),
            foreground: Some(TOLD),
            background: Background::Dark,
            coloured,
        });
        view.picture_look().unwrap().ink
    }

    const TOLD_INK: Ink = Ink {
        red: 1,
        green: 2,
        blue: 3,
    };

    /// As good as never, but then a formula would be shown as another.
    #[test]
    fn two_drawings_with_the_same_hash_and_other_bytes_are_two() {
        let drawn = |byte| {
            let png = vec![byte; 9].into();
            let (cols, rows) = (3, 1);
            let drawn = Drawn::new(Arc::new(Bitmap { png, cols, rows }));
            Drawn { hash: 1, ..drawn }
        };
        assert!(drawn(1) == drawn(1), "however often it was drawn");
        let places = HashMap::from([(drawn(1), "one"), (drawn(2), "two")]);
        assert_eq!(places.get(&drawn(1)), Some(&"one"));
        assert_eq!(places.get(&drawn(2)), Some(&"two"));
        assert_eq!(places.get(&drawn(3)), None);
    }

    /// What it looks like the terminal decides, as with a name.
    #[test]
    fn a_colour_of_the_palette_is_the_terminals_own_ink() {
        assert_eq!(ink("fg = \"indexed:208\"", true), TOLD_INK);
    }

    #[test]
    fn without_colours_the_ink_is_the_terminals_own() {
        let rgb = Ink {
            red: 0x40,
            green: 0x50,
            blue: 0x60,
        };
        assert_eq!(ink("fg = \"#405060\"", true), rgb);
        assert_eq!(ink("fg = \"#405060\"", false), TOLD_INK);
        let caps = pathlamp_term::detect(&|_| None, &Default::default()).caps;
        let client = crate::Client::new_virtual(pathlamp_term::Caps {
            color: ColorDepth::None,
            ..caps
        });
        assert!(!client.picture_terminal().coloured);
    }
}

#[cfg(all(test, feature = "pictures"))]
mod kept {
    use std::path::PathBuf;

    use pathlamp_layout::Glyphs;
    use pathlamp_term::{Caps, Images, detect};
    use serde_json::{Value, json};

    use super::*;
    use crate::view::{render, render_screen};
    use crate::{Client, Event, EventLoop, Size, Viewing};

    const SIZE: Size = Size {
        width: 80,
        height: 12,
    };

    struct Viewer {
        view: EventLoop,
        path: PathBuf,
        _dir: tempfile::TempDir,
    }

    fn caps(height: u16) -> Caps {
        let cell = CellSize { width: 9, height };
        Caps {
            images: Images::Kitty,
            cell_size: Some(cell),
            ..detect(&|_| None, &Default::default()).caps
        }
    }

    /// `count` different formulas, each after a paragraph.
    fn many(count: usize) -> String {
        let one = |n| format!("Above{n}.\n\n$$\n\\frac{{a_{{{n}}}}}{{b}}\n$$\n\n");
        (1..=count).map(one).collect()
    }

    impl Viewer {
        /// A viewer of `text` that has drawn all it draws.
        fn new(text: &str) -> Viewer {
            let dir = tempfile::tempdir().unwrap();
            std::fs::create_dir(dir.path().join(".git")).unwrap();
            let path = dir.path().canonicalize().unwrap().join("doc.md");
            std::fs::write(&path, text).unwrap();
            let mut session = Session::with_extensions(&[crate::register]);
            session.set_cache_dir(None);
            let client = Client::new_virtual(caps(17));
            let mut view = EventLoop::new(session, client, SIZE);
            view.open(path.to_str().unwrap(), Glyphs::Unicode).unwrap();
            view.draw().unwrap();
            let mut viewer = Viewer {
                view,
                path,
                _dir: dir,
            };
            viewer.settle();
            viewer
        }

        fn settle(&mut self) {
            let mut quiet = 0;
            while quiet < 2 {
                let jobs = self.view.session_mut().jobs_as_known();
                let runs = |state: &_| *state == pathlamp_core::jobs::State::Running;
                if jobs.iter().any(|(.., state)| runs(state)) {
                    self.view.turn().unwrap();
                    quiet = 0;
                } else {
                    self.run("view.info", json!({}));
                    quiet += 1;
                }
            }
        }

        #[track_caller]
        fn run(&mut self, method: &str, params: Value) {
            let (reply, answer) = std::sync::mpsc::channel();
            let command = Event::Command {
                method: method.into(),
                params,
                reply: Some(reply),
            };
            self.view.sender().send(command).unwrap();
            self.view.turn().unwrap();
            answer.recv().unwrap().unwrap();
        }

        fn size(&mut self) -> Size {
            self.view.view_mut().size().unwrap()
        }

        fn shown(&mut self) -> Vec<Picture> {
            let size = self.size();
            let screen = render_screen(self.view.view_mut(), size);
            let shown = screen.pictures().iter();
            shown.map(|one| one.picture.clone()).collect()
        }

        fn has_source(&mut self) -> bool {
            let size = self.size();
            let buffer = render(self.view.view_mut(), size);
            let text: String = buffer.content.iter().map(|cell| cell.symbol()).collect();
            text.contains("frac")
        }

        /// How many formulas on the screen have a room and no picture.
        fn empty_rooms(&mut self) -> usize {
            let size = self.size();
            render_screen(self.view.view_mut(), size);
            let view = self.view.view_mut();
            let mut rooms = view.rooms_near();
            rooms.retain(|room| room.is_seen && view.picture_of(&room.id).is_none());
            rooms.len()
        }

        /// The first row of the document area.
        fn top_row(&mut self) -> String {
            let area = self.view.view_mut().area();
            let runs = area.layout.lines[area.top].runs.iter();
            runs.map(|run| run.text.as_str()).collect()
        }

        /// The document becomes `text` while the directory pane has the
        /// focus, so the old text stays.
        fn reload_beside_a_pane(&mut self, text: &str) {
            self.run("pane.focus", json!({"name": "dir"}));
            self.reload(text);
        }

        fn reload(&mut self, text: &str) {
            std::fs::write(&self.path, text).unwrap();
            let path = self.path.clone();
            self.run("doc.reload", json!({"path": path}));
            self.settle();
        }
    }

    #[test]
    fn a_picture_stays_while_the_session_does_not_have_it() {
        let mut viewer = Viewer::new(&many(3));
        let shown = viewer.shown();
        assert!(!shown.is_empty());
        viewer.view.session_mut().withhold_bitmaps(true);
        viewer.run("view.redraw", json!({}));
        assert_eq!(viewer.shown(), shown);
    }

    #[test]
    fn the_old_text_beside_a_pane_keeps_its_pictures() {
        let mut viewer = Viewer::new(&many(3));
        viewer.run("pane.toggle", json!({"name": "dir"}));
        let shown = viewer.shown();
        assert!(!shown.is_empty());
        viewer.reload_beside_a_pane("gone\n");
        assert_eq!(viewer.shown(), shown);
        viewer.run("pane.focus", json!({"name": "document"}));
        assert_eq!(viewer.shown(), []);
    }

    /// The session draws no formula of a text it has no more, so an empty
    /// room would stay empty.
    #[test]
    fn the_old_text_beside_a_pane_shows_its_source_for_another_cell_size() {
        let mut viewer = Viewer::new(&many(3));
        viewer.run("pane.toggle", json!({"name": "dir"}));
        viewer.reload_beside_a_pane("gone\n");
        assert!(!viewer.has_source(), "the premise");
        let client = viewer.view.front_end_mut();
        client.set_virtual_terminal(caps(20), None);
        viewer.run("view.redraw", json!({}));
        assert_eq!(viewer.shown(), []);
        assert!(viewer.has_source());
    }

    /// The window is made higher: there is no picture of the formulas that
    /// were far below, and none will come. The text on the screen stays.
    #[test]
    fn the_old_text_beside_a_pane_has_no_empty_room_in_a_higher_window() {
        let mut viewer = Viewer::new(&many(30));
        viewer.run("view.goto", json!({"target": "line", "value": 61}));
        viewer.run("pane.toggle", json!({"name": "dir"}));
        viewer.settle();
        let (top, shown) = (viewer.top_row(), viewer.shown());
        assert!(!shown.is_empty());
        viewer.reload_beside_a_pane("gone\n");
        assert_eq!((viewer.top_row(), viewer.shown()), (top.clone(), shown));
        viewer.run("view.resize", json!({"width": 80, "height": 50}));
        viewer.settle();
        assert_eq!(viewer.empty_rooms(), 0);
        assert!(viewer.has_source());
        assert_eq!(viewer.top_row(), top);
    }

    /// The text is another one before a picture of it was on the screen.
    #[test]
    fn the_old_text_beside_a_pane_shows_its_source_if_no_picture_came() {
        let mut viewer = Viewer::new("nothing\n");
        viewer.run("pane.toggle", json!({"name": "dir"}));
        viewer.run("pane.focus", json!({"name": "document"}));
        viewer.view.session_mut().withhold_bitmaps(true);
        viewer.reload(&many(3));
        assert!(viewer.empty_rooms() > 0, "the premise");
        viewer.reload_beside_a_pane("gone\n");
        assert_eq!(viewer.empty_rooms(), 0);
        assert!(viewer.has_source());
    }

    /// The terminal answers after the turn has asked for drawings and before
    /// the frame: that frame shows no picture made for what was before.
    #[test]
    fn an_answer_just_before_a_frame_leaves_no_picture_of_another_ink() {
        let mut viewer = Viewer::new(&many(3));
        let before = viewer.shown();
        assert!(!before.is_empty());
        let client = viewer.view.front_end_mut();
        client.set_virtual_terminal(caps(17), Some(Rgb { r: 1, g: 2, b: 3 }));
        viewer.view.draw().unwrap();
        assert_eq!(viewer.shown(), []);
        viewer.run("view.redraw", json!({}));
        viewer.settle();
        let after = viewer.shown();
        assert_eq!(after.len(), before.len());
        assert!(after.iter().all(|picture| !before.contains(picture)));
    }

    /// The two formulas, which are as large, change places, so there are rooms
    /// for them at once; the session does not have the pictures.
    #[test]
    fn a_new_text_does_not_get_the_pictures_of_the_one_before() {
        let mut viewer = Viewer::new("$$\na\n$$\n\n$$\nc\n$$\n");
        assert_eq!(viewer.shown().len(), 2);
        viewer.view.session_mut().withhold_bitmaps(true);
        viewer.reload("$$\nc\n$$\n\n$$\na\n$$\n");
        assert_eq!(viewer.empty_rooms(), 2);
        assert_eq!(viewer.shown(), []);
    }

    /// The new text is in the document area before the pictures are taken for
    /// it, and its formulas have the names of those before.
    #[test]
    fn a_formula_of_a_new_text_does_not_have_the_picture_of_the_one_before() {
        let mut viewer = Viewer::new("$$\na\n$$\n");
        let id: DrawnId = "b1".into();
        assert!(viewer.view.view_mut().picture_of(&id).is_some());
        std::fs::write(&viewer.path, "$$\nc\n$$\n").unwrap();
        let session = viewer.view.session_mut();
        let path = json!({"path": viewer.path});
        session.dispatch("doc.reload", path).unwrap();
        crate::view::follow(session);
        let view = viewer.view.view_mut();
        assert!(!view.formulas.kept.is_empty(), "the premise");
        assert_eq!(view.picture_of(&id), None);
    }

    /// Those near the screen are the ones the session is asked for.
    #[test]
    fn a_picture_within_a_line_is_asked_for_as_one_in_a_room() {
        let mut viewer = Viewer::new("so $x$ is\n\n| a |\n|---|\n| $x$ |\n");
        assert_eq!(viewer.empty_rooms(), 0);
        let size = pathlamp_layout::PictureSize { cols: 3, rows: 1 };
        let session = viewer.view.session_mut();
        session.set_pictures_in_lines(move |_| Some(size));
        viewer.run("view.redraw", json!({}));
        assert_eq!(viewer.empty_rooms(), 2);
    }

    #[test]
    fn no_more_is_kept_than_the_screen_and_one_each_way() {
        let mut viewer = Viewer::new(&many(60));
        for _ in 0..20 {
            viewer.run("view.scroll", json!({"unit": "page", "count": 1}));
            let view = viewer.view.view_mut();
            let near: Vec<DrawnId> = view.rooms_near().into_iter().map(|near| near.id).collect();
            let kept = &view.formulas.kept;
            assert!(!kept.is_empty());
            // Ten rows a screen, and each formula has at least four.
            assert!(kept.len() <= 9, "{}", kept.len());
            assert!(kept.keys().all(|id| near.contains(id)));
        }
    }
}
