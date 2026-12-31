//! The session's navigation state: the open documents, which one is
//! current, the current location with its generation, and the history.
//! Pure but for the streams it holds; the commands
//! that read files and report it are in `doc`, `nav` and `session`.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pathlamp_command::{Error, Registry};
use pathlamp_fs::{Read, SortKey};
use pathlamp_model::{Document, DocumentKind, Link, Location, View};
use pathlamp_nav::{ComparedLines, CursorMemory, Heading, HistoryStack, Marks, ReAnchor, Stage};
use pathlamp_platform::sight::Sight;
use pathlamp_text::{Pos, PosSpec};

use super::doc::STDIN;
use super::nav::START;
use crate::searcher::{Question, Searcher, Wait, What};
use crate::stream::Streams;
use crate::watch::has_file;

mod searching;

pub(crate) use searching::{Patience, with_patience};
pub use searching::{SearchTrail, is_put_back};

/// What a link resolver says about a link's target.
pub(crate) struct Resolution {
    /// The target exists: its file, and the heading its `#slug` names.
    pub(crate) exists: bool,
    /// The target was not looked at, as it is on another server than the
    /// document, so `exists` says nothing.
    pub(crate) unchecked: bool,
}

/// The extension point of `docs/architecture.md`, "Links come from
/// providers": a function from a link and the document it is written
/// in to what its target is.
pub(crate) type LinkResolver = Box<dyn Fn(&Link, Written<'_>) -> Resolution + Send>;

/// Where a link is written.
#[derive(Clone, Copy)]
pub(crate) struct Written<'a> {
    pub(crate) document: &'a Document,
    /// Whose words a generated document's targets are, when known.
    pub(crate) origin: Option<&'a Origin>,
    open: &'a Open,
}

impl Written<'_> {
    /// Whether the reader typed the targets written here.
    pub(crate) fn by_reader(self) -> bool {
        matches!(self.origin, Some(Origin::Reader))
    }

    /// Whether the session has what is at `path` ([`Open::held`]).
    pub(crate) fn holds(self, path: &str) -> bool {
        self.open.held(path).is_some()
    }
}

/// Whose words the targets of a generated document are. It has no
/// directory that says which server is its own.
pub(crate) enum Origin {
    /// Found in the project, or a directory of it, at this path.
    Project(PathBuf),
    /// Named by the reader, as the files on the command line are.
    Reader,
}

/// What a directory document was built from and how: the session state
/// `dir.sort`, `dir.toggle_hidden`, `dir.expand` and
/// `dir.collapse` change.
pub(crate) struct DirView {
    /// Dotfiles are listed.
    pub(crate) hidden: bool,
    pub(crate) sort: SortKey,
    pub(crate) reverse: bool,
    /// The listing as a tree: the top-level entries, each with its
    /// children when expanded.
    pub(crate) nodes: Vec<pathlamp_nav::TreeNode>,
    /// The paths of the expanded directories, kept when the document is
    /// listed afresh.
    pub(crate) expanded: BTreeSet<String>,
    /// The filter `dir.filter` applied, if any.
    pub(crate) filter: Option<Filter>,
}

/// How a `dir.filter` tests an entry name.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FilterMode {
    /// The name contains the text, ignoring case.
    Substring,
    /// The text's characters occur in the name in order; smart case.
    Fuzzy,
}

/// An active `dir.filter`: the text and how it matches, and where the
/// cursor was before the first filter was applied, for when it is
/// cleared.
#[derive(Clone)]
pub(crate) struct Filter {
    pub(crate) text: String,
    pub(crate) mode: FilterMode,
    /// The path of the entry the cursor was on and its line.
    pub(crate) before: Option<(PathBuf, usize)>,
}

impl Default for DirView {
    /// The listing `dir.open` makes: no dotfiles, by name.
    fn default() -> Self {
        DirView {
            hidden: false,
            sort: SortKey::Name,
            reverse: false,
            nodes: Vec::new(),
            expanded: BTreeSet::new(),
            filter: None,
        }
    }
}

impl DirView {
    /// The same listing state, to be listed afresh.
    pub(crate) fn fresh(&self) -> DirView {
        DirView {
            hidden: self.hidden,
            sort: self.sort,
            reverse: self.reverse,
            nodes: Vec::new(),
            expanded: self.expanded.clone(),
            filter: self.filter.clone(),
        }
    }

    /// The entries the document shows: `nodes`, narrowed by the filter.
    pub(crate) fn visible(&self) -> Vec<pathlamp_nav::TreeNode> {
        match &self.filter {
            Some(f) => match f.mode {
                FilterMode::Substring => pathlamp_nav::filter_tree(&self.nodes, &f.text),
                FilterMode::Fuzzy => pathlamp_nav::filter_tree_with(&self.nodes, &|name| {
                    pathlamp_search::fuzzy::fuzzy_score(&f.text, name).is_some()
                }),
            },
            None => self.nodes.clone(),
        }
    }

    /// The line of the entry at `path` in the document, and in the listing
    /// that is there without the filter; `None` where it is not listed.
    fn lines_of(&self, path: &Path) -> (Option<usize>, Option<usize>) {
        let line_in = |nodes: &[pathlamp_nav::TreeNode]| {
            let rows = pathlamp_nav::rows(nodes);
            Some(rows.iter().position(|(_, entry)| entry.path == path)? + 1)
        };
        (line_in(&self.visible()), line_in(&self.nodes))
    }
}

/// Which text of a path a document is: two that are equal are the same
/// text. A path closed and opened again starts at the first revision
/// again, so the revision alone does not tell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Edition {
    /// Which opening in the session it is, of all its documents.
    opening: u64,
    pub revision: u64,
}

impl Edition {
    /// Whether the two are of one opening, whatever their revisions.
    pub(super) fn is_of_the_opening(&self, other: &Edition) -> bool {
        self.opening == other.opening
    }
}

/// The open documents, keyed by resolved absolute path (`docs/decisions.md`,
/// P4: there are no ids), the current one, the current location, and
/// the history of jumps between locations.
#[derive(Default)]
pub(crate) struct Open {
    /// The registered link resolver, at most one; see [`LinkResolver`].
    link_resolver: Option<LinkResolver>,
    /// What looks at the paths written in a document or an index.
    sight: Sight,
    /// In the order of last opening, so the last is the most recent. Each is
    /// shared with whoever reads it, a view or a job, and never changed: a
    /// new revision is another document in its place.
    documents: Vec<Arc<Document>>,
    /// The number of the opening of each open document, by path
    /// ([`edition`](Open::edition)), and how many there have been.
    openings: HashMap<String, u64>,
    opened: u64,
    current: Option<String>,
    location: Option<Location>,
    /// The place `location` was brought from, when it is another one, until
    /// the reader moves the cursor; see [`show_kept`](Open::show_kept).
    brought_from: Option<Location>,
    generation: u64,
    /// The generation of the last move of the location that was not its
    /// document being replaced in place; see
    /// [`moved_generation`](Open::moved_generation).
    moved: u64,
    history: HistoryStack,
    marks: Marks,
    /// The view state of each open directory document, by path.
    directories: HashMap<String, DirView>,
    /// The origins of generated documents, by path.
    origins: HashMap<String, Origin>,
    /// The entry each directory was left through by `dir.enter`.
    cursor_memory: CursorMemory,
    /// The incremental search in progress, if any.
    search: Option<LiveSearch>,
    /// The generation at which the search in progress last moved the
    /// location: while it is the one of the last move, the location is
    /// the search's ([`search_location`](Open::search_location)).
    searched_at: u64,
    /// The number of the search that last put the location back where it
    /// began, and the generation at which it did
    /// ([`search_returned`](Open::search_returned)).
    returned: Option<(u64, u64)>,
    /// The `moved` of the last jump that accepted a search
    /// ([`search_accepted`](Open::search_accepted)).
    accepted_at: Option<u64>,
    /// What the searches have done ([`search_trail`](Open::search_trail)).
    trail: SearchTrail,
    /// How many searches have been numbered ([`LiveSearch::number`]).
    numbered: u64,
    /// The last accepted search of each document, by path: a search
    /// belongs to the document it ran in. Only accepting a search
    /// replaces it ([`accepted`](Open::accepted)).
    searched: HashMap<String, Searched>,
    /// What [`highlights`](Open::highlights) last gave.
    highlights: Option<Highlights>,
    /// The search worker.
    searcher: Searcher,
    /// How the command that runs waits for it.
    patience: Patience,
    /// While a key's command waits for it: the generation of the last move
    /// that was not another command's.
    awaited: Option<u64>,
    /// The paths of the files that became current since the session last
    /// took them, oldest first; see [`take_visits`](Open::take_visits).
    visits: Vec<String>,
    /// The paths of the files and directories that entered the open set
    /// since the session last took them, oldest first; see
    /// [`take_entered`](Open::take_entered).
    entered: Vec<String>,
    /// Whether the files opened are watched, so that a read is kept for
    /// the watch ([`note_file`](Open::note_file)) and worth its hash.
    watching: bool,
    /// What was read of the files opened since the session last took it;
    /// see [`take_reads`](Open::take_reads).
    reads: Vec<(String, Read)>,
    /// Standard input has been opened: it is read once, so a closed one
    /// cannot be read again ([`stdin_taken`](Open::stdin_taken)).
    stdin_taken: bool,
    /// Standard input and pipes as they arrive, in a session that streams
    /// them.
    streams: Streams,
    /// The paths that were a pipe when they were last read for a document
    /// ([`is_pipe`](Open::is_pipe)).
    pipes: HashSet<String>,
    /// The documents whose last reload failed since another program holds
    /// the file, until a client takes them ([`take_leased`](Open::take_leased)).
    leased: HashSet<String>,
}

/// What a document keeps of the last search accepted in it.
struct Searched {
    /// For `search.next` and `search.prev`.
    query: pathlamp_search::Query,
    /// The way `search.next` goes on.
    direction: pathlamp_search::Direction,
    /// The revision of the document in which its matches are highlighted;
    /// `None` after `search.clear`.
    highlighted: Option<u64>,
}

/// The matches highlighted in a part of a document, as last asked for.
struct Highlights {
    query: pathlamp_search::Query,
    edition: Edition,
    /// The bytes they have to do with.
    ranges: Vec<std::ops::Range<usize>>,
    matches: Vec<pathlamp_text::Range>,
}

/// An incremental search in progress: the matcher's session, whose query
/// is the document's while it lasts, and the location to return to,
/// captured at `search.start`.
pub(crate) struct LiveSearch {
    /// Tells the place it began at from that of any other search: a search
    /// started over one in progress begins where that did, and has its
    /// number.
    pub(crate) number: u64,
    pub(crate) session: pathlamp_search::Session,
    /// Where the search began, within what its document shows now.
    pub(crate) start: Location,
    /// The place `start` was brought from: another one while a directory is
    /// filtered, or has a folder collapsed.
    pub(crate) kept: Location,
    /// The path of the entry it began on, in a directory
    /// ([`Open::entry_here`]).
    pub(crate) entry: Option<PathBuf>,
    /// Whether `search.clear` turned its highlights off.
    pub(crate) cleared: bool,
    /// The patterns typed since the one `session` has, the newest last.
    pub(crate) typed: Vec<String>,
    /// The generation at which the last was typed ([`Open::moved`]).
    pub(crate) typed_at: u64,
    /// What is wrong with the last pattern typed, once that is known.
    pub(crate) fault: Option<pathlamp_search::PatternError>,
    /// Whether the match `session` has is of a text its document had
    /// before.
    pub(crate) stale: bool,
}

impl LiveSearch {
    /// Where the search is: at its current match, or where it began when
    /// there is none.
    pub(crate) fn location(&self) -> Location {
        match self.session.current() {
            Some(found) => Location::new(self.start.path.clone(), found.start),
            None => self.start.clone(),
        }
    }
}

impl Open {
    /// Opens a directory document as [`open`](Open::open) does, but a
    /// directory already open is replaced by the fresh listing and its
    /// view state by `view`: opening takes a new snapshot.
    pub(crate) fn open_directory(&mut self, document: Document, view: DirView) -> &Arc<Document> {
        if self.current.as_deref() == Some(document.path.as_str()) {
            let path = self.insert_listing(document, view);
            self.make_current(Some(path));
        } else {
            self.jump_directory(document, view, 1);
        }
        self.documents.last().expect("a document was just pushed")
    }

    /// A jump to the directory document `document`, listed as `view` says,
    /// with the cursor at the start of `line`: [`open_directory`] and
    /// [`jump`](Open::jump) in one. Raises the generation.
    pub(crate) fn jump_directory(&mut self, document: Document, view: DirView, line: usize) {
        let pos = pathlamp_nav::line_start(&document, line);
        let destination = Location::new(document.path.clone(), pos);
        self.leave_for(&destination);
        self.insert_listing(document, view);
        self.move_to(destination);
    }

    /// Sets the view state of the closed directory at `path`, listed again
    /// as `view` says, for going to its entry in the history.
    pub(crate) fn relist_closed(&mut self, path: &str, view: DirView) {
        self.directories.insert(path.to_owned(), view);
    }

    /// Adds the directory document `document`, listed as `view` says, as
    /// [`insert`](Open::insert) does, but in the place of an open one of its
    /// path, one revision higher: the matches of a search in the old listing
    /// are not its own ([`highlights`](Open::highlights)). A directory that
    /// was open did not enter the open set: no `doc.opened` for it.
    fn insert_listing(&mut self, mut document: Document, view: DirView) -> String {
        self.let_go(&document.path);
        self.directories.insert(document.path.clone(), view);
        let open = self.documents.iter().position(|d| d.path == document.path);
        if let Some(index) = open {
            document.revision = self.documents.remove(index).revision + 1;
        }
        let path = self.insert(Arc::new(document));
        if open.is_some() {
            self.entered.retain(|entered| *entered != path);
        }
        path
    }

    /// A jump to the derived document `document` at its first line,
    /// replacing an open document of the same path: a derived view is
    /// built afresh each time.
    pub(crate) fn jump_derived(&mut self, document: impl Into<Arc<Document>>) -> &Location {
        let document = document.into();
        self.documents.retain(|d| d.path != document.path);
        self.openings.remove(&document.path);
        self.origins.remove(&document.path);
        self.searched.remove(&document.path);
        self.jump(document, START)
    }

    /// [`jump_derived`](Open::jump_derived) to a document made for the
    /// project, or a directory of it, at `project`.
    pub(crate) fn jump_derived_for(
        &mut self,
        document: impl Into<Arc<Document>>,
        project: &Path,
    ) -> &Location {
        self.jump_from(document.into(), Origin::Project(project.to_owned()))
    }

    /// [`jump_derived`](Open::jump_derived) to a list of files that the
    /// reader named.
    pub(crate) fn jump_named(&mut self, document: Document) -> &Location {
        self.jump_from(document.into(), Origin::Reader)
    }

    fn jump_from(&mut self, document: Arc<Document>, origin: Origin) -> &Location {
        let path = document.path.clone();
        self.jump_derived(document);
        self.origins.insert(path, origin);
        self.location
            .as_ref()
            .expect("a jump makes a location current")
    }

    /// The project the generated document at `path` was made for, when
    /// that is known.
    pub(crate) fn project_of(&self, path: &str) -> Option<&Path> {
        match self.origins.get(path)? {
            Origin::Project(project) => Some(project),
            Origin::Reader => None,
        }
    }

    /// `document` as the place a link is written in.
    pub(crate) fn written<'a>(&'a self, document: &'a Document) -> Written<'a> {
        Written {
            document,
            origin: self.origins.get(&document.path),
            open: self,
        }
    }

    /// Replaces the open document that has `document`'s path by
    /// `document` in place: no jump and no history entry. When it is
    /// the current one, the location keeps its line, or the last line
    /// `document` has, and its view, and the generation is raised; a
    /// document left behind is just replaced, so going back to it shows
    /// `document`. The history's entries and the marks in it are brought
    /// within `document` either way, and the search in progress in it is
    /// made again. Nothing when no such document is open.
    pub(crate) fn replace_derived(&mut self, document: Document) {
        let Some(index) = self.documents.iter().position(|d| d.path == document.path) else {
            return;
        };
        self.bring_within(&document);
        let is_current = self.current.as_deref() == Some(document.path.as_str());
        let location = self.location.clone().filter(|_| is_current);
        let location = location.map(|location| Location {
            pos: pathlamp_nav::line_start(&document, location.pos.line),
            view: view_in(&document, location.view),
            ..location
        });
        self.documents[index] = Arc::new(document);
        // `document` may have the revision of the one it replaces.
        self.highlights = None;
        if let Some(location) = location {
            self.re_place(location);
        }
        self.search_again_within(index);
    }

    /// Replaces the open list that has `document`'s path by `document`,
    /// the same list with more of its answer, one revision higher: no jump
    /// and no history entry. Every place in it (the current location, the
    /// history's entries, the marks, where a search in progress began)
    /// stays on its entry, found by its text and target ([`Entries`]), as
    /// far down its view as it was; one on a line that is no entry of
    /// `document` stays on that line, or the last. The matches highlighted
    /// in the list are those in `document` then. Nothing when no such list
    /// is open, or when it is the same already.
    pub(crate) fn refill(&mut self, document: impl Into<Arc<Document>>) {
        let mut document = Arc::unwrap_or_clone(document.into());
        let Some(index) = self.documents.iter().position(|d| d.path == document.path) else {
            return;
        };
        document.revision = self.documents[index].revision;
        if *self.documents[index] == document {
            return;
        }
        document.revision += 1;
        let old = std::mem::replace(&mut self.documents[index], Arc::new(document));
        let new = &self.documents[index];
        let entries = Entries::of(new);
        let brought = |location: &Location| match entries.line_of(&old, location.pos.line) {
            Some(line) => within(new, &on_line(location, line)),
            None => within(new, location),
        };
        self.history.map_path(&old.path, brought);
        self.marks.map_path(&old.path, brought);
        let location = self.location.as_ref().filter(|l| l.path == old.path);
        let location = location.map(brought);
        let live = self.search.take_if(|live| live.start.path == old.path);
        let live = live.map(|live| {
            let start = brought(&live.start);
            LiveSearch {
                kept: start.clone(),
                start,
                ..live
            }
        });
        if let Some(searched) = self.searched.get_mut(&old.path) {
            let shown = searched.highlighted.filter(|of| *of == old.revision);
            searched.highlighted = shown.map(|_| new.revision);
        }
        if let Some(location) = location {
            self.re_place(location);
        }
        if let Some(live) = live {
            self.research(live);
        }
    }

    /// Replaces the open document that has `document`'s path by
    /// `document` in place, one revision higher than it was: what
    /// `doc.reload` does. Every location in it is re-anchored from the
    /// old revision to the new one (`pathlamp_nav::ReAnchor`, with
    /// the headings of each): the current location when it is
    /// there, raising the generation, every history entry and every
    /// mark, `'` included. Locations in other documents are left as
    /// they are. The new document and the stage that found the current
    /// location again (`None` when it is not in this document); `None`,
    /// changing nothing, when no such document is open.
    pub(crate) fn reload(
        &mut self,
        document: Document,
        old_headings: &[Heading],
        new_headings: &[Heading],
    ) -> Option<(&Arc<Document>, Option<Stage>)> {
        self.reload_compared(document, None, old_headings, new_headings)
    }

    /// [`reload`](Open::reload) with the lines of the two texts, when they were
    /// compared before.
    pub(crate) fn reload_compared(
        &mut self,
        mut document: Document,
        compared: Option<ComparedLines>,
        old_headings: &[Heading],
        new_headings: &[Heading],
    ) -> Option<(&Arc<Document>, Option<Stage>)> {
        let index = self
            .documents
            .iter()
            .position(|d| d.path == document.path)?;
        document.revision = self.documents[index].revision + 1;
        let old = std::mem::replace(&mut self.documents[index], Arc::new(document));
        let new = &self.documents[index];
        self.leased.remove(&new.path);
        let places = ReAnchor::with(compared, &old.text, &new.text, old_headings, new_headings);
        let staged = |location: &Location| places.location(location);
        let re_anchor = |location: &Location| staged(location).0;
        self.history.map_path(&old.path, re_anchor);
        self.marks.map_path(&old.path, re_anchor);
        let located = self
            .location
            .as_ref()
            .filter(|l| l.path == old.path)
            .map(staged);
        let stage = located.as_ref().map(|(_, stage)| *stage);
        let location = located.map(|(location, _)| location);
        // The last match is in the current document while nothing has moved
        // the location since.
        if location.is_some() && self.trail.led == Some(self.moved) {
            match places.character(self.trail.led_to) {
                Some(at) => {
                    let length = self.trail.led_end - self.trail.led_to;
                    (self.trail.led_to, self.trail.led_end) = (at, at + length);
                }
                None => self.trail.led = None,
            }
        }
        let live = self
            .search
            .take_if(|live| live.start.path == old.path)
            .map(|live| {
                let start = re_anchor(&live.start);
                (live, start)
            });
        if let Some(location) = location {
            self.re_place(location);
        }
        let text = &self.documents[index].text;
        let grows = text.extends(&old.text);
        if grows {
            self.searcher.grow(&old.text, text);
        }
        if let Some((live, start)) = live {
            let kept = start.clone();
            let live = LiveSearch {
                start,
                kept,
                ..live
            };
            if grows && !live.typed.is_empty() {
                // What is typed is looked for already.
                self.search = Some(live);
                self.search_on();
            } else {
                self.research(live);
            }
        }
        Some((&self.documents[index], stage))
    }

    /// The search `live`, begun in a document that was just reloaded,
    /// opened again or replaced, goes on in the new text: it searches again
    /// from its start, which is a place in that text, with the last valid
    /// query, so the current match is of the new revision.
    fn research(&mut self, live: LiveSearch) {
        if self.get(&live.start.path).is_none() {
            return;
        }
        self.search = Some(LiveSearch {
            stale: !live.session.query().pattern.is_empty(),
            ..live
        });
        self.search_on();
    }

    /// The incremental search in progress, if any.
    pub(crate) fn live_search(&self) -> Option<&LiveSearch> {
        self.search.as_ref()
    }

    /// Where the search in progress is in the text its document has now,
    /// if the search moved the location last: a reload is no move, and
    /// after another the place is not the search's. `None` too while that is
    /// not known ([`is_search_behind`](Open::is_search_behind)).
    pub(crate) fn search_location(&self) -> Option<Location> {
        let live = self.search.as_ref().filter(|live| !live.stale);
        live.filter(|_| self.searched_at == self.moved)
            .map(LiveSearch::location)
    }

    /// Moves the cursor to `location`, where the search in progress is.
    pub(crate) fn move_to_search(&mut self, location: Location) {
        let began = self.search.as_ref().filter(|live| live.start == location);
        let kept = began.map_or(&location, |live| &live.kept).clone();
        self.show_kept(kept, location);
        self.searched_at = self.moved;
        let Some(live) = self.search.as_ref() else {
            return;
        };
        match live.session.current() {
            Some(found) => self.led_to_match(found.end.offset),
            None => self.returned = Some((live.number, self.moved)),
        }
    }

    /// The number of a search that begins at a place of its own.
    pub(crate) fn next_search(&mut self) -> u64 {
        self.numbered += 1;
        self.numbered
    }

    /// Returns to where the search `live`, which has ended, began.
    pub(crate) fn return_from(&mut self, live: LiveSearch) {
        self.show_kept(live.kept, live.start);
        self.returned = Some((live.number, self.moved));
    }

    /// The number of the search that moved the location last, when it put it
    /// back where it began: it was ended there or has no match. `None` at
    /// a match, also one where it began, and after any other move.
    pub(crate) fn search_returned(&self) -> Option<u64> {
        let (number, at) = self.returned?;
        (at == self.moved).then_some(number)
    }

    /// Jumps to the match at `destination`, which accepts a search.
    pub(crate) fn jump_to_accepted(&mut self, destination: Location) -> &Location {
        self.jump_in_open(destination);
        self.accepted_at = Some(self.moved);
        self.location.as_ref().expect("it was just set")
    }

    /// Whether the last move was such a jump.
    pub(crate) fn search_accepted(&self) -> bool {
        self.accepted_at == Some(self.moved)
    }

    /// Moves the cursor within the current document to `location`
    /// without a history entry, raising the generation.
    pub(crate) fn move_cursor(&mut self, location: Location) {
        self.move_to(location);
    }

    pub(crate) fn cursor_memory(&self) -> &CursorMemory {
        &self.cursor_memory
    }

    pub(crate) fn cursor_memory_mut(&mut self) -> &mut CursorMemory {
        &mut self.cursor_memory
    }

    /// The view state of the open directory document at `path`.
    pub(crate) fn directory_view(&self, path: &str) -> Option<&DirView> {
        self.directories.get(path)
    }

    /// Replaces the entries of the open directory document at
    /// `document.path` in place, with the new `view`, raising its
    /// revision; the document keeps its place among the open ones. When
    /// it is the current document, the location moves to the start of
    /// `line` and the generation is raised, which does not count as the
    /// reader moving it from where it was brought
    /// ([`show_kept`](Open::show_kept)). The search in progress in it is
    /// made again.
    pub(crate) fn replace_directory(&mut self, mut document: Document, view: DirView, line: usize) {
        let Some(index) = self.documents.iter().position(|d| d.path == document.path) else {
            return;
        };
        document.revision = self.documents[index].revision + 1;
        let moves = self.current.as_deref() == Some(document.path.as_str());
        let location = Location::new(
            document.path.clone(),
            pathlamp_nav::line_start(&document, line),
        );
        self.directories.insert(document.path.clone(), view);
        self.documents[index] = Arc::new(document);
        if moves {
            self.brought_from
                .take_if(|kept| same_line_and_col(kept, &location));
            self.re_place(location);
        }
        self.search_again_within(index);
    }

    /// Adds `document` unless its path is open already, makes it current
    /// and sets the location to its start, raising the generation: a
    /// [`jump`](Open::jump), unless it is the current document, which
    /// adds no history entry. Opening an open path keeps the document it
    /// has, and counts as the most recent opening.
    pub(crate) fn open(&mut self, document: impl Into<Arc<Document>>) -> &Arc<Document> {
        let document = document.into();
        if self.current.as_deref() == Some(document.path.as_str()) {
            let path = self.insert(document);
            self.make_current(Some(path));
        } else {
            self.jump(document, START);
        }
        self.documents.last().expect("a document was just pushed")
    }

    /// A jump: adds `document` as [`open`](Open::open) does, makes it
    /// current at `pos`, and pushes the destination onto the history,
    /// leaving the current location there, and making that location the
    /// `'` mark. Raises the generation. The location left is in the
    /// history before `document` is added, which brings it within
    /// `document` when that replaces the one left.
    pub(crate) fn jump(&mut self, document: impl Into<Arc<Document>>, pos: Pos) -> &Location {
        let document = document.into();
        let destination = Location::new(document.path.clone(), pos);
        self.leave_for(&destination);
        self.insert(document);
        self.move_to(destination)
    }

    /// [`jump`](Open::jump) to `destination` in a document that is open,
    /// without a copy of it.
    pub(crate) fn jump_in_open(&mut self, destination: Location) -> &Location {
        self.leave_for(&destination);
        self.bring_last(&destination.path);
        self.move_to(destination)
    }

    /// Records a jump from the current location to `destination`: in the
    /// history, and the place left as the `'` mark. Before the document of
    /// `destination` is added, which brings the history's entries within it.
    fn leave_for(&mut self, destination: &Location) {
        let leaving = self.leaving();
        if let Some(leaving) = &leaving {
            self.marks.set_previous(leaving.clone());
        }
        self.history.push(leaving, destination.clone());
    }

    /// Registers the link resolver, replacing any earlier one.
    pub(crate) fn set_link_resolver(&mut self, resolver: LinkResolver) {
        self.link_resolver = Some(resolver);
    }

    /// The registered link resolver, if any.
    pub(crate) fn link_resolver(&self) -> Option<&LinkResolver> {
        self.link_resolver.as_ref()
    }

    /// What looks at the paths written in a document or an index.
    pub(crate) fn sight(&self) -> &Sight {
        &self.sight
    }

    /// Replaces what [`sight`](Open::sight) gives.
    pub(super) fn set_sight(&mut self, sight: Sight) {
        self.sight = sight;
    }

    /// Makes `search` the one in progress.
    pub(crate) fn set_search(&mut self, search: LiveSearch) {
        self.search = Some(search);
    }

    /// Ends the search in progress, and returns it. Nothing is looked for
    /// any more.
    pub(crate) fn end_search(&mut self) -> Option<LiveSearch> {
        let live = self.search.take()?;
        self.searcher.give_up();
        Some(live)
    }

    /// Makes the search `live`, which has ended, the last accepted one of its
    /// document, which is open. Returns where it began and the place that was
    /// brought from.
    pub(crate) fn accepted(&mut self, live: LiveSearch) -> (Location, Location) {
        let path = live.start.path.clone();
        let revision = self.get(&path).map(|d| d.revision);
        let searched = Searched {
            query: live.session.query().clone(),
            direction: live.session.direction(),
            highlighted: revision.filter(|_| !live.cleared),
        };
        self.searched.insert(path, searched);
        (live.start, live.kept)
    }

    /// Makes `direction` that of the last search accepted in the current
    /// document, and its matches the highlighted ones.
    pub(crate) fn repeated(&mut self, direction: pathlamp_search::Direction) {
        let path = self.current.as_ref();
        if let Some(searched) = path.and_then(|path| self.searched.get_mut(path)) {
            searched.direction = direction;
        }
        self.highlight(true);
    }

    /// The search in progress, when it is in the current document.
    fn live_here(&self) -> Option<&LiveSearch> {
        let live = self.search.as_ref()?;
        (self.current.as_ref() == Some(&live.start.path)).then_some(live)
    }

    /// Has the matches of [`last_query`](Open::last_query) in the current
    /// document highlighted, or none (`search.clear`).
    pub(crate) fn highlight(&mut self, on: bool) {
        let Some((path, revision)) = self.current().map(|d| (d.path.clone(), d.revision)) else {
            return;
        };
        if let Some(live) = self.search.as_mut().filter(|live| live.start.path == path) {
            live.cleared = !on;
        } else if let Some(searched) = self.searched.get_mut(&path) {
            searched.highlighted = on.then_some(revision);
        }
    }

    /// The query whose matches are highlighted in the current document: of
    /// the search in progress in it, else of the last one accepted, unless
    /// that was in another revision.
    fn highlighted(&self) -> Option<&pathlamp_search::Query> {
        if let Some(live) = self.live_here() {
            return (!live.cleared).then(|| live.session.query());
        }
        let document = self.current()?;
        let searched = self.searched.get(&document.path)?;
        (searched.highlighted == Some(document.revision)).then_some(&searched.query)
    }

    /// Whether the matches of the last search accepted in the document at
    /// `path` are highlighted in the text it has now.
    pub(crate) fn keeps_highlights(&self, path: &str) -> bool {
        let revision = self.get(path).map(|document| document.revision);
        let searched = self.searched.get(path);
        searched.is_some_and(|searched| searched.highlighted == revision)
    }

    /// Has them highlighted in the text the document at `path` has now:
    /// for one that has only grown, or is the same text parsed.
    pub(crate) fn highlight_in_new_revision(&mut self, path: &str) {
        let revision = self.get(path).map(|document| document.revision);
        if let Some(searched) = self.searched.get_mut(path) {
            searched.highlighted = revision;
        }
    }

    /// Whether there is anything to look for in
    /// [`highlights`](Open::highlights), or a search in progress that a
    /// command would wait for.
    pub(crate) fn may_have_matches(&self) -> bool {
        self.search.is_some() || self.highlighted().is_some()
    }

    /// The matches to highlight that have to do with the bytes `range` of
    /// the current document, in order. The last ones are kept, and not
    /// looked for again while the query, the text and the range are the same.
    /// An error when the command is put back ([`Patience`]).
    pub(crate) fn highlights(
        &mut self,
        range: std::ops::Range<usize>,
    ) -> Result<&[pathlamp_text::Range], Error> {
        self.highlights_in(vec![range])
    }

    /// [`highlights`](Open::highlights) for several ranges, in order and
    /// apart: each match once.
    pub(crate) fn highlights_in(
        &mut self,
        ranges: Vec<std::ops::Range<usize>>,
    ) -> Result<&[pathlamp_text::Range], Error> {
        self.settled()?;
        self.find_highlights(ranges)?;
        let highlights = self.highlights.as_ref();
        Ok(highlights.map_or(&[], |highlights| &highlights.matches))
    }

    /// Has in `highlights` what [`highlights_in`](Open::highlights_in) asks
    /// for; `None` when nothing is highlighted.
    fn find_highlights(&mut self, ranges: Vec<std::ops::Range<usize>>) -> Result<(), Error> {
        let highlighted = self.highlighted().cloned().zip(self.edition());
        let Some(((query, edition), document)) = highlighted.zip(self.current()) else {
            self.highlights = None;
            return Ok(());
        };
        let same = |kept: &Highlights| {
            kept.query == query && kept.edition == edition && kept.ranges == ranges
        };
        if self.highlights.as_ref().is_some_and(same) {
            return Ok(());
        }
        let matches = self.shown(Question {
            text: document.text.clone(),
            what: What::Shown {
                query: query.clone(),
                ranges: ranges.clone(),
            },
        })?;
        self.highlights = Some(Highlights {
            query,
            edition,
            ranges,
            matches,
        });
        Ok(())
    }

    /// Where the highlighted match starts that is `at` a byte offset, when
    /// that is in the bytes `range` of the current document, else the first
    /// that starts in `range`. An error when the command is put back.
    pub(crate) fn highlight_starting_in(
        &mut self,
        range: std::ops::Range<usize>,
        at: Option<usize>,
    ) -> Result<Option<usize>, Error> {
        self.highlight_starting_in_any(vec![range], at)
    }

    /// [`Self::highlight_starting_in`] one of `ranges`, of which the first with
    /// a match that starts in it says the first. One question to the searcher:
    /// of several, each would give up the one before.
    pub(crate) fn highlight_starting_in_any(
        &mut self,
        ranges: Vec<std::ops::Range<usize>>,
        at: Option<usize>,
    ) -> Result<Option<usize>, Error> {
        self.settled()?;
        // The one a key asked for before the text grew goes on.
        let text = self.current().map(|document| &document.text);
        let text = text.filter(|_| self.need() == Wait::Turn);
        let asked = text.and_then(|text| self.searcher.begins_in(text)).cloned();
        if let Some(asked) = asked {
            return self.starting(asked);
        }
        let Some((query, document)) = self.highlighted().zip(self.current()) else {
            return Ok(None);
        };
        self.starting(Question {
            text: document.text.clone(),
            what: What::Starting {
                query: query.clone(),
                ranges,
                at,
            },
        })
    }

    /// The query `search.next` and `search.prev` use in the current
    /// document: of the search in progress in it, else of the last one
    /// accepted.
    pub(crate) fn last_query(&self) -> Option<&pathlamp_search::Query> {
        if let Some(live) = self.live_here() {
            return Some(live.session.query());
        }
        self.accepted_query()
    }

    /// The query of the last search accepted in the current document.
    pub(crate) fn accepted_query(&self) -> Option<&pathlamp_search::Query> {
        Some(&self.searched.get(self.current.as_ref()?)?.query)
    }

    /// The way `search.next` goes on in the current document: that of the
    /// last search accepted in it, forward while one is in progress.
    pub(crate) fn last_direction(&self) -> pathlamp_search::Direction {
        let path = self.current.as_ref();
        let searched = path.and_then(|path| self.searched.get(path));
        searched
            .filter(|_| self.live_here().is_none())
            .map_or(pathlamp_search::Direction::Forward, |searched| {
                searched.direction
            })
    }

    pub(crate) fn marks(&self) -> &Marks {
        &self.marks
    }

    pub(crate) fn marks_mut(&mut self) -> &mut Marks {
        &mut self.marks
    }

    /// The history entry `delta` steps away (negative: back), if any.
    pub(crate) fn history_entry(&self, delta: i64) -> Option<&Location> {
        self.history.peek(delta)
    }

    /// Moves `delta` steps through the history, leaving the current
    /// location in the entry it leaves (when it is in that entry's file,
    /// see [`HistoryStack`]), and makes the entry reached the
    /// current location, its document `document` added if it is not
    /// open. `document` is the entry's path read again; when that path
    /// resolved to another (a file that has become a link), the entries
    /// of the old path become `document`'s, see
    /// [`arrive`](Open::arrive). `None`, changing nothing, when there is
    /// no such entry. Raises the generation.
    pub(crate) fn step(
        &mut self,
        delta: i64,
        document: impl Into<Arc<Document>>,
    ) -> Option<&Location> {
        let entry = self.history.step(self.leaving(), delta)?.clone();
        Some(self.arrive(&entry.path, document.into()))
    }

    /// The whole history: the entries, the oldest first, and the index of
    /// the current one.
    pub(crate) fn history(&self) -> &HistoryStack {
        &self.history
    }

    /// Like [`step`](Open::step), but to the absolute history `index`.
    /// `None`, changing nothing, when there is no such entry. Raises the
    /// generation.
    pub(crate) fn jump_to(
        &mut self,
        index: usize,
        document: impl Into<Arc<Document>>,
    ) -> Option<&Location> {
        let entry = self.history.jump_to(self.leaving(), index)?.clone();
        Some(self.arrive(&entry.path, document.into()))
    }

    /// Makes the entry the history is at now, which has `path`, the
    /// current location in `document`, added if it is not open. When
    /// `document` has another path, every entry of `path` is moved to
    /// `document`'s, each at the start of its line, or the last line
    /// `document` has, with the top line of its view kept within
    /// `document` too and no anchor, which is text of the old file.
    fn arrive(&mut self, path: &str, document: Arc<Document>) -> &Location {
        if path != document.path {
            self.history.map_path(path, |entry| Location {
                path: document.path.clone(),
                pos: pathlamp_nav::line_start(&document, entry.pos.line),
                anchor: None,
                view: view_in(&document, entry.view),
            });
        }
        self.insert(document);
        self.show_entry()
    }

    /// Makes the entry the history is at, whose document is open, the
    /// current location, brought within what the document shows now
    /// ([`within`]). The entry stays as it is; see
    /// [`leaving`](Open::leaving).
    fn show_entry(&mut self) -> &Location {
        let entry = self.history.current().expect("the history is at an entry");
        let document = self.get(&entry.path).expect("its document is open");
        let (kept, shown) = (entry.clone(), shown_in(document, entry));
        self.show_kept(kept, shown)
    }

    /// Makes `shown` the current location: `kept`, a history entry or where
    /// a search began, brought within what its open document shows now
    /// ([`shown_in`]). Until the reader moves the cursor from there, `kept`
    /// is the place that is left ([`leaving`](Open::leaving)): a directory
    /// that is filtered, or has a folder collapsed, may show it again.
    pub(crate) fn show_kept(&mut self, kept: Location, shown: Location) -> &Location {
        let brought = !same_line_and_col(&kept, &shown);
        self.move_to(shown);
        self.brought_from = brought.then_some(kept);
        self.location.as_ref().expect("it was just set")
    }

    /// The place being left, as the history and the `'` mark record it: the
    /// current location, or the one it was brought from
    /// ([`show_kept`](Open::show_kept)).
    pub(crate) fn leaving(&self) -> Option<Location> {
        self.brought_from.as_ref().or(self.location()).cloned()
    }

    /// Where the history entry the session is at has the cursor: where it
    /// is now. As recorded in the entry when the reader has not moved the
    /// cursor since it was brought from another place
    /// ([`show_kept`](Open::show_kept)), and when the session is in another
    /// file, as after the entry's was closed.
    pub(crate) fn current_entry_pos(&self) -> Option<Pos> {
        let recorded = self.history.current()?;
        let here = self.location().filter(|_| self.brought_from.is_none());
        let here = here.filter(|here| here.path == recorded.path);
        Some(here.unwrap_or(recorded).pos)
    }

    /// What the client reports (`nav.update`): sets the cursor and the
    /// parts of the view it is given, keeping the rest. No history entry
    /// and no new generation. Nothing to do with no current location.
    pub(crate) fn update(
        &mut self,
        pos: Option<Pos>,
        top_line: Option<usize>,
        hscroll: Option<usize>,
    ) {
        let Some(location) = &mut self.location else {
            return;
        };
        if let Some(pos) = pos {
            if pos != location.pos {
                self.brought_from = None;
            }
            location.pos = pos;
        }
        if top_line.is_some() || hscroll.is_some() {
            let view = location.view.get_or_insert(View {
                top_line: 1,
                hscroll: 0,
                ..View::default()
            });
            if let Some(top_line) = top_line {
                *view = View {
                    top_line,
                    hscroll: view.hscroll,
                    ..View::default()
                };
            }
            view.hscroll = hscroll.unwrap_or(view.hscroll);
        }
    }

    /// Sets the rows the client gave with the top line it has just
    /// reported ([`update`](Open::update), which leaves them out). They are
    /// kept with the location, and never read here.
    pub(crate) fn update_rows(&mut self, top_row: Option<usize>, cursor_row: Option<usize>) {
        let view = self.location.as_mut().and_then(|l| l.view.as_mut());
        if let Some(view) = view {
            (view.top_row, view.cursor_row) = (top_row, cursor_row);
        }
    }

    /// Adds `document` unless its path is open already, as the most
    /// recent opening either way, and returns its path. The history's
    /// entries and the marks in a document that is added are brought within
    /// it (not in a directory, see [`keeps_places`]), and the search in
    /// progress in it is made again: it may have changed since it was closed.
    fn insert(&mut self, document: Arc<Document>) -> String {
        let path = document.path.clone();
        self.stdin_taken |= path == STDIN;
        if !self.bring_last(&path) {
            // A directory listed again in the place of an open one is
            // the same opening, one revision higher.
            self.openings.entry(path.clone()).or_insert_with(|| {
                self.opened += 1;
                self.opened
            });
            if document.kind == DocumentKind::Directory || self.has_file(&document) {
                self.entered.push(path.clone());
            }
            self.bring_within(&document);
            self.documents.push(document);
            self.search_again_within(self.documents.len() - 1);
        }
        path
    }

    /// Makes the document at `path` the last of the open ones; whether it
    /// is open.
    fn bring_last(&mut self, path: &str) -> bool {
        let Some(index) = self.documents.iter().position(|d| d.path == path) else {
            return false;
        };
        let existing = self.documents.remove(index);
        self.documents.push(existing);
        true
    }

    /// Brings the history's entries and the marks, `'` included, in
    /// `document` within the text it has now ([`places_in`]), unless it
    /// [`keeps_places`].
    fn bring_within(&mut self, document: &Document) {
        if keeps_places(document) {
            return;
        }
        let path = &document.path;
        let entries = self.history.entries().iter();
        let of_it = entries.filter(|entry| entry.path == *path);
        let held = of_it.chain(self.marks.in_path(path));
        let places = places_in(document, held.map(|location| location.pos));
        let brought = |location: &Location| Location {
            pos: places[&(location.pos.line, location.pos.col)],
            view: view_in(document, location.view),
            ..location.clone()
        };
        self.history.map_path(path, brought);
        self.marks.map_path(path, brought);
    }

    /// Goes on with the search in progress, when it began in the open
    /// document at `index`, in the text that has now, from the place it
    /// began at brought within it: what a reload does with no old text to
    /// find that place again by. The place itself is kept in a document that
    /// [`keeps_places`]; there the search goes on from the entry it began
    /// on, while that is listed.
    fn search_again_within(&mut self, index: usize) {
        let document = &self.documents[index];
        let live = self.search.take_if(|live| live.start.path == document.path);
        let Some(live) = live else {
            return;
        };
        let (start, kept) = if keeps_places(document) {
            let listing = self.directories.get(&document.path);
            let lines = listing.zip(live.entry.as_ref());
            let (shown, listed) = lines.map_or((None, None), |(view, entry)| view.lines_of(entry));
            let on = |line: Option<usize>| line.map(|line| on_line(&live.kept, line));
            let kept = on(listed).unwrap_or_else(|| live.kept.clone());
            let start = on(shown).unwrap_or_else(|| kept.clone());
            (within(document, &start), kept)
        } else {
            let place = within(document, &live.kept);
            (place.clone(), place)
        };
        self.research(LiveSearch {
            start,
            kept,
            ..live
        });
    }

    /// The path of the directory entry the current location is on, unless
    /// that is only where another place was brought
    /// ([`show_kept`](Open::show_kept)); `None` in any other document.
    pub(crate) fn entry_here(&self) -> Option<PathBuf> {
        let location = self.location().filter(|_| self.brought_from.is_none())?;
        let document = self.get(&location.path).filter(|d| keeps_places(d))?;
        let nodes = self.directories.get(&document.path)?.visible();
        let row = location.pos.line.checked_sub(1)?;
        Some(pathlamp_nav::rows(&nodes).get(row)?.1.path.clone())
    }

    /// Standard input and pipes as they arrive.
    pub(crate) fn streams(&self) -> &Streams {
        &self.streams
    }

    pub(crate) fn streams_mut(&mut self) -> &mut Streams {
        &mut self.streams
    }

    /// Whether standard input has been opened in this session, so that
    /// it has been read and cannot be read again; never in a session
    /// that streams it, which keeps what it has read.
    pub(crate) fn stdin_taken(&self) -> bool {
        self.stdin_taken && !self.streams.is_streaming()
    }

    /// Sets whether the files opened are watched.
    pub(crate) fn set_watching(&mut self, watching: bool) {
        self.watching = watching;
    }

    /// Whether the files opened are watched.
    pub(crate) fn is_watching(&self) -> bool {
        self.watching
    }

    /// Notes that the document `path` being opened is a file, and keeps
    /// `read`, what was read of it, for the watch of it.
    pub(crate) fn note_file(&mut self, path: &str, read: Option<Read>) {
        self.let_go(path);
        if let Some(read) = read {
            self.reads.push((path.to_owned(), read));
        }
    }

    /// Lets go of the pipe that was at `path`, where something else is now,
    /// and of what it gave.
    fn let_go(&mut self, path: &str) {
        self.pipes.remove(path);
        self.streams.forget(path);
    }

    /// Notes that the document `path` being opened is read from a pipe
    /// (or is standard input, which no other path is).
    pub(crate) fn note_pipe(&mut self, path: &str) {
        if path != STDIN {
            self.pipes.insert(path.to_owned());
        }
    }

    /// The path of the document the session has for the absolute `path`
    /// without a new open of a file: `path` itself when that is open, else
    /// that of the stream of the pipe at `path`, open or closed, or of one
    /// that has left the disk.
    pub(crate) fn held(&self, path: &str) -> Option<String> {
        if self.get(path).is_some() {
            return Some(path.to_owned());
        }
        if let Some(name) = self.streams.of_pipe(path) {
            return Some(name.to_owned());
        }
        let left = self.streams.is_open(path) && !Path::new(path).exists();
        left.then(|| path.to_owned())
    }

    /// Whether the document at `path`, open or closed, was read from a
    /// pipe that the reader typed.
    pub(crate) fn is_pipe(&self, path: &str) -> bool {
        self.pipes.contains(path)
    }

    /// Whether the open `document` is a file on disk that `doc.reload`
    /// can read again: [`has_file`], and no pipe.
    pub(crate) fn has_file(&self, document: &Document) -> bool {
        has_file(&document.path, document.kind) && !self.is_pipe(&document.path)
    }

    /// Notes that the file of the document `path` was not read again, since
    /// another program holds it.
    pub(crate) fn note_leased(&mut self, path: &str) {
        self.leased.insert(path.to_owned());
    }

    /// The documents noted so since the last call that were not read again
    /// or closed since.
    pub(crate) fn take_leased(&mut self) -> HashSet<String> {
        std::mem::take(&mut self.leased)
    }

    /// The reads kept since the last call, oldest first.
    pub(crate) fn take_reads(&mut self) -> Vec<(String, Read)> {
        std::mem::take(&mut self.reads)
    }

    /// The files and directories that entered the open set, by any
    /// command, since the last call, oldest first: what `doc.opened` is
    /// published for. A document already open does not enter again; one
    /// closed and opened again does. Standard input, pipes, results, help and
    /// a document a git command made are not entries.
    pub(crate) fn take_entered(&mut self) -> Vec<String> {
        std::mem::take(&mut self.entered)
    }

    /// Closes the document at `path`; false when it is not open. If it
    /// was current, the most recently opened remaining document, or
    /// none, becomes current, and the location follows it. One that is
    /// neither a file nor a directory cannot be opened again, and leaves
    /// the history too: the location is then the entry the history is at,
    /// when that is in the document that becomes current.
    pub(crate) fn close(&mut self, path: &str) -> bool {
        let Some(index) = self.documents.iter().position(|d| d.path == path) else {
            return false;
        };
        let document = self.documents.remove(index);
        self.openings.remove(path);
        self.leased.remove(path);
        let leaves_history = document.kind != DocumentKind::Directory && !self.has_file(&document);
        if leaves_history {
            self.history.remove_path(path);
        }
        self.directories.remove(path);
        self.origins.remove(path);
        self.searched.remove(path);
        self.highlights = None;
        self.give_up_other_searches();
        if self.current.as_deref() == Some(path) {
            let fallback = self.documents.last().map(|d| d.path.clone());
            let entry = self.history.current().map(|entry| entry.path.as_str());
            if leaves_history && entry.is_some() && entry == fallback.as_deref() {
                self.show_entry();
            } else {
                self.make_current(fallback);
            }
        }
        true
    }

    pub(crate) fn get(&self, path: &str) -> Option<&Arc<Document>> {
        self.documents.iter().find(|d| d.path == path)
    }

    pub(crate) fn documents(&self) -> &[Arc<Document>] {
        &self.documents
    }

    pub(crate) fn current(&self) -> Option<&Arc<Document>> {
        self.get(self.current.as_deref()?)
    }

    /// The edition of the current document.
    pub(crate) fn edition(&self) -> Option<Edition> {
        self.edition_of(&self.current()?.path)
    }

    /// The edition of the open document at `path`.
    pub(crate) fn edition_of(&self, path: &str) -> Option<Edition> {
        let document = self.get(path)?;
        Some(Edition {
            opening: self.openings.get(&document.path).copied()?,
            revision: document.revision,
        })
    }

    pub(crate) fn location(&self) -> Option<&Location> {
        self.location.as_ref()
    }

    /// Raised each time the session itself moves the current location.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

    /// The generation of the last time the location was put somewhere: a
    /// jump, a step in the history, a search, an opening. A document
    /// replaced in place (a reload, a derived document built afresh, a
    /// directory listed again) raises the generation and not this one,
    /// whatever the place it was re-anchored to.
    pub(crate) fn moved_generation(&self) -> u64 {
        self.moved
    }

    /// The files that became current since the last call, oldest first.
    /// A visit is a change to a different path whose document is a file
    /// ([`has_file`](Open::has_file): not a directory, results, help,
    /// standard input, a pipe or a document a git command made); every
    /// way a document becomes current counts, and moving within one
    /// does not. `Open` does no I/O and has no clock, so the session
    /// stamps and keeps them.
    pub(crate) fn take_visits(&mut self) -> Vec<String> {
        std::mem::take(&mut self.visits)
    }

    fn note_visit(&mut self, path: &str) {
        if self.current.as_deref() == Some(path) || path == STDIN {
            return;
        }
        let is_file = self
            .documents
            .iter()
            .any(|document| document.path == path && self.has_file(document));
        if is_file {
            self.visits.push(path.to_owned());
        }
    }

    fn make_current(&mut self, path: Option<String>) {
        if let Some(path) = &path {
            self.note_visit(path);
        }
        self.location = path.as_ref().map(|path| Location::new(path.clone(), START));
        self.brought_from = None;
        self.current = path;
        self.generation += 1;
        self.moved = self.generation;
    }

    /// Makes `location`'s document, which is open, current at
    /// `location`, raising the generation.
    fn move_to(&mut self, location: Location) -> &Location {
        self.moved = self.generation + 1;
        self.brought_from = None;
        self.re_place(location)
    }

    /// [`move_to`](Open::move_to) for the current document replaced in
    /// place, at `location` in its new text: no move
    /// ([`moved_generation`](Open::moved_generation)).
    fn re_place(&mut self, location: Location) -> &Location {
        self.note_visit(&location.path);
        self.current = Some(location.path.clone());
        self.generation += 1;
        self.location.insert(location)
    }
}

/// Holds on to the history entry the session is at, instead of the one
/// held before, for a client that will go back to it:
/// [`held_history_entry`] says where it is. For a command handler of the
/// client, which has the registry and no session. Not part of the
/// command API.
#[doc(hidden)]
pub fn hold_history_entry(registry: &mut Registry) {
    if let Some(open) = registry.state_mut::<Open>() {
        open.history.hold();
    }
}

/// The index in `nav.history` of the entry held by
/// [`hold_history_entry`], right also after entries were added, evicted
/// or removed; `None` when it has left the history. Not part of the
/// command API.
#[doc(hidden)]
pub fn held_history_entry(registry: &Registry) -> Option<usize> {
    registry.state::<Open>()?.history.held()
}

/// The number of the search in progress (`Session::search_number`) when that
/// is in the current document, for a command handler of the client. Not part
/// of the command API.
#[doc(hidden)]
pub fn search_number(registry: &Registry) -> Option<u64> {
    let live = registry.state::<Open>()?.live_here();
    live.map(|live| live.number)
}

/// `pos`, taken in an earlier text of `document`, in the text it has
/// now: the same line and column, or the start of the line when it no
/// longer has the column, the last line when the document is shorter.
pub(super) fn place_in(document: &Document, pos: Pos) -> Pos {
    places_in(document, std::iter::once(pos))[&(pos.line, pos.col)]
}

/// [`place_in`] for each of `places`, by line and column. A line is
/// walked once for all the places on it, whatever its length.
fn places_in(
    document: &Document,
    places: impl Iterator<Item = Pos>,
) -> BTreeMap<(usize, usize), Pos> {
    let mut found: BTreeMap<_, _> = places
        .map(|pos| {
            let start = pathlamp_nav::line_start(document, pos.line);
            ((pos.line, pos.col), start)
        })
        .collect();
    // The place before, when the line has it; `None` once a line has
    // ended, for all the places left on it.
    let mut before: Option<Pos> = None;
    let mut walked = 0;
    for (&(line, col), place) in &mut found {
        if line != walked {
            walked = line;
            let start = PosSpec::at_line_col(line, 1);
            before = document.text.resolve(&start).ok();
        }
        before = before.and_then(|from| document.text.along_line(from, col).ok());
        *place = before.unwrap_or(*place);
    }
    found
}

/// Whether the places held in `document`, the history's entries, the marks
/// and where a search began, stay as they are when it no longer has them,
/// and only the one shown is brought [`within`] it. So in a directory: a
/// filter or a collapsed folder is there for a while. In any other document
/// that is opened again or replaced they are brought within it for good.
fn keeps_places(document: &Document) -> bool {
    document.kind == DocumentKind::Directory
}

/// The lines of a list's entries, by what makes two of them one: the text
/// and the link's target.
struct Entries<'a>(HashMap<(&'a str, &'a str), usize>);

impl<'a> Entries<'a> {
    fn of(list: &'a Document) -> Entries<'a> {
        let mut lines = HashMap::new();
        for line in 1..=list.blocks.len() {
            if let Some(entry) = entry_on(list, line) {
                lines.entry(entry).or_insert(line);
            }
        }
        Entries(lines)
    }

    /// The line of the entry that is on `line` of `list`.
    fn line_of(&self, list: &'a Document, line: usize) -> Option<usize> {
        self.0.get(&entry_on(list, line)?).copied()
    }
}

/// The text and the link's target of the entry on `line` of `list`, whose
/// blocks are its lines; `None` for a line with no link.
fn entry_on(list: &Document, line: usize) -> Option<(&str, &str)> {
    let block = list.blocks.get(line.checked_sub(1)?)?;
    let mut spans = block.spans.iter();
    spans.find_map(|span| Some((span.text.as_str(), span.link.as_ref()?.target.as_str())))
}

fn same_line_and_col(a: &Location, b: &Location) -> bool {
    (a.pos.line, a.pos.col) == (b.pos.line, b.pos.col)
}

/// `location` moved to `line`, its view by as many lines.
fn on_line(location: &Location, line: usize) -> Location {
    let mut moved = location.clone();
    if let Some(view) = &mut moved.view {
        let top = view.top_line + line;
        view.top_line = top.saturating_sub(location.pos.line).max(1);
    }
    moved.pos.line = line;
    moved
}

/// Where `kept`, a place held in `document`, is shown now: brought
/// [`within`] a document that [`keeps_places`], and itself in any other,
/// where that was done when the text changed.
fn shown_in(document: &Document, kept: &Location) -> Location {
    if keeps_places(document) {
        within(document, kept)
    } else {
        kept.clone()
    }
}

/// `location`, taken in an earlier text of `document`, in the text it has
/// now: the position ([`place_in`]) and the view.
fn within(document: &Document, location: &Location) -> Location {
    Location {
        pos: place_in(document, location.pos),
        view: view_in(document, location.view),
        ..location.clone()
    }
}

/// `view` with its top line in the text `document` has now.
fn view_in(document: &Document, view: Option<View>) -> Option<View> {
    view.map(|view| View {
        top_line: pathlamp_nav::line_start(document, view.top_line).line,
        ..view
    })
}

#[cfg(test)]
mod tests {
    use pathlamp_text::TextStore;

    use super::*;
    use crate::in_turns::in_turns;
    use crate::thread_time::thread_time;

    fn doc(path: &str) -> Document {
        Document::from_text(path, TextStore::from_bytes(b"x\n"))
    }

    fn paths(open: &Open) -> Vec<&str> {
        open.documents().iter().map(|d| d.path.as_str()).collect()
    }

    #[test]
    fn nothing_is_open_at_first() {
        let open = Open::default();
        assert!(open.current().is_none());
        assert!(open.location().is_none());
        assert_eq!(open.generation(), 0);
    }

    #[test]
    fn opening_makes_the_document_current_and_moves_the_location() {
        let mut open = Open::default();
        open.open(doc("/a"));
        assert_eq!(open.current().unwrap().path, "/a");
        let location = open.location().unwrap();
        assert_eq!((location.path.as_str(), location.pos.line), ("/a", 1));
        assert_eq!(open.generation(), 1);
    }

    #[test]
    fn opening_an_open_path_keeps_one_entry_and_raises_the_generation() {
        let mut open = Open::default();
        open.open(doc("/a"));
        open.open(doc("/b"));
        open.open(doc("/a"));
        assert_eq!(paths(&open), ["/b", "/a"]);
        assert_eq!(open.current().unwrap().path, "/a");
        assert_eq!(open.generation(), 3);
    }

    #[test]
    fn closing_the_current_falls_back_to_the_most_recent_remaining() {
        let mut open = Open::default();
        for p in ["/a", "/b", "/c"] {
            open.open(doc(p));
        }
        assert!(open.close("/c"));
        assert_eq!(open.current().unwrap().path, "/b");
        assert_eq!(open.location().unwrap().path, "/b");
        assert!(open.close("/b"));
        assert!(open.close("/a"));
        assert!(open.current().is_none());
        assert!(open.location().is_none());
    }

    #[test]
    fn closing_another_document_leaves_current_and_generation_alone() {
        let mut open = Open::default();
        open.open(doc("/a"));
        open.open(doc("/b"));
        let generation = open.generation();
        assert!(open.close("/a"));
        assert_eq!(open.current().unwrap().path, "/b");
        assert_eq!(open.generation(), generation);
    }

    fn revised(path: &str, text: &str) -> Document {
        Document::from_text(path, TextStore::from_bytes(text.as_bytes()))
    }

    #[test]
    fn a_reload_raises_the_generation_but_is_no_move() {
        let mut open = Open::default();
        open.open(doc("/a"));
        let moved = open.moved_generation();
        for text in ["x\ny\n", "new\nx\ny\n"] {
            let generation = open.generation();
            open.reload(revised("/a", text), &[], &[]).unwrap();
            assert!(open.generation() > generation);
            assert_eq!(open.moved_generation(), moved, "reloaded to {text:?}");
        }
        open.replace_derived(revised("/a", "z\n"));
        assert_eq!(open.moved_generation(), moved, "built afresh");
    }

    #[test]
    fn every_move_after_a_reload_is_told_from_it_also_one_to_the_same_place() {
        let start = Pos {
            offset: 0,
            line: 1,
            col: 1,
        };
        let text = || revised("/a", "x\ny\nz\n");
        let same = || Location::new("/a".to_owned(), start);
        type Move = fn(&mut Open, Location);
        let moves: [(&str, Move); 4] = [
            ("jump", |open, l| {
                open.jump(doc("/a"), l.pos);
            }),
            ("step", |open, _| {
                open.step(-1, doc("/a")).unwrap();
            }),
            ("cursor", Open::move_cursor),
            ("open", |open, _| {
                open.open(doc("/a"));
            }),
        ];
        for (name, go) in moves {
            let mut open = Open::default();
            open.open(text());
            let third = Pos {
                offset: 4,
                line: 3,
                col: 1,
            };
            open.jump(text(), third);
            open.reload(text(), &[], &[]).unwrap();
            let reloaded = open.generation();
            go(&mut open, same());
            assert_eq!(open.moved_generation(), open.generation(), "{name}");
            assert!(open.moved_generation() > reloaded, "{name}");
            open.reload(text(), &[], &[]).unwrap();
            assert!(open.moved_generation() > reloaded, "{name}, then a reload");
            assert!(open.moved_generation() < open.generation(), "{name}");
        }
    }

    #[test]
    fn a_step_to_an_entry_whose_document_has_another_path_goes_there_at_its_line() {
        let text = |path| revised(path, "1\n2\n3\n4\n");
        let third = Pos {
            offset: 4,
            line: 3,
            col: 1,
        };
        let mut open = Open::default();
        open.open(text("/a"));
        open.jump(text("/link"), third);
        open.jump(text("/b"), START);
        assert!(open.close("/link"));

        let reached = open.step(-1, revised("/target", "x\ny\nzz\n")).unwrap();

        assert_eq!(reached.path, "/target");
        assert_eq!((reached.pos.line, reached.pos.offset), (3, 4));
        assert_eq!(open.current().unwrap().path, "/target");
        let paths: Vec<_> = open
            .history()
            .entries()
            .iter()
            .map(|e| e.path.as_str())
            .collect();
        assert_eq!(paths, ["/a", "/target", "/b"], "the entry is the target's");
        open.jump_to(2, text("/b")).unwrap();
        let short = revised("/other", "x");
        assert_eq!(open.jump_to(1, short).unwrap().pos.line, 1, "the last line");
    }

    #[test]
    fn the_entries_of_a_closed_file_that_changed_lie_within_it_once_it_is_open_again() {
        let fourth = Pos {
            offset: 6,
            line: 4,
            col: 1,
        };
        let view = View {
            top_line: 3,
            hscroll: 2,
            ..View::default()
        };
        type Way = fn(&mut Open, Document);
        let ways: [(&str, Way); 2] = [
            ("back", |open, short| {
                open.step(-1, short).unwrap();
            }),
            ("open", |open, short| {
                open.open(short);
            }),
        ];
        for (name, go) in ways {
            let mut open = Open::default();
            open.open(doc("/a"));
            open.jump(revised("/f", "1\n2\n3\n4\n"), fourth);
            open.update(None, Some(view.top_line), Some(view.hscroll));
            open.jump(doc("/b"), START);
            assert!(open.close("/f"));

            go(&mut open, revised("/f", "one\ntwo"));

            let entry = &open.history().entries()[1];
            assert_eq!((entry.pos.line, entry.pos.offset), (2, 4), "{name}");
            let kept = View {
                top_line: 2,
                ..view
            };
            assert_eq!(entry.view, Some(kept), "{name}");
            if name == "back" {
                assert_eq!(open.location(), Some(entry));
            }
        }
    }

    /// `dir.enter` on a link to the directory itself.
    #[test]
    fn a_jump_to_the_directory_shown_listed_again_keeps_the_entry_left() {
        let listing = |text| Document {
            kind: DocumentKind::Directory,
            ..revised("/d", text)
        };
        let full = "1\n2\n3\n4";
        let fourth = Pos {
            offset: 6,
            line: 4,
            col: 1,
        };
        let mut open = Open::default();
        open.open_directory(listing(full), DirView::default());
        open.jump(listing(full), fourth);
        open.jump(listing(full), START);
        open.replace_directory(listing("4"), DirView::default(), 1);
        open.step(-1, listing("4")).unwrap();

        open.jump_directory(listing(full), DirView::default(), 2);

        let entries = open.history().entries().iter();
        let lines: Vec<_> = entries.map(|entry| entry.pos.line).collect();
        assert_eq!(lines, [1, 4, 2]);
    }

    #[test]
    fn the_entries_of_a_derived_document_replaced_in_place_lie_within_it() {
        let fourth = Pos {
            offset: 6,
            line: 4,
            col: 1,
        };
        for left in [true, false] {
            let mut open = Open::default();
            open.jump(revised("results:x", "1\n2\n3\n4\n"), fourth);
            open.jump(doc("/b"), START);
            if !left {
                open.step(-1, doc("results:x")).unwrap();
            }

            open.replace_derived(revised("results:x", "one\ntwo"));

            let entry = &open.history().entries()[0];
            assert_eq!((entry.pos.line, entry.pos.offset), (2, 4), "left: {left}");
        }
    }

    #[test]
    fn the_marks_in_a_derived_document_replaced_in_place_lie_within_it() {
        let fourth = Pos {
            offset: 6,
            line: 4,
            col: 1,
        };
        let marked = Location {
            view: Some(View {
                top_line: 3,
                hscroll: 1,
                ..View::default()
            }),
            ..Location::new("results:x", fourth)
        };
        let elsewhere = Location::new("/closed", fourth);
        let mut open = Open::default();
        open.jump(revised("results:x", "1\n2\n3\n4\n"), fourth);
        open.marks_mut().set('a', marked.clone()).unwrap();
        open.marks_mut().set('A', marked.clone()).unwrap();
        open.marks_mut().set('B', elsewhere.clone()).unwrap();
        open.marks_mut().set_previous(marked);

        open.replace_derived(revised("results:x", "one\ntwo"));

        let found: Vec<_> = open.marks().in_path("results:x").collect();
        assert_eq!(found.len(), 3);
        for mark in found {
            assert_eq!((mark.pos.line, mark.pos.offset), (2, 4));
            assert_eq!(mark.view.unwrap().top_line, 2);
        }
        assert_eq!(open.marks().get('B', None), Some(&elsewhere));
    }

    #[test]
    fn the_view_of_a_derived_document_replaced_in_place_starts_within_it() {
        let mut open = Open::default();
        open.jump(revised("results:x", "1\n2\n3\n4\n"), START);
        open.update(None, Some(4), Some(2));

        open.replace_derived(revised("results:x", "one\ntwo"));

        let kept = View {
            top_line: 2,
            hscroll: 2,
            ..View::default()
        };
        assert_eq!(open.location().unwrap().view, Some(kept));
    }

    /// The list `results:x` of `entries`, each its text and its target.
    fn entries(entries: &[(&str, &str)]) -> Document {
        let entries: Vec<_> = entries
            .iter()
            .map(|(text, target)| super::super::search::Entry {
                text: (*text).to_owned(),
                target: (!target.is_empty()).then(|| (*target).to_owned()),
            })
            .collect();
        super::super::search::results_document("results:x".to_owned(), &entries)
    }

    /// `open`'s place in the list, and the top line of its view.
    fn stands(open: &Open) -> (usize, usize, usize, Option<usize>) {
        let location = open.location().unwrap();
        let top = location.view.map(|view| view.top_line);
        (
            location.pos.line,
            location.pos.col,
            location.pos.offset,
            top,
        )
    }

    #[test]
    fn a_list_refilled_keeps_the_entry_with_its_column_and_its_row() {
        let mut open = Open::default();
        open.jump_derived(entries(&[("one", "/a:1"), ("two", "/b:1"), ("more", "")]));
        let second = open.current().unwrap().text.offset_to_pos(6).unwrap();
        open.update(Some(second), Some(2), None);
        open.marks_mut()
            .set('a', Location::new("results:x", second))
            .unwrap();
        let (moved, revision) = (open.moved_generation(), open.current().unwrap().revision);

        open.refill(entries(&[
            ("one", "/a:1"),
            ("new", "/aa:1"),
            ("two", "/aa:2"),
            ("two", "/b:1"),
        ]));

        assert_eq!(stands(&open), (4, 3, 14, Some(4)));
        assert_eq!(
            open.marks().get('a', Some("results:x")).unwrap().pos.line,
            4
        );
        assert_eq!(open.current().unwrap().revision, revision + 1);
        assert_eq!(open.moved_generation(), moved, "no move");
        assert_eq!(open.history().entries().len(), 1);
    }

    #[test]
    fn a_line_that_is_no_entry_of_the_list_refilled_stays_the_line_or_the_last() {
        let full = [("one", "/a:1"), ("two", "/b:1"), ("more", "")];
        for (now, line) in [
            (&[("a", "/a:2"), ("b", ""), ("c", "")][..], 3),
            (&full[..1], 1),
        ] {
            let mut open = Open::default();
            open.jump_derived(entries(&full));
            let third = open.current().unwrap().text.offset_to_pos(8).unwrap();
            open.update(Some(third), None, None);

            open.refill(entries(now));

            assert_eq!(open.location().unwrap().pos.line, line);
        }
    }

    #[test]
    fn the_same_list_refilled_is_left_as_it_is() {
        let list = [("one", "/a:1"), ("two", "/b:1")];
        let mut open = Open::default();
        open.jump_derived(entries(&list));
        let (generation, edition) = (open.generation(), open.edition());

        open.refill(entries(&list));

        assert_eq!((open.generation(), open.edition()), (generation, edition));
    }

    #[test]
    fn the_matches_highlighted_in_a_list_stay_highlighted_when_it_is_refilled() {
        let mut open = searching("results:x");
        let live = open.end_search().unwrap();
        open.accepted(live);

        open.refill(entries(&[("x", "/a:1"), ("x", "/a:2"), ("ab", "/b:1")]));

        let first = open.highlights(0..9).unwrap().first();
        assert_eq!(first.map(|found| found.start.offset), Some(4));
        assert_eq!(open.location().unwrap().pos.line, 1);
    }

    /// `open` with the document `path` searched for `ab`, begun at its
    /// line 4 in a view from line 3.
    fn searching(path: &str) -> Open {
        let document = revised(path, "x\nab\nx\nx\n");
        let start = Location {
            view: Some(View {
                top_line: 3,
                hscroll: 1,
                ..View::default()
            }),
            ..Location::new(path, document.text.offset_to_pos(7).unwrap())
        };
        let query = pathlamp_search::Query {
            pattern: "ab".into(),
            ..Default::default()
        };
        let direction = pathlamp_search::Direction::Forward;
        let mut open = Open::default();
        open.open(document);
        let kept = start.clone();
        open.set_search(LiveSearch {
            number: 0,
            session: pathlamp_search::Session::new(query, direction, None),
            start,
            kept,
            entry: None,
            cleared: false,
            typed: Vec::new(),
            typed_at: 0,
            fault: None,
            stale: true,
        });
        open.search_on();
        open
    }

    fn assert_searched_again_in_two_lines(open: &mut Open, matched: Option<usize>) {
        let live = open.live_search().unwrap();
        assert_eq!((live.start.pos.line, live.start.pos.offset), (2, 4));
        let kept = View {
            top_line: 2,
            hscroll: 1,
            ..View::default()
        };
        assert_eq!(live.start.view, Some(kept));
        let current = live.session.current().map(|found| found.start.offset);
        assert_eq!(current, matched);
        let highlights = open.highlights(0..usize::MAX).unwrap();
        let first = highlights.first().map(|found| found.start.offset);
        assert_eq!(first, matched);
    }

    #[test]
    fn a_search_in_a_file_opened_again_is_made_again_from_its_start_in_the_new_text() {
        for (text, matched) in [("one\ntwo", None), ("one\nab", Some(4))] {
            let mut open = searching("/f");
            assert!(open.close("/f"));

            open.open(revised("/f", text));

            assert_searched_again_in_two_lines(&mut open, matched);
        }
    }

    #[test]
    fn a_search_in_a_derived_document_replaced_in_place_is_made_again_in_the_new_text() {
        for (text, matched) in [("one\ntwo", None), ("one\nab", Some(4))] {
            let mut open = searching("results:x");

            open.replace_derived(revised("results:x", text));

            assert_searched_again_in_two_lines(&mut open, matched);
        }
    }

    /// Where the matches `open` gives for the bytes `range` start; what it
    /// keeps of them is emptied after, so that an answer kept is none.
    fn highlighted_once(open: &mut Open, range: std::ops::Range<usize>) -> Vec<usize> {
        let matches = open.highlights(range).unwrap().iter();
        let starts = matches.map(|found| found.start.offset).collect();
        if let Some(kept) = &mut open.highlights {
            kept.matches.clear();
        }
        starts
    }

    #[test]
    fn there_may_be_matches_while_a_search_is_on_or_highlighted() {
        let mut open = Open::default();
        open.open(revised("/f", "ab"));
        assert!(!open.may_have_matches(), "no search");

        let mut open = searching("/f");
        assert!(open.may_have_matches(), "a search in progress");
        open.highlight(false);
        assert!(open.may_have_matches(), "it may be waited for");
        let live = open.end_search().unwrap();
        open.accepted(live);
        open.highlight(false);
        assert!(!open.may_have_matches(), "cleared");
        open.highlight(true);
        assert!(open.may_have_matches(), "highlighted");
    }

    #[test]
    fn highlights_are_looked_for_again_only_for_another_query_text_or_range() {
        let mut open = searching("/f");
        assert_eq!(highlighted_once(&mut open, 0..9), [2]);
        assert_eq!(highlighted_once(&mut open, 0..9), [0; 0], "kept");
        assert_eq!(highlighted_once(&mut open, 0..8), [2], "another range");

        let live = open.end_search().unwrap();
        open.accepted(live);
        assert_eq!(highlighted_once(&mut open, 0..8), [0; 0], "accepted");
        open.repeated(pathlamp_search::Direction::Backward);
        assert_eq!(highlighted_once(&mut open, 0..8), [0; 0], "a step");

        open.set_search(searching("/f").end_search().unwrap());
        open.type_pattern("b");
        open.search_on();
        assert_eq!(highlighted_once(&mut open, 0..8), [3], "another query");

        open.reload(revised("/f", "ab\nab\n"), &[], &[]).unwrap();
        assert_eq!(highlighted_once(&mut open, 0..8), [1, 4], "another text");
    }

    #[test]
    fn the_highlight_that_starts_in_a_range_is_the_one_asked_for_else_the_first() {
        // `ab` at 0, 3 and 6.
        let mut open = searching("/f");
        let live = open.end_search().unwrap();
        open.accepted(live);
        open.reload(revised("/f", "ab ab ab\nx"), &[], &[]).unwrap();
        open.highlight(true);

        let starting = |open: &mut Open, range, at| open.highlight_starting_in(range, at).unwrap();
        assert_eq!(starting(&mut open, 0..9, None), Some(0));
        assert_eq!(starting(&mut open, 1..9, None), Some(3));
        assert_eq!(starting(&mut open, 1..9, Some(6)), Some(6));
        assert_eq!(starting(&mut open, 1..9, Some(4)), Some(3), "not a start");
        assert_eq!(starting(&mut open, 1..6, Some(6)), Some(3), "outside");
        assert_eq!(starting(&mut open, 7..11, None), None);

        open.highlight(false);
        assert_eq!(starting(&mut open, 0..9, None), None, "cleared");
    }

    /// A list made again can have the revision it had.
    #[test]
    fn highlights_in_a_derived_document_replaced_in_place_are_of_the_new_text() {
        let mut open = searching("results:x");
        assert_eq!(open.highlights(0..4).unwrap().len(), 1);

        open.replace_derived(revised("results:x", "ab\nab"));

        let first = open.highlights(0..4).unwrap().first().unwrap().start.offset;
        assert_eq!(first, 0);
    }

    #[test]
    fn an_edition_is_of_one_text_also_of_a_path_opened_or_made_again_at_its_first_revision() {
        let mut open = Open::default();
        open.open(revised("/f", "one"));
        let first = open.edition().unwrap();
        open.open(revised("/g", "other"));
        assert_ne!(open.edition().unwrap(), first, "another path");
        open.open(revised("/f", "one"));
        assert_eq!(open.edition().unwrap(), first, "it was open still");

        assert!(open.close("/f"));
        open.open(revised("/f", "two"));
        let again = open.edition().unwrap();
        assert_eq!(again.revision, first.revision, "the premise");
        assert_ne!(again, first, "closed and opened");

        open.jump_derived(revised("results:x", "one"));
        let first = open.edition().unwrap();
        open.jump_derived(revised("results:x", "two"));
        assert_ne!(open.edition().unwrap(), first, "built afresh");
    }

    #[test]
    fn an_open_document_that_is_not_current_has_its_edition_and_a_closed_one_none() {
        let mut open = Open::default();
        open.open(revised("/f", "one"));
        let first = open.edition().unwrap();
        open.open(revised("/g", "other"));
        assert_eq!(open.edition_of("/f"), Some(first));
        assert!(open.close("/f"));
        assert_eq!(open.edition_of("/f"), None);
    }

    #[test]
    fn a_place_the_document_still_has_is_kept_also_after_its_last_line_break() {
        let document = revised("/f", "one\ntwo\n");
        for offset in 0..=document.text.text().len() {
            let pos = document.text.offset_to_pos(offset).unwrap();
            assert_eq!(place_in(&document, pos), pos);
        }
    }

    /// For opening a file with a full history of places in two lines of
    /// 5 MB, each walked about once. Walked once for each place it takes
    /// 2.6 s in a debug build and 1.5 s in a release build.
    const LONG_LINES_BUDGET: std::time::Duration = std::time::Duration::from_millis(500);

    #[test]
    fn a_full_history_in_long_lines_is_kept_within_them_in_about_one_pass() {
        let line = "a\u{e4}bc".repeat(1_000_000);
        let long = revised("/f", &format!("{line}\n{line}"));
        // The first half of the places are in the lines, the rest past
        // their ends. Neighbours are in different lines, so none are joined.
        let col = |n: usize| 3_999_000 + 2 * n;
        let mut open = Open::default();
        let fill = || {
            open = Open::default();
            for n in 0..pathlamp_nav::CAPACITY {
                // Its offset is of another text: the column is what is kept.
                let pos = Pos {
                    offset: 7,
                    line: 1 + n % 2,
                    col: col(n),
                };
                open.history.push(None, Location::new("/f", pos));
            }

            let next = long.clone();
            [thread_time(|| open.insert(next.into())).1]
        };
        let fastest = in_turns(1, fill, |&[took]| took < LONG_LINES_BUDGET);
        let (Ok([took]) | Err([took])) = fastest;

        println!("a full history in two long lines: {took:?}");
        let entries = open.history().entries();
        assert_eq!(entries.len(), pathlamp_nav::CAPACITY);
        for (n, entry) in entries.iter().enumerate() {
            let start = (n % 2) * (line.len() + 1);
            // Every fourth character, the second, is two bytes.
            let within = (col(n) - 1) + (col(n) + 1) / 4;
            let (offset, col) = if n <= 500 { (within, col(n)) } else { (0, 1) };
            let wanted = Pos {
                offset: start + offset,
                line: 1 + n % 2,
                col,
            };
            assert_eq!(entry.pos, wanted, "entry {n}");
        }
        assert!(fastest.is_ok(), "{took:?}");
    }

    /// The time `run` takes on what `set_up` makes, which is not timed.
    /// The tests below compare it with [`walk`], measured in turns with it
    /// on the same machine under the same load, both in the thread's time
    /// on the CPU, and not with a number of
    /// milliseconds: a hosted runner was 38 times slower than a desktop.
    fn timed<T>(set_up: impl FnOnce() -> T, run: impl FnOnce(T)) -> std::time::Duration {
        let made = set_up();
        thread_time(|| run(made)).1
    }

    /// What it takes to walk the last line of `document` once, to its end.
    fn walk(document: &Document) -> std::time::Duration {
        let end = document.text.text().len();
        let end = document.text.offset_to_pos(end).unwrap();
        timed(|| (), |()| assert_eq!(place_in(document, end), end))
    }

    /// Opening a file with every mark set in one line of 25 MB takes about
    /// as long as one walk of the line. Walked once for each mark it takes
    /// 52, so eight is far from both.
    #[test]
    fn every_mark_in_a_long_line_is_kept_within_it_in_about_one_pass() {
        let long = revised("/f", &"a\u{e4}bc".repeat(5_000_000));
        let marked = || {
            let mut open = Open::default();
            let names = ('a'..='z').chain('A'..='Z');
            for (n, name) in names.enumerate() {
                // Its offset is of another text: the column is what is kept.
                let pos = Pos {
                    offset: 7,
                    line: 1,
                    col: 19_999_001 + 4 * n,
                };
                let mark = Location::new("/f", pos);
                open.marks_mut().set(name, mark).unwrap();
            }
            (open, long.clone())
        };

        let mut opened = Open::default();
        let round = || {
            let took = timed(marked, |(mut open, long)| {
                open.insert(long.into());
                opened = open;
            });
            [took, walk(&long)]
        };
        let fastest = in_turns(3, round, |&[took, walk]| took < walk * 8);
        let (Ok([took, walk]) | Err([took, walk])) = fastest;

        println!("every mark in a long line: {took:?}, one walk {walk:?}");
        let marks = opened.marks().in_path("/f");
        // Every fourth character is two bytes.
        let right = marks.filter(|m| m.pos.offset == (m.pos.col - 1) / 4 * 5);
        assert_eq!(right.count(), 52);
        assert!(fastest.is_ok(), "{took:?}, one walk {walk:?}");
    }

    #[test]
    fn a_scroll_in_a_file_is_recorded_also_after_a_view_past_its_end() {
        let text = || revised("/f", "1\n2\n");
        let mut open = Open::default();
        open.open(text());
        open.update(None, Some(4), None);
        open.jump(doc("/b"), START);
        open.step(-1, text()).unwrap();
        open.update(None, Some(1), None);

        open.step(1, doc("/b")).unwrap();

        let view = open.history().entries()[0].view.unwrap();
        assert_eq!(view.top_line, 1);
    }

    /// A step away from a place at the end of a line of 25 MB and one back
    /// take less than a hundredth of a walk of the line. A step that walks
    /// it takes one walk at least, so a quarter is far from both.
    #[test]
    fn a_step_to_or_from_a_far_column_of_a_file_does_not_walk_the_line() {
        let long = revised("/f", &"a\u{e4}bc".repeat(5_000_000));
        let end = long.text.offset_to_pos(long.text.text().len()).unwrap();
        let short = doc("/b");
        let mut open = Open::default();
        open.open(short.clone());
        open.jump(long.clone(), end);

        // Copying the 25 MB is not part of the step.
        let documents = || (short.clone(), long.clone());
        let round = || {
            let took = timed(documents, |(short, long)| {
                open.step(-1, short).unwrap();
                open.step(1, long).unwrap();
            });
            [took, walk(&long)]
        };
        let fastest = in_turns(5, round, |&[took, walk]| took < walk / 4);
        let (Ok([took, walk]) | Err([took, walk])) = fastest;

        println!("a step from a far column and back: {took:?}, one walk {walk:?}");
        assert_eq!(open.location().unwrap().pos, end);
        assert!(fastest.is_ok(), "{took:?}, one walk {walk:?}");
    }

    #[test]
    fn standard_input_is_taken_once_it_was_open_also_after_it_was_closed() {
        let mut open = Open::default();
        open.open(doc("/a"));
        assert!(!open.stdin_taken());
        open.open(doc(STDIN));
        open.jump(doc("/b"), START);
        assert!(open.close(STDIN));
        assert!(open.stdin_taken());
    }

    #[test]
    fn closing_what_is_not_open_changes_nothing() {
        let mut open = Open::default();
        open.open(doc("/a"));
        assert!(!open.close("/z"));
        assert_eq!(paths(&open), ["/a"]);
        assert_eq!(open.generation(), 1);
    }

    #[test]
    fn a_file_becomes_a_visit_once_and_standard_input_never() {
        let mut open = Open::default();
        open.open(doc("/a"));
        open.open(doc("/a"));
        assert_eq!(open.take_visits(), ["/a"]);
        open.open(doc(STDIN));
        assert!(open.take_visits().is_empty());
    }
}
