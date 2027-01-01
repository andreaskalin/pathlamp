//! The session: the registry and every command in it.

use std::ops::Range;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pathlamp_command::{Error, Registry};
use pathlamp_draw::{Bitmap, PictureLook};
use pathlamp_fs::{LeftOut, Untold};
use pathlamp_index::{Provider, SymbolSource};
use serde_json::Value;

use pathlamp_keymap::Key;

use pathlamp_layout::{BlockId, DrawnId, Glyphs};
use pathlamp_model::{Document, DocumentKind, Location};
use pathlamp_platform::regular::with_time_of_its_own;
use pathlamp_platform::sight::Sight;
use pathlamp_text::WidthOptions;

use crate::commands::{
    self, Closed, Edition, FilledList, KeyFeed, Open, Patience, Previews, Providers, Ran, Register,
    SearchTrail, SocketInfo, SocketSlot,
};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::data_outline::DataOutlines;
use crate::draw::{Drawings, ImageStep, Wanted};
use crate::format::{Format, Formats, Looked};
use crate::highlight;
use crate::index::Indexing;
use crate::jobs::{self, Handle, Jobs, State};
use crate::links::{self, Links};
use crate::reading::Readings;
use crate::state::StateDir;
use crate::watch::Watch;

/// A core instance. `pathlamp run` builds one per process and drops it
/// on exit; nothing in it outlives the process.
pub struct Session {
    registry: Registry,
}

/// The state slot of the client's part of the rule below; a slot, so that
/// commands run from inside another command find it.
struct BetweenCommands {
    /// See [`Session::set_between_commands`].
    client: Option<fn(&mut Session)>,
    /// How many calls of [`between_commands`] are in progress.
    depth: usize,
}

/// The state slot of the settings files that were left out.
struct LeftOutFiles {
    untold: Untold,
    /// See [`Session::set_left_out_teller`].
    teller: Option<fn(&str)>,
    /// How many the teller has heard of by name.
    named: usize,
    /// How many there are besides that it has not heard of.
    more: usize,
}

/// The most files left out that a session tells of by name.
const MOST_LEFT_OUT_NAMED: usize = 10;

/// How deep [`between_commands`] may be in itself: the turn that settles
/// between two lines of a program may run the lines of another. A program
/// that runs itself would nest until the stack ends.
const MAX_BETWEEN: usize = 4;

/// Commands run from one request behave as the same commands sent one at
/// a time (`docs/command-api.md`, "Wire protocol"): before a command or a
/// key that follows another inside a handler or a job's follow-up, the
/// turn settles and the client catches up
/// ([`Session::catch_up_client`]), on a session lent `registry` for the
/// purpose. They cost what they cost one at a time, too: a batch that
/// jumps between large documents lays each out. When a hook's lines run,
/// what happens here is not the hook's. The registry goes back even when
/// the client's hook panics.
///
/// Without a client nothing happens, nor deeper than [`MAX_BETWEEN`]: the
/// client then catches up at the end of the request.
pub(crate) fn between_commands(registry: &mut Registry) {
    let Some(slot) = registry.state_mut::<BetweenCommands>() else {
        return;
    };
    if slot.client.is_none() || slot.depth >= MAX_BETWEEN {
        return;
    }
    slot.depth += 1;
    let acting = commands::rest(registry);
    let mut lent = Lent {
        session: Session {
            registry: std::mem::take(registry),
        },
        home: registry,
    };
    lent.session.settle(true);
    lent.session.catch_up_client();
    drop(lent);
    commands::act(registry, acting);
}

/// A session lent a handler's registry for [`between_commands`], which it
/// puts back when dropped.
struct Lent<'r> {
    session: Session,
    home: &'r mut Registry,
}

impl Drop for Lent<'_> {
    fn drop(&mut self) {
        if let Some(slot) = self.session.state_mut::<BetweenCommands>() {
            slot.depth -= 1;
        }
        std::mem::swap(self.home, &mut self.session.registry);
    }
}

impl Session {
    /// A session with every core command registered.
    pub fn new() -> Self {
        Self::with_extensions(&[])
    }

    /// A session with every core command and the commands the
    /// `extensions` register. Clients use this for commands that belong
    /// below core in the crate table (`term.*`, which needs
    /// `pathlamp-term`); the discovery document is built after them, so
    /// they are described and checked like any other command.
    pub fn with_extensions(extensions: &[Register]) -> Self {
        let mut registry = Registry::new();
        commands::register_all(&mut registry, extensions);
        registry
            .insert_state(BetweenCommands {
                client: None,
                depth: 0,
            })
            .expect("one between-commands slot");
        registry
            .insert_state(LeftOutFiles {
                untold: Untold::new(),
                teller: None,
                named: 0,
                more: 0,
            })
            .expect("one slot of the files left out");
        Session { registry }
    }

    /// Like [`with_extensions`](Session::with_extensions), with the
    /// options a startup [`load`](crate::config_files::load) produced.
    pub fn with_config(extensions: &[Register], config: ConfigLoad) -> Self {
        let mut session = Self::with_extensions(extensions);
        *session
            .registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration") = config;
        commands::apply_user_commands(&mut session.registry);
        commands::apply_hooks(&mut session.registry);
        commands::apply_open_with(&mut session.registry);
        commands::apply_user_keys(&mut session.registry);
        commands::apply_rules(&mut session.registry);
        session
    }

    /// What went wrong loading the configuration files, at startup or on
    /// the last `config.reload`.
    pub fn config_issues(&self) -> &[ConfigIssue] {
        &self
            .registry
            .state::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration")
            .issues
    }

    /// Tells the session the control socket it is served on:
    /// `session.info` reports `name`, and user commands get the two as
    /// `PATHLAMP_SOCKET` and `PATHLAMP_SESSION`. Not a command.
    pub fn set_socket(&mut self, path: PathBuf, name: String) {
        self.registry
            .state_mut::<SocketSlot>()
            .expect("the session slot is inserted at registration")
            .0 = Some(SocketInfo {
            path: path.to_string_lossy().into_owned(),
            name,
            renamer: None,
        });
    }

    /// Gives the session what renames its socket file, for
    /// `session.rename`; without a socket ([`Session::set_socket`]) it
    /// is not kept. Not a command.
    pub fn set_renamer(&mut self, renamer: commands::Renamer) {
        if let Some(socket) = self
            .registry
            .state_mut::<SocketSlot>()
            .expect("the session slot is inserted at registration")
            .0
            .as_mut()
        {
            socket.renamer = Some(renamer);
        }
    }

    /// Runs one command; see [`Registry::dispatch`]. Then, as after
    /// every key, job collection and wait, the turn settles.
    pub fn dispatch(&mut self, method: &str, params: Value) -> Result<Value, Error> {
        let result = with_time_of_its_own(|| self.registry.dispatch(method, params));
        self.settle(true);
        result
    }

    /// Sets what the client does between two commands of one request,
    /// after the turn settled: it brings itself up to date with what the
    /// command or key before did, and tells the session where it is, as
    /// between two requests (the front end's `between_commands`). It runs
    /// before each request of a batch but the first, before each line a
    /// user command printed, and before each key of a `keys.feed` call,
    /// also one that runs inside another command (a bound key, the `:`
    /// prompt). Without it a client catches up once, after the last.
    pub fn set_between_commands(&mut self, between: fn(&mut Session)) {
        self.state_mut::<BetweenCommands>()
            .expect("the between-commands slot is inserted at construction")
            .client = Some(between);
    }

    /// The client catches up with a turn that has settled; nothing
    /// without one ([`Session::set_between_commands`]).
    pub(crate) fn catch_up_client(&mut self) {
        let hook = self.registry.state::<BetweenCommands>();
        if let Some(between) = hook.and_then(|slot| slot.client) {
            between(self);
        }
    }

    /// Makes the `results` document `id` current as a jump: one line per
    /// `(text, target)` entry, each a link to its target, a path as
    /// `nav.follow` reads it (`:LINE[:COL]` allowed). For a client with
    /// a list of names the reader gave, the files on the command line:
    /// they are looked at on every server, so none may come from a file.
    /// Not a command.
    pub fn open_list(&mut self, id: &str, entries: &[(String, String)]) {
        let open = self
            .registry
            .state_mut::<Open>()
            .expect("the session slot is inserted at registration");
        commands::jump_list(open, id, entries);
        commands::grow(&mut self.registry);
    }

    /// Makes the `results` document `path` again in place, with what is
    /// known now: no jump and no history entry, and the reader's place on
    /// its entry. Only a list that a `sym.*` command made and whose answer
    /// was not complete, `None` for any other; an error leaves it as it
    /// was. When the index of the list's project is not there, the list is
    /// left as it is and the index awaited, started again when another
    /// project's took its place. For a client whose reader has the list in
    /// front when what it waited for is there. Not a command.
    #[doc(hidden)]
    pub fn fill_list(&mut self, path: &str) -> Option<Result<FilledList, Error>> {
        let filled = with_time_of_its_own(|| commands::fill_list(&mut self.registry, path));
        self.settle(true);
        filled
    }

    /// The root of the project that a name on `line` of the open `results`
    /// document `path` is looked up in, as `sym.definition` does there: that
    /// of the file the line links to, else the one the list was made for.
    /// `None` for any other document. For a client that asks again what was
    /// asked there. Not a command.
    #[doc(hidden)]
    pub fn project_in_list(&self, path: &str, line: usize) -> Option<PathBuf> {
        commands::project_in_list(self.open(), path, line)
    }

    /// The settings files of a project (`.editorconfig`, the ignore files,
    /// `tags`) that were left out since the last call because they are no
    /// regular files or too large, each told once in a session; so are the
    /// files of the state directory that are kept aside or not written
    /// over. For a client that shows them; none once there is a teller
    /// ([`Session::set_left_out_teller`]). Not a command.
    pub fn take_left_out(&mut self) -> Vec<LeftOut> {
        self.left_out().untold.take()
    }

    /// Has `teller` given a line for each file that
    /// [`Session::take_left_out`] would give, as each turn settles, up to
    /// ten in the session; then a line that says how many more there are,
    /// once no job is walking a project. For a session that no reader
    /// looks at. Not a command.
    pub fn set_left_out_teller(&mut self, teller: fn(&str)) {
        self.left_out().teller = Some(teller);
    }

    fn left_out(&mut self) -> &mut LeftOutFiles {
        self.registry
            .state_mut::<LeftOutFiles>()
            .expect("the slot of the files left out is inserted at construction")
    }

    fn tell_left_out(&mut self) {
        let files = self.left_out();
        let Some(teller) = files.teller else {
            return;
        };
        for file in files.untold.take() {
            if file.of_state() {
                teller(&file.to_string());
            } else if files.named < MOST_LEFT_OUT_NAMED {
                files.named += 1;
                teller(&file.to_string());
            } else {
                files.more += 1;
            }
        }
        if files.more == 0 || self.is_walking() {
            return;
        }
        teller(&match std::mem::take(&mut self.left_out().more) {
            1 => "1 more file is left out".to_owned(),
            more => format!("{more} more files are left out"),
        });
    }

    /// Whether a job that walks a project is running.
    fn is_walking(&self) -> bool {
        let walks = ["fs.list", "search.files", "search.tree", "sym.index"];
        self.jobs_as_known().iter().any(|(_, command, state)| {
            *state == State::Running && walks.contains(&command.as_str())
        })
    }

    /// Whether `session.close` has run. The session's owner ends it
    /// after the batch of commands in hand.
    pub fn is_closed(&self) -> bool {
        self.registry
            .state::<Closed>()
            .expect("the session slot is inserted at registration")
            .0
    }

    /// Feeds one key, as typed, to the keymap `keys.feed` uses, and runs
    /// what it resolves to. An event loop calls this for each key, arms
    /// the returned `pending_timeout`, and calls [`key_timeout`] when it
    /// elapses first.
    ///
    /// [`key_timeout`]: Session::key_timeout
    pub fn feed_key(&mut self, key: Key) -> KeyFeed {
        let fed = commands::feed_key(&mut self.registry, key);
        self.settle(true);
        fed
    }

    /// The pending-sequence timeout elapsed with no further key: runs
    /// the pending binding, if the pending sequence is one.
    pub fn key_timeout(&mut self) -> Vec<Ran> {
        let ran = commands::key_timeout(&mut self.registry);
        self.settle(true);
        ran
    }

    /// The count and keys typed so far and not yet resolved, as the
    /// keymap displays them (`2`, `2g`, `gg`); empty when nothing is
    /// pending. What a status line shows.
    pub fn pending_keys(&self) -> String {
        commands::pending(&self.registry)
    }

    /// Drops the count and keys typed so far and not yet resolved: what
    /// arrived meanwhile (a paste) was not a key, so the sequence is
    /// over.
    pub fn reset_keys(&mut self) {
        commands::contexts_mut(&mut self.registry);
    }

    /// The document that `doc.parse` returns for the file `path` or `-`, as it
    /// is and not through JSON, for a caller that shows it once: nothing is
    /// opened. The errors are those of `doc.parse`. Not part of the command
    /// API.
    #[doc(hidden)]
    pub fn parse(&self, path: &str) -> Result<Arc<Document>, Error> {
        let threshold = self
            .registry
            .state::<ConfigLoad>()
            .map_or(ConfigLoad::DEFAULT_LONG_LINE_THRESHOLD, |config| {
                config.long_line_threshold()
            });
        with_time_of_its_own(|| commands::parse(self.open(), path, threshold))
    }

    /// The current document, as `doc.open` holds it; `None` when no
    /// document is open. What a client shows: it never reads the file
    /// again.
    ///
    /// A markdown document comes with the implicit links found so far
    /// (`doc.links`) woven in, unless the option `nav.implicit_links`
    /// is off: the one the detection job wove, or, in a session without
    /// a loop, one made for this call. When there are none it is the
    /// document that `doc.open` holds. Either is shared, not copied, and
    /// stays as it is after a reload, which puts another in its place.
    pub fn current_document(&self) -> Option<Arc<Document>> {
        links::current(&self.registry)
    }

    /// The current document with its implicit links woven in, as the
    /// detection job wove them: what [`current_document`] gives then.
    /// `None` unless the session holds such a document
    /// for the current revision (no loop, no links found, the option
    /// `nav.implicit_links` off).
    ///
    /// [`current_document`]: Session::current_document
    pub fn current_woven(&self) -> Option<Arc<Document>> {
        let document = self.open().current()?;
        if !links::shown_in(&self.registry, document) {
            return None;
        }
        let links = self.registry.state::<Links>()?;
        links.woven(&document.path, document.revision)
    }

    /// The current document as `doc.open` holds it, borrowed, without
    /// the implicit links [`current_document`] weaves in; `None` when no
    /// document is open. For what reads only its id, path, revision or
    /// kind.
    ///
    /// [`current_document`]: Session::current_document
    pub fn current_plain(&self) -> Option<&Document> {
        self.open().current().map(|document| &**document)
    }

    /// What `doc.outline` has for the open markdown document at `path`, when
    /// the job that parsed the file made it: as a result of the command a
    /// large document's takes the loop several frames. Not part of the command
    /// API.
    #[doc(hidden)]
    pub fn headings_made(&self, path: &str) -> Option<Arc<Vec<pathlamp_markdown::Heading>>> {
        let document = self.open().get(path)?;
        let made = || crate::reading::headings(&self.registry, path);
        (document.kind == DocumentKind::Markdown).then(made)?
    }

    /// Whether `doc.outline` may have headings for the document at `path`:
    /// false for an open one that is known to have none, so that a client
    /// need not ask. Not part of the command API.
    #[doc(hidden)]
    pub fn may_have_outline(&self, path: &str) -> bool {
        commands::may_have_outline(self.open(), path)
    }

    /// The edition of the current document, for a client that keeps
    /// something made of its text: while it is the same, so is the text.
    /// Not part of the command API.
    #[doc(hidden)]
    pub fn current_edition(&self) -> Option<Edition> {
        self.open().edition()
    }

    /// [`Session::current_edition`] of the open document at `path`,
    /// current or not; `None` when it is not open. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn edition_of(&self, path: &str) -> Option<Edition> {
        self.open().edition_of(path)
    }

    /// The edition of the open document at `path` before this one, when its
    /// change marks are those of this one: the document of a large file that
    /// has been parsed has the text it had. `None` for any other, and for a
    /// kind that has no marks. Not part of the command API.
    #[doc(hidden)]
    pub fn edition_marked_alike(&self, path: &str) -> Option<Edition> {
        let mut edition = self.edition_of(path)?;
        let marked = commands::marked_kind(self.open().get(path)?.kind);
        if !marked || !crate::was_exchanged(&self.registry, path, edition.revision) {
            return None;
        }
        edition.revision -= 1;
        Some(edition)
    }

    /// The current document as formatted data (`view.format`): made
    /// once for its revision, and again after a reload; [`Format::Pending`]
    /// while a large document's job runs. [`Format::NotData`] when no
    /// document is open.
    pub fn format(&mut self) -> Format {
        Formats::make_current(&mut self.registry)
    }

    /// What is known of the current document's plan, without starting a
    /// job: after one that [`Session::format`] started was cancelled or
    /// failed, `format` asked again starts another. For a client that is
    /// not to try again by itself.
    pub fn look_at_format(&mut self) -> Looked {
        Formats::look(&mut self.registry)
    }

    /// The drawings there are of the diagrams and the formulas of
    /// `document`, for a client that lays it out at `width` columns with
    /// `glyphs`, its text `measured` so, and hands them to the layout
    /// (`LayoutOptions::drawings`). Those that are missing are started as
    /// jobs (`doc.draw`), the blocks `on_screen` first, with all formulas in
    /// them; a client asks again when a job has ended. With them whether one
    /// had come since it asked last, or was started now. Each time is as after a
    /// move of the reader ([`drawings_at`](Session::drawings_at)). None while
    /// `view.draw` is false. Not part of the command API.
    #[doc(hidden)]
    pub fn drawings(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: Glyphs,
        on_screen: &[BlockId],
    ) -> (pathlamp_layout::Drawings, bool) {
        let whole = on_screen.iter().map(|block| block.as_str().into());
        let on_screen: Vec<DrawnId> = whole.collect();
        self.drawings_at(document, width, measured, glyphs, &on_screen, true)
    }

    /// The [`drawings`](Session::drawings) for a client that says which part of
    /// a paragraph is `on_screen`, by places in it: of a long one only the
    /// formulas that begin at one of them are first. It also says whether the
    /// reader `has_moved` since it asked last, or chose another size or text,
    /// and not only the layout, which changes when drawings come: a diagram
    /// that was dropped for want of room is not drawn again before that. Not
    /// part of the command API.
    #[doc(hidden)]
    pub fn drawings_at(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: Glyphs,
        on_screen: &[DrawnId],
        has_moved: bool,
    ) -> (pathlamp_layout::Drawings, bool) {
        let wanted = Wanted::Started {
            on_screen,
            has_moved,
        };
        Drawings::of_view(
            &mut self.registry,
            document,
            width,
            measured,
            glyphs,
            wanted,
        )
    }

    /// The [`drawings`](Session::drawings) known already: none that came
    /// since a client asked last, and none is started. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn known_drawings(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: Glyphs,
    ) -> pathlamp_layout::Drawings {
        let (registry, wanted) = (&mut self.registry, Wanted::Known);
        Drawings::of_view(registry, document, width, measured, glyphs, wanted).0
    }

    /// Whether it is known that the block `id` of `document`, or the formula
    /// in a paragraph, cannot be drawn, however wide a client is; so it is with
    /// every formula while there are no pictures. Not part of the command API.
    #[doc(hidden)]
    pub fn cannot_be_drawn(&self, document: &Document, id: impl Into<DrawnId>) -> bool {
        let (slot, id) = (self.registry.state::<Drawings>(), id.into());
        slot.is_some_and(|slot| slot.cannot_be_drawn(document, &id))
    }

    /// Whether a job draws for `document`, or is to be started for it: more
    /// drawings may come than a client was given last. Not while `view.draw` is
    /// false, for a document that is not open in this revision, nor for what is
    /// left out for the limit of drawings or pictures. Not part of the command API.
    #[doc(hidden)]
    pub fn drawings_under_way(&self, document: &Document) -> bool {
        let wanted = Drawings::are_wanted(&self.registry);
        let slot = self.registry.state::<Drawings>().filter(|_| wanted);
        slot.is_some_and(|slot| slot.is_under_way(document))
    }

    /// Has the main loop turn once more, as the end of a job does: for a
    /// client that left something for after its frame. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn turn_again(&mut self) {
        let wake = self.jobs().waker();
        wake();
    }

    /// [`drawings`](Session::drawings), all there will be, but never a
    /// picture: waits for the jobs on this thread, for a caller with no loop
    /// that shows text. Not part of the command API.
    #[doc(hidden)]
    pub fn all_drawings(
        &mut self,
        document: &Document,
        width: usize,
        measured: WidthOptions,
        glyphs: Glyphs,
    ) -> pathlamp_layout::Drawings {
        loop {
            let (registry, wanted) = (&mut self.registry, Wanted::StartedText);
            let (drawn, _) = Drawings::of_view(registry, document, width, measured, glyphs, wanted);
            // Turned off, what is under way is not asked for again.
            let wanted = Drawings::are_wanted(&self.registry);
            let slot = self.registry.state::<Drawings>().filter(|_| wanted);
            let Some(slot) = slot else {
                return drawn;
            };
            let Some(job) = slot.awaited(document) else {
                if slot.puts_off(document) {
                    std::thread::sleep(Duration::from_millis(1));
                    continue;
                }
                return drawn;
            };
            let job = job.to_owned();
            // A job that fails has the block stay its source.
            let _ = self.wait_job(&job, None);
        }
    }

    /// The current location, or `None` when no document is open.
    pub fn current_location(&self) -> Option<&Location> {
        self.open().location()
    }

    /// The line of the entry of `nav.history` the session is at, without a
    /// copy of the list; `None` while the history is empty. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn current_history_line(&self) -> Option<usize> {
        self.open().current_entry_pos().map(|pos| pos.line)
    }

    /// The texts of the headings enclosing the cursor, outermost first:
    /// the `heading_trail` of `nav.breadcrumbs`, without looking its path
    /// up in the file system. Not part of the command API.
    #[doc(hidden)]
    pub fn heading_trail(&self) -> Vec<String> {
        let trail = commands::heading_trail(&self.registry).into_iter();
        trail.map(|heading| heading.text).collect()
    }

    /// Raised each time a command moves the current location (the
    /// `generation` of `session.info`); a client that sees it change
    /// shows the current document at the location.
    pub fn generation(&self) -> u64 {
        self.open().generation()
    }

    /// The generation ([`Session::generation`]) of the last command that
    /// moved the location somewhere, where a reload only finds the same
    /// place again in the new text. A view that catches up with several
    /// commands at once sees with it whether a reload of the document it
    /// shows was all there was. Not part of the command API.
    #[doc(hidden)]
    pub fn moved_generation(&self) -> u64 {
        self.open().moved_generation()
    }

    /// Where the incremental search in progress began (`search.start`),
    /// found again after a reload: what `search.abort` goes back to;
    /// `None` without a search. A view that shows the place it began at
    /// again while it is typed asks it. Not part of the command API.
    #[doc(hidden)]
    pub fn search_start(&self) -> Option<&Location> {
        self.open().live_search().map(|live| &live.start)
    }

    /// The location the search in progress is at: its current match, or
    /// where it began when there is none. `None` without a search, and when
    /// another command has moved the location since the search did
    /// (`nav.update`, by which a client reports its view, does not). After a
    /// reload it may be another than the current location, which is only
    /// the same text found again. Not part of the command API.
    #[doc(hidden)]
    pub fn search_location(&self) -> Option<Location> {
        self.open().search_location()
    }

    /// Whether `search.matches` may have a match to return: a search is in
    /// progress, or the matches of the last one are highlighted in the
    /// current document. Not part of the command API.
    #[doc(hidden)]
    pub fn may_have_matches(&self) -> bool {
        self.open().may_have_matches()
    }

    /// The number of the search in progress, which stands for the place it
    /// began at: `search.start` over a search in progress goes on from that
    /// one's place and has its number. Not part of the command API.
    #[doc(hidden)]
    pub fn search_number(&self) -> Option<u64> {
        self.open().live_search().map(|live| live.number)
    }

    /// The number of the search, in progress or just ended, that moved the
    /// location last and put it back where it began, cancelled or without a
    /// match. `None` when it is at a match, also one at that very place,
    /// and when another command moved the location. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn search_returned(&self) -> Option<u64> {
        self.open().search_returned()
    }

    /// Whether the last command that moved the location accepted a search
    /// (`search.accept`, or the search prompt's repeat of one): a jump in
    /// the history that a view follows as a search all the same. Not part
    /// of the command API.
    #[doc(hidden)]
    pub fn search_accepted(&self) -> bool {
        self.open().search_accepted()
    }

    /// What the searches have done: a client that shows something for as long
    /// as a search does sees with it what has changed. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn search_trail(&self) -> SearchTrail {
        self.open().search_trail()
    }

    /// Puts the location at [`Session::search_location`], as a key typed
    /// into the search would; nothing when there is none. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn show_search(&mut self) {
        self.open_mut().show_search();
    }

    fn open(&self) -> &Open {
        self.registry
            .state::<Open>()
            .expect("the session slot is inserted at registration")
    }

    fn open_mut(&mut self) -> &mut Open {
        self.registry
            .state_mut::<Open>()
            .expect("the session slot is inserted at registration")
    }

    /// A client's own state slot, for changing between dispatches (the
    /// view's size, say). `None` when no extension inserted it.
    pub fn state_mut<S: 'static>(&mut self) -> Option<&mut S> {
        self.registry.state_mut()
    }

    /// The active key contexts, innermost last, for the client to push
    /// and pop (a focused pane's context, a prompt's). Keys resolve in
    /// the innermost one. Taking it drops any half-typed key sequence, so
    /// call it only when the context is about to change.
    pub fn key_contexts_mut(&mut self) -> &mut pathlamp_keymap::ContextStack {
        commands::contexts_mut(&mut self.registry)
    }

    /// The active key contexts, as
    /// [`key_contexts_mut`](Session::key_contexts_mut) gives them, for a
    /// change that is not the reader's going elsewhere, and may come while
    /// they type: a count typed goes on, and a sequence half typed ends by
    /// the bindings it began with.
    pub fn key_contexts_mut_keeping_typed(&mut self) -> &mut pathlamp_keymap::ContextStack {
        commands::contexts_mut_keeping_typed(&mut self.registry)
    }

    /// Sets what a job's worker calls once it has finished: the main
    /// loop posts itself an event and then calls
    /// [`collect_jobs`](Session::collect_jobs). Workers call it from
    /// their own threads.
    pub fn set_job_waker(&mut self, waker: impl Fn() + Send + 'static) {
        self.jobs().set_waker(Box::new(waker));
        let waker = self.jobs().waker();
        self.open_mut().searcher_mut().set_waker(waker);
    }

    /// Sets what the file watcher calls, from its own thread, with the
    /// path of an open document that changed on disk, or `-` when more of
    /// standard input has arrived. Without one, nothing is watched and
    /// standard input is read to its end.
    pub fn set_change_poster(&mut self, poster: impl Fn(String) + Send + Sync + 'static) {
        let poster: crate::stream::Poster = std::sync::Arc::new(poster);
        let open = self
            .registry
            .state_mut::<Open>()
            .expect("the open documents are inserted at registration");
        open.set_watching(true);
        open.streams_mut()
            .set_poster(std::sync::Arc::clone(&poster));
        self.registry
            .state_mut::<Watch>()
            .expect("the watch slot is inserted at registration")
            .set_poster(poster);
        self.sync_watch();
    }

    /// Says that standard input carries the requests the client gives
    /// this session, so that there is no document there: in a session
    /// without a change poster, a command that would read `-` is then
    /// 1003 `doc.unreadable`, at once.
    pub fn set_stdin_holds_requests(&mut self) {
        self.registry
            .state_mut::<Open>()
            .expect("the open documents are inserted at registration")
            .streams_mut()
            .set_holds_requests();
    }

    /// Replaces what starts the file watcher, which is the system's
    /// own by default: for a test that needs a watcher that fails, or
    /// an embedder with a watcher of its own. Watching starts again
    /// from the open files.
    pub fn set_watcher_factory(&mut self, factory: crate::watch::WatcherFactory) {
        self.registry
            .state_mut::<Watch>()
            .expect("the watch slot is inserted at registration")
            .set_factory(factory);
        self.sync_watch();
    }

    /// Replaces what starts the change feed's tree watcher, which is the
    /// system's own by default: for a test that pushes changes itself,
    /// or an embedder with a watcher of its own.
    pub fn set_tree_watcher_factory(&mut self, factory: crate::TreeWatcherFactory) {
        commands::set_tree_watcher_factory(&mut self.registry, factory);
    }

    /// Why the open file `path` is not watched for changes, as the
    /// failed watch said it; `None` when it is watched, is not a file,
    /// or nothing watches (no change poster). Retried after every
    /// command.
    pub fn watch_failure(&self, path: &str) -> Option<&str> {
        self.registry.state::<Watch>()?.failure(path)
    }

    /// Whether the open document at `path` is a pipe that is read as it
    /// arrives, as standard input is.
    pub fn is_pipe(&self, path: &str) -> bool {
        self.open().is_pipe(path)
    }

    /// Why the file of the open document at `path` cannot be read again,
    /// when it has become a named pipe, a socket or a device; `None` for
    /// any other, and for a document that is no file. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn file_refusal(&self, path: &str) -> Option<String> {
        let open = self.open();
        let document = open.get(path).filter(|document| open.has_file(document))?;
        commands::file_refusal(&document.path)
    }

    /// Why the document at `path` was not read again, when a reload of it
    /// since the last call failed because another program holds the file.
    /// Not part of the command API.
    #[doc(hidden)]
    pub fn take_leased_reload(&mut self, path: Option<&str>) -> Option<String> {
        let leased = self.open_mut().take_leased();
        path.filter(|path| leased.contains(*path))
            .map(|_| commands::leased_refusal())
    }

    /// Says that nobody asked for the commands that run from now on, until
    /// [`Session::take_unasked`]: the watcher's reload, which
    /// [`crate::was_unasked`] tells of when a job makes it. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn set_unasked(&mut self) {
        self.readings().set_unasked(true);
    }

    /// Whether nobody asked for the commands since [`Session::set_unasked`];
    /// somebody does for those after this. Not part of the command API.
    #[doc(hidden)]
    pub fn take_unasked(&mut self) -> bool {
        self.readings().set_unasked(false)
    }

    /// Whether the document at `path` was not read again when a job on it
    /// ended, since the last call, although its file had changed meanwhile: the
    /// file could not be read. Not part of the command API.
    #[doc(hidden)]
    pub fn take_unread_again(&mut self, path: Option<&str>) -> bool {
        let unread = self.readings().take_unread();
        path.is_some_and(|path| unread.contains(path))
    }

    fn readings(&mut self) -> &mut Readings {
        self.registry
            .state_mut::<Readings>()
            .expect("the reading slot is inserted at registration")
    }

    /// The after-steps that end a turn, whatever started it: the
    /// follow-ups of the jobs whose results are in run, what was cancelled of
    /// the reading of large files is forgotten, the links asked
    /// for while a job looked at an older text are looked for if it ended
    /// without a result, the change feed publishes the changes its watcher
    /// queued, the documents
    /// entered are published, the hooks of the events published run, the
    /// results documents grow, and the open files get their change marks
    /// asked for (`git.marks`). Then the watch follows the open
    /// documents: always with `always_sync`, otherwise only when a
    /// follow-up ran or the feed published (job collection that finished
    /// nothing changed no document). Last, the teller hears of the
    /// settings files left out.
    fn settle(&mut self, always_sync: bool) {
        let followed = jobs::follow_up(&mut self.registry);
        crate::reading::forget_cancelled(&mut self.registry);
        commands::carry_out_asks(&mut self.registry);
        let drained = commands::drain_changes(&mut self.registry);
        commands::note_reads(&mut self.registry);
        commands::publish_entered(&mut self.registry);
        commands::run_hooks(&mut self.registry);
        commands::grow(&mut self.registry);
        commands::sync_marks(&mut self.registry);
        if always_sync || followed || drained {
            self.sync_watch();
        }
        self.tell_left_out();
    }

    /// Records the files that became current (`nav.visited`), and makes
    /// the watched files those of the open file documents; done after
    /// every command, so both hold however a document got in or out of
    /// the open set.
    fn sync_watch(&mut self) {
        commands::record_visits(&mut self.registry);
        if !self.registry.state::<Watch>().is_some_and(Watch::is_active) {
            return;
        }
        let open = self.open();
        let files: Vec<String> = open
            .documents()
            .iter()
            .filter(|document| open.has_file(document))
            .map(|document| document.path.clone())
            .collect();
        if let Some(watch) = self.registry.state_mut::<Watch>() {
            watch.sync(&files);
        }
    }

    /// Takes in what the search worker has found, and applies the outcomes
    /// of the jobs whose workers have finished,
    /// runs their follow-ups, and publishes their `job.finished` events.
    pub fn collect_jobs(&mut self) {
        self.open_mut().collect_search();
        self.jobs().collect();
        self.settle(false);
    }

    /// Takes in what jobs have reported by now, without waiting for any,
    /// and tells the teller of the files left out. Runs no follow-up: for
    /// an owner that takes no more requests, at the end of `run --batch`.
    pub fn take_last_reports(&mut self) {
        self.jobs().collect();
        self.tell_left_out();
    }

    /// Waits on this thread until job `job` finishes, for at most
    /// `timeout` (`None`: no limit), and returns what `job.wait` would:
    /// its result, its error, or 1005 when it was cancelled or time ran
    /// out; 1001 for an unknown job. Only for an owner with no loop to
    /// keep serving, such as `pathlamp run --wait` and `run --batch`.
    pub fn wait_job(&mut self, job: &str, timeout: Option<Duration>) -> Result<Value, Error> {
        let deadline = timeout.map(|t| Instant::now() + t);
        let outcome = loop {
            let waited = self.jobs().wait(job, deadline);
            jobs::follow_up(&mut self.registry);
            if let Some(outcome) = waited {
                break outcome;
            }
        };
        self.settle(true);
        outcome
    }

    /// Starts highlighting the code of the open document `path`
    /// (`None`: the current one) as a job, and returns its handle at
    /// once. The chunks nearest `viewport`, 1-based document lines with
    /// the end excluded, are highlighted first; each arrives as a
    /// `doc.progressed` event with its token spans. A job already
    /// highlighting the document is cancelled, as closing the document
    /// cancels this one. 1001 when the document is not open.
    pub fn highlight(
        &mut self,
        path: Option<&str>,
        viewport: Option<Range<usize>>,
    ) -> Result<Handle, Error> {
        highlight::start(&mut self.registry, path, viewport)
    }

    /// Sets a hook that every highlighting job's worker calls once, on
    /// its own thread, before it highlights anything. A test holds a
    /// job with it: while the hook waits, the job is running and has
    /// extracted nothing. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_highlighting(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<highlight::Highlights>()
            .expect("the highlighting slot is inserted at registration")
            .hold(hook);
    }

    /// Sets a hook that every formatting job's worker calls once, on its
    /// own thread, before it makes the plan. A test holds a job with
    /// it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_formatting(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<Formats>()
            .expect("the format slot is inserted at registration")
            .hold(hook);
    }

    /// Sets a hook that the worker of every job that parses a large file
    /// (`doc.read`) calls once, on its own thread, before it parses. A test
    /// holds a job with it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_reading(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.readings().hold(hook);
    }

    /// Sets a hook that every drawing job's worker calls once, on its
    /// own thread, before it draws. A test holds a job with it. Not part
    /// of the command API.
    #[doc(hidden)]
    pub fn hold_drawing(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .hold(hook);
    }

    /// Has the client be one that shows pictures, and gives each formula
    /// that is a block, by its TeX, the size of its picture, where `of` has
    /// one: [`drawings`](Session::drawings) has it from the next time it is
    /// asked, and the core draws none itself. For a test. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn set_pictures(
        &mut self,
        of: impl Fn(&str) -> Option<pathlamp_layout::PictureSize> + Send + Sync + 'static,
    ) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .set_pictures(of);
    }

    /// The same for the formulas within a line of text, in a paragraph, a
    /// heading and the cell of a table: a picture of one row has its place
    /// there. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn set_pictures_in_lines(
        &mut self,
        of: impl Fn(&str) -> Option<pathlamp_layout::PictureSize> + Send + Sync + 'static,
    ) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .set_pictures_in_lines(of);
    }

    /// Tells what the client's pictures are for: the size of a cell and the
    /// ink. From then on [`drawings`](Session::drawings) has the size of each
    /// formula whose bitmap is there for that, and starts those that are
    /// missing. `None`, as it is at first: the client shows no pictures, and
    /// none is made. Not part of the command API.
    #[doc(hidden)]
    pub fn show_pictures(&mut self, look: Option<PictureLook>) {
        Drawings::show_pictures(&mut self.registry, look);
    }

    /// Tells how many rows the area has that the client shows a document in,
    /// and that it shows the images of one. From then on
    /// [`drawings`](Session::drawings) has the size of each that may have a
    /// picture, as soon as its file has told it, and
    /// [`bitmap`](Session::bitmap) its picture when it is decoded. Another
    /// height makes no other picture anew than those whose room it changes.
    /// `None`, as it is at first: no image file is looked at. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn show_images(&mut self, rows: Option<u16>) {
        Drawings::show_images(&mut self.registry, rows);
    }

    /// Sets a hook that the reader of a document's images calls, on its own
    /// thread, with the file as the document names it, each time before it
    /// looks at one. A test sees by it what is read, and holds it. Not part of
    /// the command API.
    #[doc(hidden)]
    pub fn hold_images(&mut self, hook: impl Fn(&str, ImageStep) + Send + Sync + 'static) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .hold_images(hook);
    }

    /// Sets the most bytes of the bitmaps of images that are kept for a document
    /// beside those on the screen. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn limit_images(&mut self, bytes: usize) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .limit_images(bytes);
    }

    /// Sets how long the read of an image file may take before it counts as one
    /// that never ends. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn image_patience(&mut self, patience: Duration) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .image_patience(patience);
    }

    /// Sets the most bytes of pictures that are kept for a document beside
    /// those on the screen. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn limit_pictures(&mut self, bytes: usize) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .limit_pictures(bytes);
    }

    /// Sets the most bytes of the drawings of diagrams that are kept for a
    /// document: `one` of one drawing, `all` of all of them together, those
    /// on the screen included. A drawing counts as no less than its runs and
    /// their texts take. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn limit_diagrams(&mut self, one: usize, all: usize) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .limit_diagrams(one, all);
    }

    /// The bitmap of what `document` has drawn at `id`, of the size that
    /// [`drawings`](Session::drawings) or
    /// [`known_drawings`](Session::known_drawings) gave last. It is shared:
    /// while it is the same picture, it is the same bitmap. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn bitmap(&self, document: &Document, id: &DrawnId) -> Option<Arc<Bitmap>> {
        let wanted = Drawings::are_wanted(&self.registry);
        let slot = self.registry.state::<Drawings>().filter(|_| wanted)?;
        slot.bitmap(document, id)
    }

    /// Has [`Session::bitmap`] give none while `on`, for the tests, with the
    /// rooms as they are: what a client sees of a bitmap that is not kept.
    #[doc(hidden)]
    pub fn withhold_bitmaps(&mut self, on: bool) {
        self.registry
            .state_mut::<Drawings>()
            .expect("the drawing slot is inserted at registration")
            .withhold_bitmaps(on);
    }

    /// How often [`bitmap`](Session::bitmap) was called while drawings are
    /// wanted: each call looks through all blocks. For a test. Not part of
    /// the command API.
    #[doc(hidden)]
    pub fn bitmaps_asked(&self) -> usize {
        let slot = self.registry.state::<Drawings>();
        slot.map_or(0, Drawings::bitmaps_asked)
    }

    /// How often the drawings of a document were made, by going through its
    /// diagrams and formulas; [`drawings_anew`](Session::drawings_anew) is not
    /// counted. For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn drawings_made(&self) -> usize {
        let slot = self.registry.state::<Drawings>();
        slot.map_or(0, Drawings::made)
    }

    /// The drawings known of `document`, as
    /// [`known_drawings`](Session::known_drawings) is to give them for the
    /// width, the measure and the glyphs that the client asked with last, made
    /// now from the document and the answers there are. It changes nothing.
    /// For a test. Not part of the command API.
    #[doc(hidden)]
    pub fn drawings_anew(&self, document: &Document) -> pathlamp_layout::Drawings {
        let wanted = Drawings::are_wanted(&self.registry);
        let slot = self.registry.state::<Drawings>().filter(|_| wanted);
        slot.map(|slot| slot.anew(document)).unwrap_or_default()
    }

    /// Sets a hook that is called on the worker before each search runs,
    /// and before its pattern is compiled there. A test holds a search
    /// with it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_search(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.open_mut().searcher_mut().hold(hook);
    }

    /// Sets a hook that every `search.tree` job's worker calls, on its
    /// own thread, after each time it has reported matches. A test holds
    /// a job with it: its progress is there and it has not ended. Not
    /// part of the command API.
    #[doc(hidden)]
    pub fn hold_tree_search(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        commands::hold_tree_search(&mut self.registry, hook);
    }

    /// Sets a hook that every `fs.list` job's worker calls, on its own
    /// thread, at each entry it comes to, before it looks whether it was
    /// cancelled. A test holds a job with it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_list(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        commands::hold_list(&mut self.registry, hook);
    }

    /// Sets how long a turn waits for the search worker; `None`, which a
    /// new session has, for no limit. Not part of the command API.
    #[doc(hidden)]
    pub fn set_search_wait(&mut self, wait: Option<Duration>) {
        self.open_mut().searcher_mut().set_wait(wait);
    }

    /// Whether an answer of the search worker is still to come: a command
    /// or a key waits for one, or one that is still wanted has not been
    /// applied. False for a search that was given up, however long its
    /// worker runs. For a test that waits for the loop. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn search_busy(&self) -> bool {
        self.open().is_searching()
    }

    /// Whether the document of the search in progress was reloaded, the
    /// location is that search's, and its match in the new text is not known
    /// yet. A view that shows where the search is waits for it. Not part of
    /// the command API.
    #[doc(hidden)]
    pub fn search_is_behind(&self) -> bool {
        self.open().is_search_behind()
    }

    /// Ends the search in progress and stays where the location is: another
    /// command has moved it. Not part of the command API.
    #[doc(hidden)]
    pub fn leave_search(&mut self) {
        self.open_mut().end_search();
    }

    /// Starts the job that lists the panes `send` can go to, again
    /// ([`PaneSend::list`](crate::PaneSend::list)). Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn list_panes(&mut self, send: &crate::PaneSend) -> Result<crate::PaneJob, Error> {
        send.list(&mut self.registry)
    }

    /// Runs `draw`, by which a client asks for what it draws: a command in
    /// it that needs the search worker for longer than a turn may wait
    /// fails, with an error that [`is_put_back`](crate::is_put_back) knows.
    /// Not part of the command API.
    #[doc(hidden)]
    pub fn drawing<T>(&mut self, draw: impl FnOnce(&mut Session) -> T) -> T {
        self.with_patience(Patience::Drawing, draw)
    }

    /// Runs `requests`, each of which waits for every search it needs or
    /// starts, however long.
    pub(crate) fn as_script<T>(&mut self, requests: impl FnOnce(&mut Session) -> T) -> T {
        self.with_patience(Patience::Script, requests)
    }

    fn with_patience<T>(&mut self, patience: Patience, run: impl FnOnce(&mut Session) -> T) -> T {
        let before = self.open_mut().set_patience(patience);
        let ran = run(self);
        self.open_mut().set_patience(before);
        ran
    }

    /// Whether a command that a key ran waits for the search worker. The
    /// client says so, and the keys after it wait behind it.
    pub fn search_awaited(&self) -> bool {
        self.open().is_awaited()
    }

    /// Whether another command has moved the location since that one began
    /// to wait: it is not to run any more.
    pub(crate) fn search_overtaken(&self) -> bool {
        self.open().is_overtaken()
    }

    /// The search in progress goes on with what the worker has found;
    /// whether it has the match of what was typed now, so that the client
    /// has to catch up.
    pub(crate) fn collect_search(&mut self) -> bool {
        self.open_mut().collect_search()
    }

    /// Runs the command that waits for the search worker, as
    /// [`feed_key`](Session::feed_key) does; it may have to wait on.
    pub(crate) fn run_awaiting(&mut self) -> KeyFeed {
        let fed = commands::run_awaiting(&mut self.registry);
        self.settle(true);
        fed
    }

    /// Whether the command that waits for the search worker is the end of a
    /// prompt.
    pub(crate) fn awaits_prompt(&self) -> bool {
        commands::awaits_prompt(&self.registry)
    }

    /// Drops the command that waits for the search worker. Whether that is
    /// the end of a prompt, which is then still open.
    pub(crate) fn drop_awaiting(&mut self) -> bool {
        commands::drop_awaiting(&mut self.registry)
    }

    /// A turn of the main loop begins, which may wait for the search worker
    /// ([`set_search_wait`](Session::set_search_wait)).
    pub(crate) fn new_turn(&mut self) {
        self.open_mut().searcher_mut().new_turn();
    }

    /// Sets a hook that every `git.marks` job's worker calls once, on its
    /// own thread, after it has compared and before it ends. A test holds
    /// a job with it: its marks are those of the text there was when it
    /// got there. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_git_marks(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        commands::hold_git_marks(&mut self.registry, hook);
    }

    /// Sets how long the calls of git may wait, for the jobs that start
    /// from now on. A test gives shorter limits with it. Not part of the
    /// command API.
    #[doc(hidden)]
    pub fn set_git_limits(&mut self, limits: crate::GitLimits) {
        commands::set_git_limits(&mut self.registry, limits);
    }

    /// Sets how long each run of codegraph may take, for the questions
    /// asked from now on. A test that holds codegraph gives a longer
    /// limit with it. Not part of the command API.
    #[doc(hidden)]
    pub fn set_codegraph_limit(&mut self, limit: std::time::Duration) {
        self.registry
            .state_mut::<Providers>()
            .expect("the providers slot is inserted at registration")
            .limit_codegraph(limit);
    }

    /// Sets a hook that every job making the outline of a data document
    /// calls once, on its own thread, before it starts. A test holds a
    /// job with it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_outlining(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<DataOutlines>()
            .expect("the data outline slot is inserted at registration")
            .hold(hook);
    }

    /// Sets a hook that every `sym.index` job's worker calls once, on
    /// its own thread, before it reads its first file. A test holds a
    /// job with it: while the hook waits, the job is running and has
    /// indexed nothing. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_indexing(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.indexing().hold(hook);
    }

    /// Sets a hook that every detection job's worker calls once, on its
    /// own thread, before it reads anything. A test holds a job with
    /// it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_implicit_links(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<Links>()
            .expect("the detection slot is inserted at registration")
            .hold(hook);
    }

    /// Looks at the paths written in documents and `tags` files in
    /// `sight`, in place of the disk by this system's rules. A test
    /// sees with it what is looked at, also as on another system. Not
    /// part of the command API.
    #[doc(hidden)]
    pub fn set_sight(&mut self, sight: Sight) {
        commands::see_with(&mut self.registry, sight);
    }

    /// Sets a hook that takes every woven document the detection store
    /// lets go of (a replaced one, or all of them when
    /// `nav.implicit_links` goes off), in place of the thread that
    /// frees it. A test sees with it that the last reference is not
    /// dropped on the main thread. Not part of the command API.
    #[doc(hidden)]
    pub fn divert_dropped_woven(&mut self, hook: impl Fn(Arc<Document>) + Send + Sync + 'static) {
        self.registry
            .state_mut::<Links>()
            .expect("the detection slot is inserted at registration")
            .set_aside(hook);
    }

    /// Sets a hook that every preview job's worker calls once, on its
    /// own thread, in place of its `dir.preview_delay` wait, and then
    /// looks whether it was cancelled. A test holds a job at its delay
    /// with it. Not part of the command API.
    #[doc(hidden)]
    pub fn hold_preview(&mut self, hook: impl Fn() + Send + Sync + 'static) {
        self.registry
            .state_mut::<Previews>()
            .expect("the previews slot is inserted at registration")
            .hold(hook);
    }

    /// Sets where the symbol index is cached; `None`, which a new
    /// session has, for nowhere: it is kept for the session only. The
    /// owner of the session gives it the user's cache directory; a test,
    /// a directory of its own. Not part of the command API.
    #[doc(hidden)]
    pub fn set_cache_dir(&mut self, cache_dir: Option<PathBuf>) {
        self.indexing().set_cache_dir(cache_dir);
    }

    /// Sets the directory where what a project keeps between runs (the
    /// search history) is written; `None`, which a new session has, for
    /// nowhere: it is kept for the session only. The owner of the session
    /// gives it the user's state directory; a test, a directory of its
    /// own. Not part of the command API.
    #[doc(hidden)]
    pub fn set_state_dir(&mut self, state_dir: Option<PathBuf>) {
        self.registry
            .state_mut::<StateDir>()
            .expect("the state directory slot is inserted at registration")
            .dir = state_dir;
    }

    /// Sets how long a command waits for another session that is writing
    /// in the state directory; past it the command writes all the same. A
    /// test that writes at once from several sessions gives a longer
    /// limit with it. Not part of the command API.
    #[doc(hidden)]
    pub fn set_state_patience(&mut self, patience: std::time::Duration) {
        self.registry
            .state_mut::<StateDir>()
            .expect("the state directory slot is inserted at registration")
            .patience = patience;
    }

    /// Raised each time a configuration option is set
    /// ([`Options::changes`](pathlamp_config::Options::changes)): a client
    /// that keeps what it read of them sees with it whether to read them
    /// again. Not part of the command API.
    #[doc(hidden)]
    pub fn config_changes(&self) -> u64 {
        self.registry
            .state::<ConfigLoad>()
            .map_or(0, |config| config.options.changes())
    }

    /// Sets the symbol source `sym.index` reads files with, in place
    /// of the scope tier. A test counts or holds the files read with
    /// it. Not part of the command API.
    #[doc(hidden)]
    pub fn set_symbol_source(&mut self, source: Arc<dyn SymbolSource>) {
        self.indexing().set_source(source);
    }

    /// Adds a symbol provider that every `sym.*` command asks beside
    /// the files themselves, for every project: a test's double, or an
    /// embedder's own index. Not a command.
    pub fn add_symbol_provider(&mut self, provider: Arc<dyn Provider>) {
        self.registry
            .state_mut::<Providers>()
            .expect("the providers slot is inserted at registration")
            .add(provider);
    }

    fn indexing(&mut self) -> &mut Indexing {
        self.registry
            .state_mut::<Indexing>()
            .expect("the indexing slot is inserted at registration")
    }

    fn jobs(&mut self) -> &mut Jobs {
        self.registry
            .state_mut::<Jobs>()
            .expect("the jobs slot is inserted at registration")
    }

    /// Whether follow mode is on (`following`) and whether it is paused
    /// (`paused`), read without running `user.follow`.
    pub fn follow_state(&self) -> (bool, bool) {
        crate::commands::follow_state(&self.registry)
    }

    /// The known jobs, oldest first: id, command and state, as the table
    /// has them. Unlike `job.list` it collects nothing: a job whose
    /// worker has finished shows `running` until the loop applies its
    /// outcome, and `job.finished` is not published. Not a command.
    #[doc(hidden)]
    pub fn jobs_as_known(&self) -> Vec<(String, String, State)> {
        self.registry
            .state::<Jobs>()
            .expect("the jobs slot is inserted at registration")
            .table()
            .list()
            .map(|(number, command, state)| (jobs::id(number), command.to_owned(), state))
            .collect()
    }

    /// The registry, for introspection.
    pub fn registry(&self) -> &Registry {
        &self.registry
    }
}

impl Default for Session {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use pathlamp_model::{DocumentKind, Link, LinkKind, Span, SpanKind};
    use pathlamp_platform::links::Node;
    use pathlamp_platform::os::Os;
    use pathlamp_platform::sight::Look;
    use serde_json::json;

    use super::*;

    /// A disk on which every path is there.
    struct Everything;

    impl Look for Everything {
        fn exists(&self, _: &Path) -> bool {
            true
        }

        fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
            Ok(path.to_path_buf())
        }

        fn node(&self, _: &Path) -> io::Result<Node> {
            Ok(Node::Directory)
        }
    }

    /// A `results` document with a link to each of `targets`.
    fn list(targets: &[&str]) -> Document {
        let text = pathlamp_text::TextStore::from_bytes(targets.join("\n").as_bytes());
        let mut blocks = Document::from_text("results:list", text.clone()).blocks;
        for (block, target) in blocks.iter_mut().zip(targets) {
            block.spans.push(
                Span::new(SpanKind::Link, block.source, *target)
                    .with_link(Link::new(*target, LinkKind::Explicit)),
            );
        }
        let (id, revision) = ("results:list", pathlamp_model::INITIAL_REVISION);
        Document::new(id, DocumentKind::Results, id, revision, text, blocks)
    }

    #[test]
    fn a_file_is_parsed_as_doc_parse_does_and_not_opened() {
        let temp = tempfile::tempdir().unwrap();
        let written = |name: &str, text: &str| {
            let path = temp.path().join(name);
            std::fs::write(&path, text).unwrap();
            path.to_string_lossy().into_owned()
        };
        written(".editorconfig", "[*.rs]\nindent_size = 3\ntab_width = 3\n");
        let paths = [
            written("a.csv", "a,b\n1,\"2\n3\"\n"),
            written("a.md", "# head\n\n[a](b) *c*\n"),
            written("a.rs", "fn long_enough_to_be_guarded() {}\n"),
            temp.path().join("none.md").to_string_lossy().into_owned(),
            temp.path().to_string_lossy().into_owned(),
        ];
        let mut session = Session::new();
        let threshold = json!({"name": "source.long_line_threshold", "value": 20});
        session.dispatch("config.set", threshold).unwrap();
        for path in &paths {
            let parsed = session.parse(path);
            assert!(session.current_plain().is_none());
            match session.dispatch("doc.parse", json!({ "path": path })) {
                Ok(mut result) => {
                    let document = result["document"].take();
                    assert_eq!(parsed.unwrap(), serde_json::from_value(document).unwrap());
                }
                Err(error) => assert_eq!(parsed.unwrap_err().to_string(), error.to_string()),
            }
        }
    }

    fn unchecked(session: &mut Session) -> Vec<bool> {
        let params = json!({"path": "results:list", "check": true});
        let result = session.dispatch("doc.links", params).unwrap();
        let links = result["links"].as_array().unwrap();
        links.iter().map(|l| l["unchecked"] == true).collect()
    }

    /// A generated document has no directory: what it was made for says
    /// which server is its own, and that is forgotten with it.
    #[test]
    fn a_list_for_a_project_on_a_share_looks_at_the_files_there() {
        let mut session = Session::new();
        session.set_sight(Sight::new(Os::Windows, Arc::new(Everything)));
        let targets = ["//corp/proj/a.md:3", "//evil/proj/a.md:3"];
        let open = |session: &mut Session, project: Option<&Path>| {
            let open = session.registry.state_mut::<Open>().unwrap();
            match project {
                Some(project) => open.jump_derived_for(list(&targets), project),
                None => open.jump_derived(list(&targets)),
            };
        };
        open(&mut session, Some(Path::new("//corp/proj")));
        assert_eq!(unchecked(&mut session), [false, true]);
        // Made again for nothing in particular: the directory pathlamp was
        // started in, which is on no server.
        open(&mut session, None);
        assert_eq!(unchecked(&mut session), [true, true]);
        open(&mut session, Some(Path::new("//corp/proj")));
        session
            .dispatch("doc.close", json!({"path": "results:list"}))
            .unwrap();
        let state = session.registry.state_mut::<Open>().unwrap();
        assert_eq!(state.project_of("results:list"), None);
    }

    /// The files of the command line are the reader's own words, whatever
    /// server they are on; those of a list made in its place are not.
    #[test]
    fn the_files_the_reader_named_are_looked_at_on_every_server() {
        let mut session = Session::new();
        session.set_sight(Sight::new(Os::Windows, Arc::new(Everything)));
        let target = "//evil/proj/a.md:3".to_owned();
        session.open_list("results:list", &[("a.md".to_owned(), target)]);
        let params = json!({"path": "results:list", "check": true});
        let result = session.dispatch("doc.links", params).unwrap();
        assert_eq!(result["links"][0]["broken"], false, "{result}");
        assert!(result["links"][0].get("unchecked").is_none(), "{result}");
        let open = session.registry.state_mut::<Open>().unwrap();
        open.jump_derived(list(&["//evil/proj/a.md:3"]));
        assert_eq!(unchecked(&mut session), [true]);
    }

    /// The targets of a list the reader named are the reader's still
    /// when the list is narrowed.
    #[test]
    fn a_narrowed_list_of_files_the_reader_named_is_the_readers() {
        let mut session = Session::new();
        session.set_sight(Sight::new(Os::Windows, Arc::new(Everything)));
        let target = "//evil/proj/a.md:3".to_owned();
        session.open_list("results:list", &[("a.md".to_owned(), target)]);
        let params = json!({"pattern": "a"});
        session.dispatch("search.filter_lines", params).unwrap();
        let result = session
            .dispatch("doc.links", json!({"check": true}))
            .unwrap();
        assert_eq!(result["links"][0]["broken"], false, "{result}");
        assert!(result["links"][0].get("unchecked").is_none(), "{result}");
    }

    #[test]
    fn the_commands_that_make_a_list_say_what_it_is_made_for() {
        let temp = tempfile::tempdir().unwrap();
        let root = pathlamp_platform::paths::canonicalize(temp.path()).unwrap();
        std::fs::create_dir(root.join(".git")).unwrap();
        for dir in ["one", "two"] {
            std::fs::create_dir(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("same.md"), "word\n").unwrap();
        }
        let file = root.join("a.md");
        std::fs::write(&file, "word `same.md`\n").unwrap();
        let file = file.to_str().unwrap();
        for (method, params, id) in [
            (
                "search.tree",
                json!({"pattern": "word"}),
                "results:search.tree".to_owned(),
            ),
            (
                "search.filter_lines",
                json!({"pattern": "word"}),
                format!("results:filter_lines:{file}"),
            ),
            (
                "sym.references",
                json!({"name": "word"}),
                "results:sym.references:word".to_owned(),
            ),
            (
                "sym.callers",
                json!({"name": "word"}),
                "results:sym.callers:word".to_owned(),
            ),
            (
                "nav.follow",
                json!({"link": "l1"}),
                "results:nav.follow:same.md".to_owned(),
            ),
        ] {
            let mut session = Session::new();
            session.dispatch("doc.open", json!({"path": file})).unwrap();
            session.dispatch("doc.links", json!({})).unwrap();
            session.dispatch(method, params).unwrap();
            let open = session.registry.state_mut::<Open>().unwrap();
            assert_eq!(open.project_of(&id), Some(root.as_path()), "{method}");
        }
    }
}
