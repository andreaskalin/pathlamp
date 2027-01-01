//! What a worker does with the image files of a document: it opens each by
//! [`ImageRoot`], which says whether it may be, and has all it needs from that
//! one handle. Nothing here is done on the loop's thread, and nothing a file
//! has is told but its size and its picture.
//!
//! **One thread, and two more.** A read can wait for ever, for a mount that is
//! gone, and nothing can end it. So a job does not read itself: it has a thread
//! that does ([`Reader`]), and waits for it no longer than its patience for each
//! file. Then the job ends, and another may read what is left. The thread left
//! behind tells its answer if it ever has one. There is one thread for the images
//! of all documents, and [`MOST_HUNG`] are left behind at the most
//! ([`Readers`]). Which files they are at is known, and no other is sent there.
//! Two never decode at once: that may take 896 MiB.
//!
//! **A panic is of one file.** It is text, and the others are read.

use std::fs::{File, Metadata};
use std::io::{self, Read, Seek};
use std::ops::Deref;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use pathlamp_draw::{
    Bitmap, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE, NotDrawn, image_bitmap,
};
use pathlamp_fs::{ImageFile, ImageRoot, ImageShape, image_shape_in};
use pathlamp_platform::beneath::{Disk, Tree};
use pathlamp_platform::fs::{Identity, identity_of};
use pathlamp_platform::links::Node;
use pathlamp_platform::sight::Sight;

use super::ImageStep;
use super::images::Room;
use crate::commands::home_dir;
use crate::stream::{STDIN, place_of};

/// How long a job goes on to look at files when the size of one on the screen
/// is waited for, and when none is. Each job that ends may be a layout of the
/// document.
const LONGEST_ON_SCREEN: Duration = Duration::from_millis(50);
const LONGEST: Duration = Duration::from_millis(500);

/// How long the read of a file may take before it counts as one that never ends.
pub(super) const PATIENCE: Duration = Duration::from_secs(5);

/// How many threads are left behind before no more images are read.
const MOST_HUNG: usize = 3;

/// What a reader calls before it looks at a file; a test holds it.
pub(super) type Hold = Arc<dyn Fn(&str, ImageStep) + Send + Sync>;

/// A file as it was when it was read: another one, or the same with something
/// else in it, has another key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Key {
    path: PathBuf,
    bytes: u64,
    modified: Option<SystemTime>,
    identity: Option<Identity>,
}

impl Key {
    fn of(path: PathBuf, metadata: &Metadata) -> Key {
        Key {
            path,
            bytes: metadata.len(),
            modified: metadata.modified().ok(),
            identity: identity_of(metadata),
        }
    }
}

/// What was found of a file that has an image.
pub(super) struct Seen {
    pub(super) key: Key,
    pub(super) shape: ImageShape,
    /// Its picture for the room that was asked for, or why the decoder refuses
    /// it; `None` when none was asked for, or for a file of another shape.
    pub(super) picture: Option<Result<Arc<Bitmap>, NotDrawn>>,
}

/// What is to be found out of a file.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Wanted {
    /// Which it is, and its size.
    Size,
    /// That, and its picture for a room that is for an image of this shape.
    Picture { shape: ImageShape, room: Room },
}

/// Where the images of a document may be, found out by the first reader that
/// asks.
pub(super) struct Root {
    /// The path of the document.
    of: String,
    found: OnceLock<Option<ImageRoot>>,
}

impl Root {
    /// Whether it was found out that there is no such place.
    pub(super) fn is_nowhere(&self) -> bool {
        matches!(self.found.get(), Some(None))
    }

    pub(super) fn new(of: &str) -> Root {
        Root {
            of: of.to_owned(),
            found: OnceLock::new(),
        }
    }

    /// `None` too while the document leads away, in `sight`: it, or a directory
    /// above it, may have been replaced since it was opened, also after it was
    /// found out.
    fn get(&self, sight: &Sight) -> Option<&ImageRoot> {
        let own = Path::new(&self.of);
        if !self.is_in_no_file() && sight.leads_by_now(own).away().is_some() {
            return None;
        }
        self.found.get_or_init(|| self.find(home_dir())).as_ref()
    }

    /// Whether the document is what a pipe gave, which is taken to be in the
    /// working directory.
    fn is_in_no_file(&self) -> bool {
        self.of == STDIN || place_of(Path::new(&self.of)) != Path::new(&self.of)
    }

    /// `None` where no directory can be said to be the project's: without a
    /// known home directory one could be taken for it that has all of
    /// somebody's files.
    fn find(&self, home: Option<PathBuf>) -> Option<ImageRoot> {
        let home = home.filter(|home| home.is_absolute())?;
        let (cwd, own) = (std::env::current_dir().ok()?, Path::new(&self.of));
        let place = cwd.join(place_of(own));
        if self.is_in_no_file() {
            return ImageRoot::of(&InDirectory(&place), &place, &cwd, Some(&home));
        }
        ImageRoot::of(&Disk, &place, &cwd, Some(&home))
    }
}

/// The disk, with a document at a place where no file is: what a pipe gives,
/// which is taken to be in the working directory.
struct InDirectory<'a>(&'a Path);

impl Tree for InDirectory<'_> {
    fn real_path(&self, path: &Path) -> io::Result<PathBuf> {
        match (path.parent(), path.file_name()) {
            (Some(dir), Some(name)) if path == self.0 => Ok(Disk.real_path(dir)?.join(name)),
            _ => Disk.real_path(path),
        }
    }

    fn node(&self, path: &Path) -> io::Result<Node> {
        Disk.node(path)
    }

    fn open(&self, root: &Path, below: &Path) -> io::Result<File> {
        Disk.open(root, below)
    }
}

/// All that `file` has, unless that is more than an image may have: it can have
/// grown since it was looked at.
fn read(file: File) -> Option<Vec<u8>> {
    let most = MAX_IMAGE_BYTES as u64;
    let length = file.metadata().ok()?.len().min(most);
    let mut bytes = Vec::with_capacity(length as usize + 1);
    file.take(most + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= MAX_IMAGE_BYTES).then_some(bytes)
}

/// A thread that reads.
#[derive(Default)]
struct Reader {
    /// Where it was left behind, if it was.
    hung: OnceLock<Hung>,
    has_ended: AtomicBool,
}

/// Where a read did not end in time.
struct Hung {
    /// The place of the file in its batch.
    nth: usize,
    /// The path of the document.
    document: String,
    /// The file as the document names it; `None` when it was not found out yet
    /// where the document's files may be.
    file: Option<Arc<str>>,
}

/// What hangs of all documents: no more is read of it until that has ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Hanging(Vec<(String, Option<Arc<str>>)>);

impl Hanging {
    /// Those of the document at `path`.
    pub(super) fn of(&self, path: &str) -> Blocked {
        let own = self.0.iter().filter(|(document, _)| document == path);
        let own: Vec<_> = own.map(|(_, file)| file.clone()).collect();
        Blocked {
            all: self.0.len() >= MOST_HUNG || own.contains(&None),
            files: own.into_iter().flatten().collect(),
        }
    }
}

/// The files of a document of which none is read now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Blocked {
    all: bool,
    files: Vec<Arc<str>>,
}

impl Blocked {
    pub(super) fn has(&self, file: &str) -> bool {
        self.all || self.files.iter().any(|blocked| **blocked == *file)
    }
}

/// The threads that read images, of all documents.
#[derive(Default)]
pub(super) struct Readers {
    /// Those there may still be.
    threads: Vec<Arc<Reader>>,
    /// Held by the one that decodes.
    decoding: Arc<Mutex<()>>,
}

impl Readers {
    /// Those that have not ended.
    fn there(&self) -> impl Iterator<Item = &Arc<Reader>> {
        let threads = self.threads.iter();
        threads.filter(|reader| !reader.has_ended.load(Ordering::SeqCst))
    }

    /// Where those are that were left behind.
    pub(super) fn hanging(&self) -> Hanging {
        let hung = self.there().filter_map(|reader| reader.hung.get());
        Hanging(hung.map(|h| (h.document.clone(), h.file.clone())).collect())
    }

    /// Whether another may be started.
    pub(super) fn has_room(&self) -> bool {
        let is_left = |reader: &Arc<Reader>| reader.hung.get().is_some();
        self.there().all(is_left) && self.there().count() < MOST_HUNG
    }
}

/// What a batch needs of the session.
pub(super) struct Means {
    /// By which it is told whether the document leads away by now.
    pub(super) sight: Sight,
    pub(super) hold: Option<Hold>,
    pub(super) patience: Duration,
    /// Has the loop turn.
    pub(super) wake: Arc<dyn Fn() + Send + Sync>,
}

/// What a job is to read, and what it has found.
pub(super) struct Batch {
    root: Arc<Root>,
    means: Means,
    /// The files as the document names them, and what is wanted of each.
    files: Vec<(Arc<str>, Wanted)>,
    /// How many of them, the first ones, are on the screen.
    on_screen: usize,
    /// What there is of each, in the same order: `None` for what cannot be
    /// shown.
    found: Vec<OnceLock<Option<Seen>>>,
    reader: Arc<Reader>,
    decoding: Arc<Mutex<()>>,
    /// Whether nobody wants it any more.
    is_stopped: AtomicBool,
}

/// What a reader tells the job that waits for it.
enum Told {
    /// It has all it needs of a file, and goes on to the next.
    Read,
    /// The same, but it is to decode it, which has an end.
    Decodes,
}

/// A [`Batch`] that is wanted: without this its reader stops at the next file.
pub(super) struct Claim(Arc<Batch>);

impl Deref for Claim {
    type Target = Batch;

    fn deref(&self) -> &Batch {
        &self.0
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        self.0.is_stopped.store(true, Ordering::SeqCst);
    }
}

/// Ends a reader, also after a panic. One that was left behind has the loop take
/// its answer, or read what waited for its end.
struct End<'a>(&'a Batch);

impl Drop for End<'_> {
    fn drop(&mut self) {
        self.0.end();
    }
}

impl Wanted {
    fn step(&self) -> ImageStep {
        match self {
            Wanted::Size => ImageStep::Size,
            Wanted::Picture { .. } => ImageStep::Picture,
        }
    }
}

impl Batch {
    /// Has one of the `readers` for these `files`, of which the first ones are
    /// on the screen.
    pub(super) fn new(
        root: &Arc<Root>,
        files: Vec<(Arc<str>, Wanted)>,
        on_screen: usize,
        means: Means,
        readers: &mut Readers,
    ) -> Batch {
        let threads = &mut readers.threads;
        threads.retain(|reader| !reader.has_ended.load(Ordering::SeqCst));
        let reader = Arc::<Reader>::default();
        threads.push(Arc::clone(&reader));
        Batch {
            root: Arc::clone(root),
            means,
            found: files.iter().map(|_| OnceLock::new()).collect(),
            files,
            on_screen,
            reader,
            decoding: Arc::clone(&readers.decoding),
            is_stopped: AtomicBool::new(false),
        }
    }

    pub(super) fn claim(self: &Arc<Batch>) -> Claim {
        Claim(Arc::clone(self))
    }

    /// Each file with what is wanted of it, and what was found if anything was.
    pub(super) fn answers(
        &self,
    ) -> impl Iterator<Item = (&Arc<str>, &Wanted, Option<&Option<Seen>>)> {
        let all = self.files.iter().zip(&self.found);
        all.map(|((file, wanted), found)| (file, wanted, found.get()))
    }

    pub(super) fn file(&self, nth: usize) -> &Arc<str> {
        &self.files[nth].0
    }

    /// The place of the file that the reader was left behind with, if it was.
    pub(super) fn left_behind_at(&self) -> Option<usize> {
        self.reader.hung.get().map(|hung| hung.nth)
    }

    /// The place of the file whose read has not ended, if the reader was left
    /// behind with one.
    pub(super) fn hung(&self) -> Option<usize> {
        let nth = self.left_behind_at()?;
        // It can have read the last one, and not ended yet.
        self.found.get(nth)?.get().is_none().then_some(nth)
    }

    /// Leaves the reader behind, which has read so many of the files.
    pub(super) fn leave_behind(&self, read: usize) {
        // One that has read the last file is about to end.
        let file = self.files.get(read).map(|(file, _)| Arc::clone(file));
        let _ = self.reader.hung.set(Hung {
            nth: read,
            document: self.root.of.clone(),
            file: file.filter(|_| self.root.found.get().is_some()),
        });
    }

    /// The reader has ended.
    pub(super) fn end(&self) {
        self.reader.has_ended.store(true, Ordering::SeqCst);
        if self.left_behind_at().is_some() {
            (self.means.wake)();
        }
    }

    /// Whether no more answers will come.
    pub(super) fn has_ended(&self) -> bool {
        self.reader.has_ended.load(Ordering::SeqCst)
    }

    /// Has the files read by a thread, and waits for its end, or until a file
    /// takes too long.
    pub(super) fn attend(self: Arc<Batch>) {
        let (tell, told) = mpsc::channel();
        let batch = Arc::clone(&self);
        let thread = thread::spawn(move || {
            let _end = End(&batch);
            batch.read(&tell);
        });
        let mut read = 0;
        loop {
            match told.recv_timeout(self.means.patience) {
                Ok(Told::Read) => read += 1,
                // Without a limit: there is one on what it may decode.
                Ok(Told::Decodes) => while told.recv().is_ok() {},
                Err(RecvTimeoutError::Timeout) => {
                    self.leave_behind(read);
                    return;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        if let Err(panicked) = thread.join() {
            // It is that of the job as well, which fails.
            std::panic::resume_unwind(panicked);
        }
    }

    /// Whether the reader is to do no more than it has done.
    fn is_over(&self) -> bool {
        self.is_stopped.load(Ordering::SeqCst) || self.reader.hung.get().is_some()
    }

    /// Looks at one file after another, until it is over or has taken as long as
    /// it may; at those on the screen however long they take.
    fn read(&self, tell: &Sender<Told>) {
        let begun = Instant::now();
        let longest = match self.on_screen {
            0 => LONGEST,
            _ => LONGEST_ON_SCREEN,
        };
        // Found out before a file is: a document whose own directory hangs is not
        // to be taken for a file that does.
        let _ = catch_unwind(AssertUnwindSafe(|| {
            self.root.get(&self.means.sight).is_some()
        }));
        for (n, ((file, wanted), found)) in self.files.iter().zip(&self.found).enumerate() {
            let is_enough = n >= self.on_screen.max(1) && begun.elapsed() >= longest;
            if is_enough || self.is_over() {
                return;
            }
            let seen = catch_unwind(AssertUnwindSafe(|| {
                if let Some(hold) = &self.means.hold {
                    hold(file, wanted.step());
                }
                match wanted {
                    Wanted::Size => self.look_at(file).map(|(_, seen)| seen),
                    Wanted::Picture { shape, room } => self.decode(file, *shape, *room, tell),
                }
            }));
            // One that panics is no image that can be shown.
            let _ = found.set(seen.unwrap_or_default());
            // Nobody listens to one that was left behind.
            let _ = tell.send(Told::Read);
        }
    }

    /// Opens `file`, and has its size from its first bytes; `None` when it
    /// cannot be shown.
    fn look_at(&self, file: &str) -> Option<(File, Seen)> {
        let ImageFile { path, mut file } = self.root.get(&self.means.sight)?.open(&Disk, file)?;
        let metadata = file.metadata().ok()?;
        if metadata.len() > MAX_IMAGE_BYTES as u64 {
            return None;
        }
        let shape = image_shape_in(&mut file).ok()??;
        let (width, height) = shape.size;
        let pixels = u64::from(width) * u64::from(height);
        if pixels == 0 || pixels > MAX_IMAGE_PIXELS || width.max(height) > MAX_IMAGE_SIDE {
            return None;
        }
        let seen = Seen {
            key: Key::of(path, &metadata),
            shape,
            picture: None,
        };
        Some((file, seen))
    }

    /// Looks at `file`, and decodes it for `room` if it still has the `shape`
    /// that the room is for.
    fn decode(
        &self,
        file: &str,
        shape: ImageShape,
        room: Room,
        tell: &Sender<Told>,
    ) -> Option<Seen> {
        let (mut file, mut seen) = self.look_at(file)?;
        if seen.shape != shape {
            return Some(seen);
        }
        file.rewind().ok()?;
        let bytes = read(file)?;
        let _ = tell.send(Told::Decodes);
        let _one = self.decoding.lock().unwrap_or_else(PoisonError::into_inner);
        if self.is_stopped.load(Ordering::SeqCst) {
            return None;
        }
        let made = image_bitmap(&bytes, shape.turn, room.within, room.cell);
        seen.picture = Some(made.map(|made| {
            Arc::new(Bitmap {
                png: made.png,
                cols: room.cells.cols,
                rows: room.cells.rows,
            })
        }));
        Some(seen)
    }
}

#[cfg(test)]
mod tests {
    use pathlamp_draw::CellPixels;
    use pathlamp_platform::os::Os;
    use pathlamp_platform::sight::Look;

    use super::super::images::Frame;
    use super::*;

    #[test]
    fn without_a_known_home_directory_no_file_may_be_opened() {
        let root = Root::new("src/draw.rs");
        assert!(root.find(Some("/nowhere".into())).is_some());
        assert!(root.find(None).is_none());
        assert!(root.find(Some("nowhere".into())).is_none());
    }

    /// Decoding may take much of the memory there is. One that waits for its
    /// turn does nothing when nobody wants it any more.
    #[test]
    fn a_picture_is_decoded_when_no_other_is() {
        let dir = tempfile::tempdir().unwrap();
        let (document, image) = (dir.path().join("a.md"), dir.path().join("a.jpg"));
        std::fs::write(&document, "").unwrap();
        let jpeg = include_bytes!("../../../pathlamp-draw/tests/images/colour.jpg");
        std::fs::write(&image, jpeg).unwrap();
        let shape = image_shape_in(&mut File::open(&image).unwrap());
        let shape = shape.unwrap().unwrap();
        let cell = CellPixels {
            width: 10,
            height: 20,
        };
        let room = Frame { cell, rows: 40 }.room(shape.size, 80);
        let means = Means {
            sight: Sight::default(),
            hold: None,
            patience: PATIENCE,
            wake: Arc::new(|| {}),
        };
        let mut readers = Readers::default();
        let root = Arc::new(Root::new(document.to_str().unwrap()));
        let files = vec![("a.jpg".into(), Wanted::Picture { shape, room })];
        let batch = Arc::new(Batch::new(&root, files, 1, means, &mut readers));
        let other = readers.decoding.lock().unwrap();
        let (tell, told) = mpsc::channel();
        let reader = Arc::clone(&batch);
        let reader = thread::spawn(move || reader.read(&tell));
        assert!(matches!(told.recv(), Ok(Told::Decodes)));
        // Time enough for one that did not wait.
        thread::sleep(Duration::from_millis(50));
        drop(batch.claim());
        drop(other);
        reader.join().unwrap();
        assert!(batch.found[0].get().unwrap().is_none());
    }

    /// The tests run in the directory of the crate.
    #[test]
    fn what_a_pipe_gives_has_its_images_in_the_working_directory() {
        let opens = |document: &str| {
            let root = Root::new(document);
            let opens = |root: &ImageRoot| root.open(&Disk, "src/lib.rs").is_some();
            root.get(&Sight::default()).map(opens)
        };
        assert_eq!(opens("-"), Some(true));
        assert_eq!(opens("Cargo.toml"), Some(true));
        assert_eq!(opens("src/draw.rs"), Some(false), "from its own directory");
        assert_eq!(opens("no-such-file.md"), None);
        #[cfg(target_os = "linux")]
        assert_eq!(opens("/dev/fd/63"), Some(true));
    }

    /// What a look finds where every path is a link to another server, as the
    /// directory may be that a reader has gone to.
    struct Away;

    impl Look for Away {
        fn exists(&self, _: &Path) -> bool {
            true
        }

        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            Ok(path.to_path_buf())
        }

        fn node(&self, _: &Path) -> io::Result<Node> {
            Ok(Node::Link(r"\\srv\share".into()))
        }
    }

    /// No file of it can have been replaced, and the reader is in the working
    /// directory, wherever that is. Nothing outside the project there is opened.
    #[test]
    fn what_a_pipe_gives_is_not_taken_for_a_file_that_leads_away() {
        let image = include_bytes!("../../../pathlamp-draw/tests/images/colour.jpg");
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.jpg"), image).unwrap();
        // From the working directory to the top, and down again.
        let here = std::env::current_dir().unwrap();
        let up = "../".repeat(here.components().count() - 1);
        let outside = dir.path().join("a.jpg");
        let outside = outside.to_str().unwrap().trim_start_matches('/');
        let outside = format!("{up}{outside}");
        if cfg!(unix) {
            assert!(Path::new(&outside).is_file(), "{outside}");
        }

        let sight = Sight::new(Os::Windows, Arc::new(Away));
        let inside = "../pathlamp-draw/tests/images/colour.jpg";
        let opens = |document: &str| {
            let root = Root::new(document);
            [inside, &outside]
                .map(|file| (root.get(&sight)).map(|root| root.open(&Disk, file).is_some()))
        };
        assert_eq!(opens("-"), [Some(true), Some(false)]);
        assert_eq!(opens("Cargo.toml"), [None, None]);
    }
}
