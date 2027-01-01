//! The provider `tags`: a ctags `tags` file in the project root, read
//! as an external index (P82). It has definitions only, so it answers
//! `Definitions` and `Search` and nothing else; a file that takes more to
//! search than the reader's limit answers nothing, and is said to be left
//! out.
//!
//! The provider of a root is made when the root is first asked about,
//! and made again when the file's modification time or size changes;
//! the file gone, or a link out of the project, is no provider.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use pathlamp_fs::leave_out;
use pathlamp_index::{Answer, Provider, Query, Stamp, TaggedFiles, TagsFile, Tier};
use pathlamp_platform::links::Why;
use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Refusal, Unread};
use pathlamp_platform::sight::Sight;

/// The `tags` file of each project asked about.
#[derive(Default)]
pub(super) struct Tags {
    by_root: HashMap<PathBuf, Arc<TagsProvider>>,
}

impl Tags {
    /// The provider of the `tags` file in the canonical `root`, if
    /// there is a readable one, as the file is now. The files it names
    /// are looked at in `sight`.
    pub(super) fn of(&mut self, root: &Path, sight: &Sight) -> Option<Arc<TagsProvider>> {
        let found = Self::stamp(root, sight).and_then(|stamp| {
            let kept = self
                .by_root
                .get(root)
                .filter(|kept| kept.file.stamp() == stamp);
            match kept {
                Some(kept) => Some(Arc::clone(kept)),
                None => Self::open(&root.join("tags")).map(|file| {
                    Arc::new(TagsProvider {
                        file: file.with_sight(sight.clone()),
                        read: Mutex::default(),
                    })
                }),
            }
        });
        match found {
            Some(provider) => {
                self.by_root.insert(root.to_owned(), Arc::clone(&provider));
                Some(provider)
            }
            None => {
                self.by_root.remove(root);
                None
            }
        }
    }

    /// The file at `path`; one that is there and is not one to read is
    /// left out.
    fn open(path: &Path) -> Option<TagsFile> {
        match TagsFile::open(path) {
            Ok(file) => Some(file),
            Err(Unread::Refused(why)) => {
                leave_out(path, why);
                None
            }
            Err(Unread::Failed(error)) => {
                if let Some(why) = regular::unreadable(path, &error) {
                    leave_out(path, why);
                }
                None
            }
        }
    }

    /// The stamp of `tags` in `root`, when it is a regular file that
    /// stays inside the project. A pipe, a socket or a device is left
    /// out, wherever it is, and so is a link that leads away, which is not
    /// looked through.
    fn stamp(root: &Path, sight: &Sight) -> Option<Stamp> {
        let tags = root.join("tags");
        if let Some(why) = sight.leads(&tags, root).away() {
            // Whether there is one that may not be looked at, nobody knows.
            if why != Why::Unseen {
                leave_out(&tags, Refusal::LeadsAway(why));
            }
            return None;
        }
        if let Err(Unread::Refused(why)) = regular::look(&tags) {
            leave_out(&tags, why);
            return None;
        }
        let path = paths::canonicalize(tags).ok()?;
        // Only a file under the root is read.
        paths::below(&path, root)?;
        let metadata = path.metadata().ok()?;
        metadata.is_file().then(|| Stamp::of(&metadata))
    }
}

pub(super) struct TagsProvider {
    file: TagsFile,
    /// The source files read for the last answer.
    read: Mutex<TaggedFiles>,
}

impl TagsProvider {
    /// The source files that were read for the last answer, for whoever
    /// reads more of them.
    pub(super) fn take_read(&self) -> TaggedFiles {
        std::mem::take(&mut *self.read.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Provider for TagsProvider {
    fn name(&self) -> &'static str {
        "tags"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, query: &Query) -> Answer {
        let Some(found) = self.file.answer(query) else {
            return Answer::None;
        };
        for (path, why) in found.left_out {
            leave_out(&path, why);
        }
        *self.read.lock().unwrap_or_else(PoisonError::into_inner) = found.files;
        Answer::Found(found.hints)
    }
}
