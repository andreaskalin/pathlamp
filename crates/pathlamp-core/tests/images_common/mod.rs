//! What the tests of a document's images in the core share: a client that shows
//! pictures and asks for its drawings once a turn, in a project of its own; the
//! image files there, made here; and a door that the reader of images stands at.

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use pathlamp_core::jobs::State;
use pathlamp_core::{Bitmap, CellPixels, Document, ImageStep, Ink, PictureLook, Session};
use pathlamp_layout::{Drawing, Drawings, DrawnId, Glyphs, images_in};
use pathlamp_model::Block;
use pathlamp_text::WidthOptions;
use serde_json::json;

/// What does not come within this never does.
pub const TIMEOUT: Duration = Duration::from_secs(20);

pub const CELL: (u16, u16) = (10, 20);

pub fn look((width, height): (u16, u16), ink: u8) -> PictureLook {
    PictureLook {
        cell: CellPixels { width, height },
        ink: Ink {
            red: ink,
            green: ink,
            blue: ink,
        },
    }
}

/// What the readers do, and at which files they wait.
#[derive(Default)]
struct Watched {
    /// Each step that began, in order.
    begun: Vec<(String, ImageStep)>,
    /// The files whose steps of a kind wait.
    held: Vec<(String, ImageStep)>,
}

/// Sees every step of the readers of images before a file is looked at, and
/// holds those it is told to until they are let go, at the latest when it is
/// dropped.
#[derive(Clone, Default)]
pub struct Door(Arc<(Mutex<Watched>, Condvar)>);

impl Door {
    /// What a reader does before each step.
    pub fn come(&self, file: &str, step: ImageStep) {
        let (watched, changed) = &*self.0;
        let mut watched = watched.lock().unwrap();
        watched.begun.push((file.to_owned(), step));
        changed.notify_all();
        let held = |w: &mut Watched| w.held.iter().any(|h| h.0 == file && h.1 == step);
        drop(changed.wait_while(watched, held).unwrap());
    }

    pub fn hold(&self, file: &str, step: ImageStep) {
        self.0.0.lock().unwrap().held.push((file.to_owned(), step));
    }

    pub fn let_go(&self, file: &str) {
        self.0.0.lock().unwrap().held.retain(|held| held.0 != file);
        self.0.1.notify_all();
    }

    pub fn let_all_go(&self) {
        self.0.0.lock().unwrap().held.clear();
        self.0.1.notify_all();
    }

    /// Waits until so many steps have begun.
    #[track_caller]
    pub fn wait_for(&self, count: usize) {
        let watched = self.0.0.lock().unwrap();
        let few = |w: &mut Watched| w.begun.len() < count;
        let (watched, waited) = self.0.1.wait_timeout_while(watched, TIMEOUT, few).unwrap();
        let begun = watched.begun.clone();
        drop(watched);
        assert!(!waited.timed_out(), "{count} steps: {begun:?}");
    }

    pub fn begun(&self) -> Vec<(String, ImageStep)> {
        self.0.0.lock().unwrap().begun.clone()
    }

    /// The files that a step of this kind began of, in order.
    pub fn of(&self, step: ImageStep) -> Vec<String> {
        let begun = self.begun().into_iter();
        begun.filter(|b| b.1 == step).map(|b| b.0).collect()
    }
}

pub struct Client {
    pub session: Session,
    pub document: Document,
    pub width: usize,
    pub on_screen: Vec<DrawnId>,
    pub door: Door,
    wakes: Receiver<()>,
    pub dir: tempfile::TempDir,
}

impl Drop for Client {
    fn drop(&mut self) {
        self.door.let_all_go();
    }
}

/// The size in cells of each drawing that is a picture, by its place.
pub type Sizes = BTreeMap<DrawnId, (u16, u16)>;

pub fn sizes(drawn: &Drawings) -> Sizes {
    let pictures = drawn.iter().filter_map(|(id, drawing)| match drawing {
        Drawing::Picture(size) => Some((id.clone(), (size.cols, size.rows))),
        Drawing::Text(_) => None,
    });
    pictures.collect()
}

impl Client {
    /// A client that shows the images of `text` in an area of forty rows, with
    /// these files beside it.
    pub fn of(text: &str, files: &[(&str, Vec<u8>)]) -> Client {
        let mut client = Client::blind(text, files);
        client.session.show_images(Some(40));
        client
    }

    /// One that shows pictures, but does not say that it shows images.
    pub fn blind(text: &str, files: &[(&str, Vec<u8>)]) -> Client {
        let dir = tempfile::Builder::new()
            .prefix("pathlamp-images-")
            .tempdir()
            .unwrap();
        for (name, bytes) in files {
            write(&dir.path().join(name), bytes);
        }
        let mut session = Session::new();
        let (woken, wakes) = channel();
        session.set_job_waker(move || {
            let _ = woken.send(());
        });
        let door = Door::default();
        let watched = door.clone();
        session.hold_images(move |file, step| watched.come(file, step));
        session.show_pictures(Some(look(CELL, 200)));
        let document = opened(&mut session, dir.path(), "a.md", text);
        Client {
            session,
            document,
            width: 82,
            on_screen: Vec::new(),
            door,
            wakes,
            dir,
        }
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn open(&mut self, name: &str, text: &str) {
        self.document = opened(&mut self.session, self.dir.path(), name, text);
    }

    pub fn reload(&mut self, text: &str) {
        std::fs::write(&self.document.path, text).unwrap();
        self.session.dispatch("doc.reload", json!({})).unwrap();
        self.document = self.session.current_plain().unwrap().clone();
    }

    pub fn set(&mut self, name: &str, value: bool) {
        let set = json!({"name": name, "value": value});
        self.session.dispatch("config.set", set).unwrap();
    }

    /// A turn of the client: the drawings, and whether one came or was started.
    #[track_caller]
    pub fn ask(&mut self) -> (Drawings, bool) {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        let on_screen = &self.on_screen;
        let given = session.drawings_at(document, self.width, measured, glyphs, on_screen, true);
        self.assert_kept();
        given
    }

    pub fn known(&mut self) -> Drawings {
        let (measured, glyphs) = (WidthOptions::default(), Glyphs::Unicode);
        let (session, document) = (&mut self.session, &self.document);
        session.known_drawings(document, self.width, measured, glyphs)
    }

    /// The drawings kept are those that are made anew now.
    #[track_caller]
    pub fn assert_kept(&mut self) {
        let known = self.known();
        let anew = self.session.drawings_anew(&self.document);
        assert_eq!(known, anew, "kept, and made anew");
    }

    /// Waits for the core to wake the loop, and collects what has ended.
    #[track_caller]
    pub fn wait(&mut self) {
        let woken = self.wakes.recv_timeout(TIMEOUT);
        assert!(woken.is_ok(), "nothing ends: {:?}", self.door.begun());
        self.session.collect_jobs();
    }

    /// The same, unless `done` says that there is nothing to wait for. For what
    /// the readers do, which wakes nobody.
    #[track_caller]
    pub fn wait_or(&mut self, done: impl Fn(&Client) -> bool) {
        let begun = Instant::now();
        while !done(self) {
            assert!(
                begun.elapsed() < TIMEOUT,
                "nothing: {:?}",
                self.door.begun()
            );
            if self.wakes.recv_timeout(Duration::from_millis(5)).is_ok() {
                self.session.collect_jobs();
                return;
            }
        }
    }

    /// Turns until `done` says so.
    #[track_caller]
    pub fn turn_until(&mut self, done: impl Fn(&Client, &Sizes) -> bool) -> Sizes {
        loop {
            let sizes = sizes(&self.ask().0);
            if done(self, &sizes) {
                return sizes;
            }
            self.wait();
        }
    }

    /// Turns until `done` says so, for what comes to be with no wake.
    #[track_caller]
    pub fn turn_until_it_is_so(&mut self, done: impl Fn(&Client) -> bool) {
        let begun = Instant::now();
        while !done(self) {
            assert!(begun.elapsed() < TIMEOUT, "never: {:?}", self.door.begun());
            self.ask();
            self.wakes.recv_timeout(Duration::from_millis(5)).ok();
            self.session.collect_jobs();
        }
    }

    /// Turns until nothing is under way. Not for one that hangs.
    #[track_caller]
    pub fn finish(&mut self) -> Sizes {
        loop {
            let (drawn, news) = self.ask();
            if !news && !self.session.drawings_under_way(&self.document) {
                return sizes(&drawn);
            }
            if self.running() > 0 {
                self.wait();
            }
        }
    }

    pub fn running(&self) -> usize {
        let jobs = self.session.jobs_as_known();
        let running = jobs.iter().filter(|(.., state)| *state == State::Running);
        running.count()
    }

    /// The images that may have a picture, with their files as written.
    pub fn images(&self) -> Vec<(DrawnId, String)> {
        fn of(blocks: &[Block], found: &mut Vec<(DrawnId, String)>) {
            for block in blocks {
                found.extend(images_in(block).map(|i| (i.id, i.target.to_owned())));
                of(&block.children, found);
            }
        }
        let mut found = Vec::new();
        of(&self.document.blocks, &mut found);
        found
    }

    /// The place of the first image of `file`.
    #[track_caller]
    pub fn at(&self, file: &str) -> DrawnId {
        let mut images = self.images().into_iter();
        let found = images.find(|(_, target)| target == file);
        found.unwrap_or_else(|| panic!("no image of {file}")).0
    }

    pub fn bitmap(&self, file: &str) -> Option<Arc<Bitmap>> {
        self.session.bitmap(&self.document, &self.at(file))
    }

    /// The bitmap as soon as the client has been given what is known.
    pub fn known_bitmap(&mut self, file: &str) -> Option<Arc<Bitmap>> {
        self.known();
        self.bitmap(file)
    }

    pub fn cannot(&self, file: &str) -> bool {
        self.session.cannot_be_drawn(&self.document, self.at(file))
    }

    /// The files whose images have a room now.
    pub fn drawn(&mut self) -> Vec<String> {
        let known = self.known();
        let images = self.images().into_iter();
        let drawn = images.filter(|(id, _)| known.contains_key(id));
        drawn.map(|(_, file)| file).collect()
    }
}

fn opened(session: &mut Session, dir: &Path, name: &str, text: &str) -> Document {
    let path = dir.join(name);
    write(&path, text.as_bytes());
    session.dispatch("doc.open", json!({"path": path})).unwrap();
    session.current_plain().unwrap().clone()
}

pub fn write(path: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

/// The markdown of an image of each of `files`, each a paragraph.
pub fn paragraphs<'a>(files: impl IntoIterator<Item = &'a str>) -> String {
    let files = files.into_iter();
    files.map(|file| format!("![{file}]({file})\n\n")).collect()
}

/// The width and the height in pixels that `bitmap` has.
pub fn pixels(bitmap: &Bitmap) -> (u32, u32) {
    let number = |at: usize| u32::from_be_bytes(bitmap.png[at..at + 4].try_into().unwrap());
    (number(16), number(20))
}

/// A PNG of grey pixels, `width` by `height`, which look like noise, so that a
/// bitmap of it has about as many bytes as its pixels have.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let mut rows = Vec::new();
    let mut noise = 1u32 + width * 31 + height;
    for _ in 0..height {
        rows.push(0);
        rows.extend((0..width).map(|_| {
            noise = noise.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (noise >> 16) as u8
        }));
    }
    let mut data = vec![0x78, 0x01];
    let parts = rows.chunks(65_535).count();
    for (n, part) in rows.chunks(65_535).enumerate() {
        data.push(u8::from(n + 1 == parts));
        let length = part.len() as u16;
        data.extend(length.to_le_bytes());
        data.extend((!length).to_le_bytes());
        data.extend(part);
    }
    let (a, b) = rows.iter().fold((1u32, 0u32), |(a, b), byte| {
        let a = (a + u32::from(*byte)) % 65_521;
        (a, (b + a) % 65_521)
    });
    data.extend((b << 16 | a).to_be_bytes());
    written(width, height, &data)
}

/// One whose header is right and whose pixels are not there.
pub fn damaged(width: u32, height: u32) -> Vec<u8> {
    written(width, height, b"no pixels")
}

fn written(width: u32, height: u32, data: &[u8]) -> Vec<u8> {
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = width.to_be_bytes().to_vec();
    header.extend(height.to_be_bytes());
    header.extend([8, 0, 0, 0, 0]);
    for (kind, data) in [(b"IHDR", &header[..]), (b"IDAT", data), (b"IEND", &[])] {
        png.extend((data.len() as u32).to_be_bytes());
        let from = png.len();
        png.extend(kind);
        png.extend(data);
        let sum = crc(&png[from..]);
        png.extend(sum.to_be_bytes());
    }
    png
}

fn crc(bytes: &[u8]) -> u32 {
    !bytes.iter().fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg())
        })
    })
}
