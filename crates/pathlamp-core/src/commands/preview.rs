//! `dir.preview`: the first screen of the entry under the open
//! directory document's cursor, read and parsed by a job off the main
//! loop after a short, cancellable delay.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use pathlamp_command::{
    CommandSpec, Context, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_fs::{ListOptions, SortKey};
use pathlamp_model::{Document, DocumentKind};
use pathlamp_platform::sight::Sight;
use pathlamp_text::sanitise_line;
use serde::Serialize;

use super::dir::list_error;
use super::doc::{long_line_threshold, parse_text, read_prefix, refuse_special};
use super::open::Open;
use crate::config_files::ConfigLoad;
use crate::jobs::{Handle, Jobs, Worker, number};

/// What a `dir.preview` job finishes with, by `kind`.
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Preview {
    /// A text file: a document of its kind.
    Document {
        path: String,
        document: Document,
        truncated: bool,
    },
    /// A directory: a directory document of its entries.
    Directory {
        path: String,
        document: Document,
        truncated: bool,
    },
    /// An image, not read: its size when the header gives it.
    Image {
        path: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        width: Option<u32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        height: Option<u32>,
    },
    /// A binary file, not read: its classification, as `fs.classify`
    /// reports it.
    Binary {
        path: String,
        text: bool,
        document_kind: &'static str,
    },
}

/// What a worker needs of the entry under the cursor, taken on the main
/// thread.
struct Entry {
    /// The directory document's path.
    directory: String,
    path: PathBuf,
    is_dir_like: bool,
    hidden: bool,
    sort: SortKey,
    reverse: bool,
    /// By which it is told whether the entry leads away.
    sight: Sight,
}

/// The most of a file a preview reads: well under a frame to parse,
/// whatever the file's size.
const PREVIEW_BYTES: usize = 64 * 1024;

/// How often a waiting worker looks whether it was cancelled.
const SLICE: Duration = Duration::from_millis(5);

/// What a test holds a preview job with, in place of its delay.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// The running preview job of each directory document, by its path, so
/// that the next preview of the directory, or closing it, cancels it.
#[derive(Default)]
pub(crate) struct Previews {
    running: HashMap<String, u64>,
    hold: Option<Hold>,
}

impl Previews {
    /// Sets the hook every preview worker calls in place of its delay.
    pub(crate) fn hold(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.hold = Some(Arc::new(hook));
    }
}

/// Cancels the preview job of the directory document `path`, if one
/// runs.
pub(super) fn cancel(context: &mut Context<'_, Open>, path: &str) {
    let stopped = context
        .other_state::<Previews>()
        .and_then(|previews| previews.running.remove(path));
    if let (Some(n), Some(jobs)) = (stopped, context.other_state::<Jobs>()) {
        jobs.cancel(n);
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Previews::default())?;
    registry.register_with_context(
        CommandSpec::new(
            "dir.preview",
            Layer::Session,
            Stability::Unstable,
            "Previews the entry under the cursor of the open directory \
             document, as a job: it returns the job's handle at once, and \
             the preview is the job's result, which `dir.finished` \
             (`command: dir.preview`) carries. The worker waits \
             `dir.preview_delay` milliseconds first; a new `dir.preview` \
             of the same directory document in that time, or closing it, \
             cancels the job, so a client may call it on every cursor \
             move and only the entry the cursor rests on is read. The \
             result has the \
             entry's `path` and a `kind`: `document`, with a `document` \
             of the file's kind parsed from its first 64 KiB, cut back to \
             a line ending, and holding its first `dir.preview_blocks` \
             blocks; `directory`, with a directory `document` of its first \
             `dir.preview_blocks` entries, in the open document's sort and \
             hidden state; each with `truncated` true when the file or \
             directory has more; `image`, with `width` and `height` in pixels when its \
             header gives them; `binary`, with `text` false and \
             `document_kind` `binary`, as `fs.classify` reports it. A \
             named pipe, a socket or a device is not opened: the job \
             fails with error 1003 `doc.unreadable`, saying which. The \
             current document is not a directory, or the cursor is on no \
             entry: error 1001, and no job is started.",
        ),
        |context: &mut Context<'_, Open>, _: NoParams| {
            let threshold = long_line_threshold(context);
            let (delay, blocks) = context.other_state::<ConfigLoad>().map_or(
                (
                    Duration::ZERO,
                    pathlamp_config::DEFAULT_PREVIEW_BLOCKS as usize,
                ),
                |config| (config.preview_delay(), config.preview_blocks()),
            );
            let entry = entry_under_cursor(context.state_mut())?;
            let directory = entry.directory.clone();
            cancel(context, &directory);
            let hold = previews(context).hold.clone();
            let handle = context
                .other_state::<Jobs>()
                .expect("the jobs slot is inserted at registration")
                .spawn(
                    "dir.preview",
                    Box::new(move |worker: &Worker| {
                        match hold {
                            Some(hold) => {
                                hold();
                                stop_if_cancelled(worker)?;
                            }
                            None => wait(worker, delay)?,
                        }
                        let preview = preview(&entry, threshold, blocks)?;
                        Ok(serde_json::to_value(preview).expect("a preview serialises"))
                    }),
                );
            if let Some(started) = number(&handle.job) {
                previews(context).running.insert(directory, started);
            }
            Ok::<Handle, Error>(handle)
        },
    )
}

fn previews<'a>(context: &'a mut Context<'_, Open>) -> &'a mut Previews {
    context
        .other_state::<Previews>()
        .expect("the previews slot is inserted at registration")
}

/// The entry on the current location's line of the current directory
/// document; 1001 when the current document is not a directory or the
/// cursor is on no entry.
fn entry_under_cursor(open: &Open) -> Result<Entry, Error> {
    let (directory, view) = open
        .current()
        .filter(|d| d.kind == DocumentKind::Directory)
        .and_then(|d| Some((d.path.clone(), open.directory_view(&d.path)?)))
        .ok_or_else(|| {
            Error::not_found(
                "dir.no_directory",
                "the current document is not a directory",
            )
        })?;
    let line = open.location().map_or(1, |l| l.pos.line);
    let visible = view.visible();
    let entry = line
        .checked_sub(1)
        .and_then(|i| pathlamp_nav::rows(&visible).get(i).map(|r| r.1))
        .ok_or_else(|| Error::not_found("dir.no_entry", "the cursor is not on an entry"))?;
    Ok(Entry {
        directory,
        path: entry.path.clone(),
        is_dir_like: entry.is_dir_like,
        hidden: view.hidden,
        sort: view.sort,
        reverse: view.reverse,
        sight: open.sight().clone(),
    })
}

/// Waits `delay`, in slices, and stops early when the job is cancelled.
fn wait(worker: &Worker, delay: Duration) -> Result<(), Error> {
    let until = Instant::now() + delay;
    loop {
        stop_if_cancelled(worker)?;
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Ok(());
        }
        std::thread::sleep(left.min(SLICE));
    }
}

/// 1005 when the job was cancelled, so that the worker stops.
fn stop_if_cancelled(worker: &Worker) -> Result<(), Error> {
    if worker.is_cancelled() {
        Err(Error::cancelled(
            "dir.preview_cancelled",
            "the preview was cancelled",
        ))
    } else {
        Ok(())
    }
}

/// Reads and parses the entry, on the worker.
fn preview(entry: &Entry, threshold: usize, blocks: usize) -> Result<Preview, Error> {
    let file = entry.path.as_path();
    let path = file.to_string_lossy().into_owned();
    // Again, for the listing may be older than the link.
    let leads = entry.sight.leads(file, Path::new(&entry.directory));
    if let Some(why) = leads.away() {
        let what = sanitise_line(&pathlamp_fs::link_away(file, why));
        return Err(Error::not_permitted(
            "doc.unreadable",
            format!("cannot read `{path}`: {what}"),
        )
        .with_data("path", path.into()));
    }
    if entry.is_dir_like {
        let (document, truncated) = listing(entry, &path, blocks)?;
        return Ok(Preview::Directory {
            path,
            document,
            truncated,
        });
    }
    refuse_special(file, &path)?;
    if pathlamp_fs::is_image(file) {
        let size = pathlamp_fs::image_size_of(file).ok().flatten();
        return Ok(Preview::Image {
            path,
            width: size.map(|s| s.0),
            height: size.map(|s| s.1),
        });
    }
    if pathlamp_fs::classify(file).is_ok_and(|class| !class.is_text()) {
        return Ok(Preview::Binary {
            path,
            text: false,
            document_kind: "binary",
        });
    }
    let (text, tab_width, cut) = read_prefix(&path, PREVIEW_BYTES)?;
    let mut document = parse_text(&path, text, threshold);
    document.tab_width = tab_width;
    let more = document.blocks.len() > blocks;
    document.blocks.truncate(blocks);
    Ok(Preview::Document {
        path,
        document,
        truncated: cut || more,
    })
}

/// The first `blocks` entries of the directory entry's listing as a
/// directory document, in the open document's sort and hidden state,
/// and whether it has more.
fn listing(entry: &Entry, path: &str, blocks: usize) -> Result<(Document, bool), Error> {
    let mut entries = pathlamp_fs::list_in(
        &entry.sight,
        Path::new(path),
        ListOptions {
            hidden: entry.hidden,
            ignore: false,
            sort: SortKey::Name,
        },
    )
    .map_err(|e| list_error(path, &e))?;
    pathlamp_nav::sort_entries(&mut entries, entry.sort, entry.reverse);
    let more = entries.len() > blocks;
    let nodes: Vec<_> = entries
        .into_iter()
        .take(blocks)
        .map(pathlamp_nav::TreeNode::new)
        .collect();
    Ok((pathlamp_nav::tree_document(path, &nodes), more))
}
