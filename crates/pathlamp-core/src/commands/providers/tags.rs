//! The provider `tags`: a ctags `tags` file in the project root, read
//! as an external index (P82). It has definitions only, so it answers
//! `Definitions` and `Search` and nothing else; a file that cannot be
//! searched, an unsorted one over the reader's limit, answers nothing.
//!
//! The provider of a root is made when the root is first asked about,
//! and made again when the file's modification time or size changes;
//! the file gone, or a link out of the project, is no provider.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_index::{Answer, Provider, Query, Stamp, TagsFile, Tier};
use pathlamp_platform::paths;
use pathlamp_platform::regular::{self, Unread};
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
    pub(super) fn of(&mut self, root: &Path, sight: &Sight) -> Option<Arc<dyn Provider>> {
        let found = Self::stamp(root).and_then(|stamp| {
            let kept = self
                .by_root
                .get(root)
                .filter(|kept| kept.file.stamp() == stamp);
            match kept {
                Some(kept) => Some(Arc::clone(kept)),
                None => TagsFile::open(&root.join("tags")).ok().map(|file| {
                    let file = file.with_sight(sight.clone());
                    Arc::new(TagsProvider { file })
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

    /// The stamp of `tags` in `root`, when it is a regular file that
    /// stays inside the project. A pipe, a socket or a device is left
    /// out, wherever it is.
    fn stamp(root: &Path) -> Option<Stamp> {
        let tags = root.join("tags");
        if let Err(Unread::Refused(why)) = regular::look(&tags) {
            pathlamp_fs::leave_out(&tags, why);
            return None;
        }
        let path = paths::canonicalize(tags).ok()?;
        // Only a file under the root is read.
        paths::below(&path, root)?;
        let metadata = path.metadata().ok()?;
        metadata.is_file().then(|| Stamp::of(&metadata))
    }
}

struct TagsProvider {
    file: TagsFile,
}

impl Provider for TagsProvider {
    fn name(&self) -> &'static str {
        "tags"
    }

    fn tier(&self) -> Tier {
        Tier::External
    }

    fn answer(&self, query: &Query) -> Answer {
        if !self.file.searchable() {
            return Answer::None;
        }
        match query {
            Query::Definitions(name) => Answer::Found(self.file.lookup(name)),
            Query::Search { prefix, limit } => Answer::Found(self.file.prefix(prefix, *limit)),
            Query::References(_) | Query::Callers(_) | Query::Callees(_) => Answer::None,
        }
    }
}
