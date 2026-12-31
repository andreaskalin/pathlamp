//! Hooks: the declarations of `[hooks."<event>"]`, read from every layer
//! by `pathlamp-ext`, each run as a user command's declaration is
//! ([`run_declaration`]) when its event is published, as a job of
//! `hook:<event>` that publishes `user.finished`.
//!
//! **When.** The slot subscribes to every event in the process while any
//! hook is declared, and [`run`] drains it on the main thread after each
//! dispatch, key, job collection and wait (`Session`), so a hook's
//! environment is the session's state in the turn its event was
//! published.
//!
//! **A large file.** A `doc.opened` of a file that a job still parses
//! (`crate::reading`) is held until that job has ended, however it ends,
//! and its hook starts then, told of the file that was opened
//! ([`Opened`]). It is dropped when the document has been closed. The
//! `doc.reloaded` by which the parsed document takes the place of its text
//! runs no hook ([`is_no_reload`]).
//!
//! **The guard.** Each event carries the hooks it was caused by. An
//! event published while a hook's `commands` follow-up runs is caused
//! by that hook and by whatever caused the hook; so is every event of a
//! job a hook started, or that the follow-up's lines started (its
//! `data.job`: `job.finished`, `user.finished`, progress). The turn
//! settles between the lines when there is a client
//! (`Session::set_between_commands`): what a line did is the hook's, and
//! what other hooks and programs do there is not. A hook never
//! runs for an event it caused, so a hook on `doc.opened` that opens a
//! document, or one on `job.finished`, does not run again for its own
//! action; other hooks do. An event a worker thread publishes while a
//! follow-up runs is attributed to it too, harmlessly: that hook skips
//! one event it did not cause.
//!
//! The end of a job that parses a large file publishes an event too, a
//! `doc.reloaded`, when no hook acts. `crate::reading` keeps the causes of
//! each reload that it was asked for ([`causes`]) and publishes the event
//! with them ([`caused_by`]). A reload that several asked for, made once, is
//! caused by a hook only if each of them was ([`Causes::or`]): what the
//! watcher or a reader asked for too still runs it.
//!
//! **The rate limit.** A hook runs at most `hooks.rate_limit` times a
//! second (read for each event); events beyond it are dropped for the
//! hook, never queued.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::mpsc::Receiver;
use std::time::Instant;

use pathlamp_command::{Context, Error, Event, RegisterError, Registry};
use pathlamp_ext::Declaration;
use pathlamp_ext::hooks::{Causes, Guard, RateLimit, job_command, may_run, parse};
use serde_json::json;

use super::open::{Edition, Open};
use super::user::{declared_by, run_declaration};
use super::user_context::Opened;
use crate::config_files::ConfigLoad;
use crate::jobs::{Jobs, Next, Step, id};

/// The hooks in effect, and what running them keeps.
pub(crate) struct Hooks {
    /// By event name.
    declarations: BTreeMap<String, Declaration>,
    /// Every event, while any hook is declared.
    events: Option<Receiver<Event>>,
    /// Events taken from `events` and not yet handled, each with the
    /// hooks it was caused by; only those of a declared hook are kept.
    pending: VecDeque<Pending>,
    /// The openings of files that are still parsed, oldest first.
    held: Vec<Held>,
    /// The hook whose lines run now ([`act`]).
    acting: Option<Acting>,
    guard: Guard,
    rate: RateLimit,
    /// The hooks, by event, whose missing program was reported since
    /// the last install.
    reported: BTreeSet<String>,
    /// What the rate limit reads the time from.
    clock: Box<dyn Fn() -> Instant + Send>,
}

/// An event with a hook, and the hooks that it was caused by.
struct Pending {
    event: Event,
    causes: Causes,
    /// What was opened, for a `doc.opened` that was held.
    opened: Option<Opened>,
}

/// A `doc.opened` that waits until a job has parsed the document.
struct Held {
    pending: Pending,
    path: String,
    /// The document as it was opened.
    edition: Edition,
}

/// A hook at work: what is published meanwhile, and the jobs started, are
/// caused by it.
struct Acting {
    /// The hook, and the hooks that caused it.
    chain: Causes,
    /// The newest job when it began.
    before: Option<u64>,
}

impl Default for Hooks {
    fn default() -> Self {
        Hooks {
            declarations: BTreeMap::new(),
            events: None,
            pending: VecDeque::new(),
            held: Vec::new(),
            acting: None,
            guard: Guard::default(),
            rate: RateLimit::default(),
            reported: BTreeSet::new(),
            clock: Box::new(Instant::now),
        }
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(Hooks::default())
}

/// Installs the hooks the configuration declares, at start-up; their
/// problems join the configuration's issues.
pub(crate) fn apply(registry: &mut Registry) {
    let declared = declared(
        registry
            .state_mut::<ConfigLoad>()
            .expect("the configuration slot is inserted at registration"),
    );
    install(registry, declared);
}

/// `config.reload`: replaces the hooks with those the files, read
/// again, declare.
pub(super) fn reload(ctx: &mut Context<'_, ConfigLoad>) {
    let declared = declared(ctx.state_mut());
    install(ctx.registry_mut(), declared);
}

/// The hooks of every file `config` read, the later layer replacing by
/// event; their problems are added to its issues.
fn declared(config: &mut ConfigLoad) -> Vec<Declaration> {
    declared_by(config, parse, |event| format!("hooks.\"{event}\""))
}

/// Makes `declarations` the hooks. The subscription is taken out while
/// there are any and dropped when there are none, with the events it
/// held.
fn install(registry: &mut Registry, declarations: Vec<Declaration>) {
    let bus = registry.bus().clone();
    let hooks = slot(registry);
    hooks.reported.clear();
    hooks.declarations = declarations
        .into_iter()
        .map(|declaration| (declaration.name.clone(), declaration))
        .collect();
    if hooks.declarations.is_empty() {
        hooks.events = None;
        hooks.pending.clear();
        hooks.held.clear();
    } else if hooks.events.is_none() {
        hooks.events = Some(bus.subscribe_in_process("*"));
    }
    let declared = &hooks.declarations;
    hooks
        .pending
        .retain(|pending| declared.contains_key(&pending.event.name));
    hooks
        .held
        .retain(|held| declared.contains_key(&held.pending.event.name));
}

fn slot(registry: &mut Registry) -> &mut Hooks {
    registry
        .state_mut::<Hooks>()
        .expect("the hooks slot is inserted at registration")
}

/// Handles every event published since the last call: each that has a
/// hook, which neither caused it nor ran its limit's worth in this
/// second, runs that hook. A hook whose program is not there is skipped,
/// and reported once (`user.finished`, error 1004) until the hooks are
/// installed again.
pub(crate) fn run(registry: &mut Registry) {
    let_go(registry);
    loop {
        let next = match registry.state_mut::<Hooks>() {
            Some(hooks) if hooks.events.is_some() => hooks.pending.pop_front(),
            _ => return,
        };
        let Some(pending) = next else {
            take_in(registry);
            if slot(registry).pending.is_empty() {
                return;
            }
            continue;
        };
        let Some(pending) = hold(registry, pending) else {
            continue;
        };
        let Pending {
            event,
            causes,
            opened,
        } = pending;
        let limit = rate_limit(registry);
        let hooks = slot(registry);
        let Some(declaration) = hooks.declarations.get(&event.name).cloned() else {
            continue;
        };
        if !may_run(&event.name, &causes) {
            continue;
        }
        let now = (hooks.clock)();
        if !hooks.rate.admit(&event.name, now, limit) {
            continue;
        }
        let chain = causes.of_a_run(&event.name);
        let caused = chain.clone();
        let started = run_declaration(
            registry,
            &declaration,
            &job_command(&event.name),
            opened,
            move |_, follow| attributed(follow, caused),
        );
        match started {
            Ok(handle) => slot(registry).guard.started(&handle.job, chain),
            Err(error) if error.kind() == "user.program_missing" => {
                report_missing(registry, &event.name, &error);
            }
            Err(_) => {}
        }
    }
}

/// Holds `pending` when it is the opening of a file that a job still
/// parses; gives it back when it is anything else.
fn hold(registry: &mut Registry, mut pending: Pending) -> Option<Pending> {
    if pending.event.name != "doc.opened" {
        return Some(pending);
    }
    let Some(path) = pending.event.data["path"].as_str().map(str::to_owned) else {
        return Some(pending);
    };
    if crate::reading(registry, &path).is_none() {
        return Some(pending);
    }
    let open = registry.state::<Open>();
    let Some((open, edition)) = open.and_then(|open| Some((open, open.edition_of(&path)?))) else {
        return Some(pending);
    };
    pending.opened = Some(Opened::now(open, &path));
    slot(registry).held.push(Held {
        pending,
        path,
        edition,
    });
    None
}

/// Makes the openings pending again whose job has ended, before what came
/// since; those of a document that has been closed are forgotten.
fn let_go(registry: &mut Registry) {
    let Some(hooks) = registry.state_mut::<Hooks>() else {
        return;
    };
    let mut ready = Vec::new();
    for held in std::mem::take(&mut hooks.held) {
        let open = registry.state::<Open>();
        let edition = open.and_then(|open| open.edition_of(&held.path));
        if !edition.is_some_and(|edition| edition.is_of_the_opening(&held.edition)) {
            continue;
        }
        if crate::reading(registry, &held.path).is_some() {
            slot(registry).held.push(held);
        } else {
            ready.push(held.pending);
        }
    }
    let hooks = slot(registry);
    for pending in ready.into_iter().rev() {
        hooks.pending.push_front(pending);
    }
}

/// The `doc.reloaded` just published, by which the document at `path` came
/// to `revision`, runs no hook: a large file was parsed and has not changed.
pub(crate) fn is_no_reload(registry: &mut Registry, path: &str, revision: u64) {
    take_in(registry);
    let Some(hooks) = registry.state_mut::<Hooks>() else {
        return;
    };
    hooks.pending.retain(|Pending { event, .. }| {
        event.name != "doc.reloaded"
            || event.data["path"] != path
            || event.data["revision"] != revision
    });
}

/// Tells the clients that the hook on `event` could not run because its
/// program is not there: a `user.finished` of the hook, as for a job
/// that ended in that error, with no job. Once per hook until the next
/// install, so that a hook on a frequent event does not say it each time.
fn report_missing(registry: &mut Registry, event: &str, error: &Error) {
    if !slot(registry).reported.insert(event.to_owned()) {
        return;
    }
    registry.bus().publish(
        "user.finished",
        json!({
            "command": job_command(event),
            "state": "error",
            "error": error,
        }),
    );
}

/// `follow`, with what it causes attributed to `chain`, in each of its
/// steps and not between them.
fn attributed<A: 'static>(follow: Next<A>, chain: Causes) -> Next<A> {
    Box::new(move |registry: &mut Registry, given: A| {
        let step = caused_by(registry, chain.clone(), |registry| follow(registry, given));
        match step {
            Step::Waits { on, next } => Step::Waits {
                on,
                next: attributed(next, chain),
            },
            ended => ended,
        }
    })
}

/// Does `work`, of which what is published and the jobs started are caused
/// by `causes` and by nothing else.
pub(crate) fn caused_by<T>(
    registry: &mut Registry,
    causes: Causes,
    work: impl FnOnce(&mut Registry) -> T,
) -> T {
    let outer = rest(registry);
    act(registry, Some(causes));
    let done = work(registry);
    rest(registry);
    act(registry, outer);
    done
}

/// Does `work`, which is also what somebody with the causes `other` asked
/// for: what is published is caused by the hook that acts only if that is
/// among `other` too.
pub(crate) fn asked_for_too<T>(
    registry: &mut Registry,
    other: &Causes,
    work: impl FnOnce(&mut Registry) -> T,
) -> T {
    let chain = causes(registry);
    set_chain(registry, chain.clone().or(other));
    let done = work(registry);
    set_chain(registry, chain);
    done
}

/// Makes `chain` the causes of what is published from now on, if a hook
/// acts.
fn set_chain(registry: &mut Registry, chain: Causes) {
    take_in(registry);
    if let Some(acting) = &mut slot(registry).acting {
        acting.chain = chain;
    }
}

/// The causes of what is done now: none when no hook acts.
pub(crate) fn causes(registry: &Registry) -> Causes {
    let acting = registry.state::<Hooks>().and_then(|h| h.acting.as_ref());
    acting
        .map(|acting| acting.chain.clone())
        .unwrap_or_default()
}

/// From now until [`rest`], what is published and the jobs started are
/// caused by `chain`; `None` does nothing.
pub(crate) fn act(registry: &mut Registry, chain: Option<Causes>) {
    let Some(chain) = chain else { return };
    // What came before is not.
    super::doc::publish_entered(registry);
    take_in(registry);
    let before = newest_job(registry);
    slot(registry).acting = Some(Acting { chain, before });
}

/// Ends what [`act`] began, and returns its causes to go on with; `None`
/// when no hook acts. So the turn settles between the lines of a hook
/// ([`between_commands`](crate::session::between_commands)) with nothing
/// acting: only what a line did itself is caused by the hook, not what
/// other hooks, programs and the client do there.
pub(crate) fn rest(registry: &mut Registry) -> Option<Causes> {
    registry.state::<Hooks>()?.acting.as_ref()?;
    // Documents opened meanwhile: their `doc.opened` is caused by the
    // hook too.
    super::doc::publish_entered(registry);
    take_in(registry);
    let Acting { chain, before } = slot(registry).acting.take()?;
    let started: Vec<u64> = registry
        .state::<Jobs>()
        .map(|jobs| {
            jobs.table()
                .list()
                .map(|(number, ..)| number)
                .filter(|number| before.is_none_or(|before| *number > before))
                .collect()
        })
        .unwrap_or_default();
    let hooks = slot(registry);
    for number in started {
        hooks.guard.started(&id(number), chain.clone());
    }
    Some(chain)
}

/// The number of the newest job, if there is any.
fn newest_job(registry: &Registry) -> Option<u64> {
    registry
        .state::<Jobs>()?
        .table()
        .list()
        .map(|(number, ..)| number)
        .max()
}

/// Takes the events published since the last call into `pending`, each
/// caused by the hooks of its job and by the hook that acts; only those
/// with a hook are kept.
fn take_in(registry: &mut Registry) {
    let Some(hooks) = registry.state_mut::<Hooks>() else {
        return;
    };
    let Some(events) = &hooks.events else {
        return;
    };
    let arrived: Vec<Event> = events.try_iter().collect();
    for event in arrived {
        let mut causes = hooks.guard.causes(&event.name, &event.data);
        if !hooks.declarations.contains_key(&event.name) {
            continue;
        }
        if let Some(acting) = &hooks.acting {
            causes = causes.and(&acting.chain);
        }
        hooks.pending.push_back(Pending {
            event,
            causes,
            opened: None,
        });
    }
}

/// The value of `hooks.rate_limit`.
fn rate_limit(registry: &Registry) -> u64 {
    registry.state::<ConfigLoad>().map_or(
        pathlamp_config::DEFAULT_HOOK_RATE_LIMIT,
        ConfigLoad::hook_rate_limit,
    )
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::json;

    use super::*;
    use crate::commands::register_all;
    use crate::config_files::{ConfigSpec, load};
    use crate::jobs::Jobs;

    /// A registry whose configuration declares a hook on `doc.opened`
    /// running `true`, and the clock its rate limit reads, which only the
    /// test moves.
    fn registry(dir: &std::path::Path) -> (Registry, Arc<Mutex<Instant>>) {
        let file = dir.join("config.toml");
        std::fs::write(&file, "[hooks.\"doc.opened\"]\nrun = \"true\"\n").unwrap();
        let mut registry = Registry::new();
        register_all(&mut registry, &[]);
        *registry.state_mut::<ConfigLoad>().unwrap() = load(ConfigSpec {
            file: Some(file),
            ..ConfigSpec::default()
        });
        apply(&mut registry);
        let now = Arc::new(Mutex::new(Instant::now()));
        let clock = Arc::clone(&now);
        registry.state_mut::<Hooks>().unwrap().clock = Box::new(move || *clock.lock().unwrap());
        (registry, now)
    }

    fn ran(registry: &Registry) -> usize {
        registry
            .state::<Jobs>()
            .unwrap()
            .table()
            .list()
            .filter(|(_, command, _)| *command == "hook:doc.opened")
            .count()
    }

    fn publish(registry: &mut Registry, times: usize) {
        for _ in 0..times {
            registry.bus().publish("doc.opened", json!({"path": "/a"}));
        }
        run(registry);
    }

    #[test]
    fn events_beyond_the_rate_limit_in_a_second_are_dropped_and_the_limit_is_read_each_window() {
        let temp = tempfile::Builder::new()
            .prefix("pathlamp-hooks-rate-")
            .tempdir()
            .unwrap();
        let (mut registry, now) = registry(temp.path());
        assert_eq!(
            registry.state::<ConfigLoad>().unwrap().issues,
            [],
            "the fixture loads"
        );

        publish(&mut registry, 25);
        assert_eq!(ran(&registry), 20, "the default limit, 20 a second");

        registry
            .dispatch(
                "config.set",
                json!({"name": "hooks.rate_limit", "value": 2}),
            )
            .unwrap();
        *now.lock().unwrap() += Duration::from_secs(1);
        publish(&mut registry, 10);
        assert_eq!(ran(&registry), 22, "the next window has the new limit");

        *now.lock().unwrap() += Duration::from_secs(1);
        publish(&mut registry, 0);
        assert_eq!(ran(&registry), 22, "the dropped events were not queued");
        publish(&mut registry, 1);
        assert_eq!(ran(&registry), 23);
    }
}
