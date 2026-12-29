//! What a worker does with the image files of a document: it opens each by
//! [`ImageRoot`], which says whether it may be, and has all it needs from that
//! one handle. Nothing here is done on the loop's thread, and nothing a file
//! has is told but its size and its picture.

use std::fs::{File, Metadata};
use std::io::{self, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant, SystemTime};

use pathlamp_draw::{
    Bitmap, MAX_IMAGE_BYTES, MAX_IMAGE_PIXELS, MAX_IMAGE_SIDE, NotDrawn, image_bitmap,
};
use pathlamp_fs::{ImageFile, ImageRoot, ImageShape, image_shape_in};
use pathlamp_platform::beneath::{Disk, Node, Tree};
use pathlamp_platform::fs::{Identity, identity_of};

use super::ImageStep;
use super::images::Room;
use crate::commands::home_dir;
use crate::stream::{STDIN, place_of};

/// How long a job goes on to look at files when the size of one on the screen
/// is waited for, and when none is. Each job that ends may be a layout of the
/// document.
const LONGEST_ON_SCREEN: Duration = Duration::from_millis(50);
const LONGEST: Duration = Duration::from_millis(500);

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
    pub(super) fn new(of: &str) -> Root {
        Root {
            of: of.to_owned(),
            found: OnceLock::new(),
        }
    }

    fn get(&self) -> Option<&ImageRoot> {
        self.found.get_or_init(|| self.find()).as_ref()
    }

    /// `None` where no directory can be said to be the project's: without a
    /// known home directory one could be taken for it that has all of
    /// somebody's files.
    fn find(&self) -> Option<ImageRoot> {
        let home = home_dir().filter(|home| home.is_absolute())?;
        let (cwd, own) = (std::env::current_dir().ok()?, Path::new(&self.of));
        let place = cwd.join(place_of(own));
        if self.of == STDIN || place != cwd.join(own) {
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

/// What a job is to read, and what it has found.
pub(super) struct Batch {
    pub(super) root: Arc<Root>,
    pub(super) hold: Option<Hold>,
    /// The files as the document names them, and what is wanted of each.
    pub(super) files: Vec<(Arc<str>, Wanted)>,
    /// How many of them, the first ones, are on the screen.
    pub(super) on_screen: usize,
    /// What there is of each, in the same order: `None` for what cannot be
    /// shown.
    pub(super) found: Vec<OnceLock<Option<Seen>>>,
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
    /// Looks at one file after another, until it `is_cancelled` or has taken as
    /// long as it may; at those on the screen however long they take.
    pub(super) fn read(&self, is_cancelled: &AtomicBool) {
        let begun = Instant::now();
        let longest = match self.on_screen {
            0 => LONGEST,
            _ => LONGEST_ON_SCREEN,
        };
        for (n, ((file, wanted), found)) in self.files.iter().zip(&self.found).enumerate() {
            let is_enough = n >= self.on_screen.max(1) && begun.elapsed() >= longest;
            if is_enough || is_cancelled.load(Ordering::SeqCst) {
                return;
            }
            if let Some(hold) = &self.hold {
                hold(file, wanted.step());
            }
            let _ = found.set(match wanted {
                Wanted::Size => self.look_at(file).map(|(_, seen)| seen),
                Wanted::Picture { shape, room } => self.decode(file, *shape, *room),
            });
        }
    }

    /// Opens `file`, and has its size from its first bytes; `None` when it
    /// cannot be shown.
    fn look_at(&self, file: &str) -> Option<(File, Seen)> {
        let ImageFile { path, mut file } = self.root.get()?.open(&Disk, file)?;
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
    fn decode(&self, file: &str, shape: ImageShape, room: Room) -> Option<Seen> {
        let (mut file, mut seen) = self.look_at(file)?;
        if seen.shape != shape {
            return Some(seen);
        }
        file.rewind().ok()?;
        let bytes = read(file)?;
        let made = image_bitmap(&bytes, shape.turn, room.within);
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
    use super::*;

    /// The tests run in the directory of the crate.
    #[test]
    fn what_a_pipe_gives_has_its_images_in_the_working_directory() {
        let opens = |document: &str| {
            let root = Root::new(document);
            let found = root
                .get()
                .map(|root| root.open(&Disk, "src/lib.rs").is_some());
            found
        };
        assert_eq!(opens("-"), Some(true));
        assert_eq!(opens("Cargo.toml"), Some(true));
        assert_eq!(opens("src/draw.rs"), Some(false), "from its own directory");
        assert_eq!(opens("no-such-file.md"), None);
        #[cfg(target_os = "linux")]
        assert_eq!(opens("/dev/fd/63"), Some(true));
    }
}
