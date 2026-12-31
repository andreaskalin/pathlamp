//! Hooks: a declaration bound to an event, `[hooks."<event>"]`, with the
//! five fields of a `[commands.<name>]` table and no callable name of
//! its own. One hook per event name; across layers the later file's
//! replaces the earlier's ([`merge`](crate::merge), by event name).
//!
//! Besides the tables, what a runner needs and can decide without I/O:
//! the events the core publishes ([`is_published`]), the rate limit
//! ([`RateLimit`]), and the recursion guard's bookkeeping ([`Guard`],
//! [`may_run`]). The runner itself, which drains the bus and starts the
//! programs, is `pathlamp-core`'s.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use serde_json::Value;
use toml::de::DeValue;

use crate::declare::{Check, Declarations, Table, parse_table};

/// The top-level table that holds the hooks. A plain value under it is
/// an option (`hooks.rate_limit`), not a hook.
pub const HOOKS_TABLE: &str = "hooks";

/// What a hook's job's command starts with: `hook:doc.opened`.
pub const JOB_PREFIX: &str = "hook:";

/// The events the core publishes today. A hook on any other name loads
/// with a warning, and is kept: it runs if the event ever comes.
/// `nav.moved`, `sel.changed` and `session.closing` are in the
/// contract's list but nobody publishes them yet.
pub const PUBLISHED: [&str; 13] = [
    "doc.opened",
    "doc.closed",
    "doc.reloaded",
    "doc.progressed",
    "doc.finished",
    "dir.finished",
    "job.finished",
    "search.progressed",
    "search.finished",
    "sym.progressed",
    "sym.finished",
    "sym.upgraded",
    "user.finished",
];

/// The window the rate limit counts in.
const WINDOW: Duration = Duration::from_secs(1);

/// The hooks that an event was caused by, by event name.
///
/// An event may have been asked for by several at once, each with causes of
/// its own: a reload that a hook's line and a reader wait for. A hook then
/// caused it only if it is among the causes of each who asked, and whatever
/// comes of the event is caused by all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Causes {
    /// Those among the causes of each who asked.
    of_each: BTreeSet<String>,
    /// Those among the causes of anyone who asked.
    of_any: BTreeSet<String>,
}

impl FromIterator<String> for Causes {
    fn from_iter<I: IntoIterator<Item = String>>(hooks: I) -> Causes {
        let of_each: BTreeSet<String> = hooks.into_iter().collect();
        Causes {
            of_any: of_each.clone(),
            of_each,
        }
    }
}

impl Causes {
    /// None: a reader, a script or the program itself did it.
    pub fn new() -> Causes {
        Causes::default()
    }

    /// The causes of what has these and `other`, both.
    pub fn and(mut self, other: &Causes) -> Causes {
        self.of_each.extend(other.of_each.iter().cloned());
        self.of_any.extend(other.of_any.iter().cloned());
        self
    }

    /// The causes of what was asked for twice, with these and with `other`.
    pub fn or(mut self, other: &Causes) -> Causes {
        self.of_each.retain(|hook| other.of_each.contains(hook));
        self.of_any.extend(other.of_any.iter().cloned());
        self
    }

    /// The causes of what the hook on `hook` does when it runs for an event
    /// with these.
    pub fn of_a_run(&self, hook: &str) -> Causes {
        let hooks = self.of_any.iter().cloned();
        hooks.chain([hook.to_owned()]).collect()
    }
}

/// The hooks declared in the TOML `text` of one configuration file, each
/// named by its event. Text that is not TOML declares nothing and is not
/// reported here.
pub fn parse(text: &str) -> Declarations {
    parse_table(
        text,
        &Table {
            name: HOOKS_TABLE,
            label: |event| format!("{HOOKS_TABLE}.\"{event}\""),
            check,
            values_are_options: true,
        },
    )
}

/// Whether `name` may be a hook's event: published, unknown (a
/// warning), or no event name at all.
fn check(name: &str, value: &DeValue<'_>) -> Check {
    if is_published(name) {
        return Check::Valid;
    }
    if is_event_name(name) {
        return Check::Warn(format!(
            "warning: `{HOOKS_TABLE}.\"{name}\"`: no event `{name}` is published; the \
             hook is kept and runs if it ever is"
        ));
    }
    let quoted = match value {
        DeValue::Table(table) => table
            .iter()
            .find(|(_, value)| matches!(value.get_ref(), DeValue::Table(_)))
            .map(|(key, _)| format!("{name}.{}", key.get_ref())),
        _ => None,
    };
    Check::Invalid(match quoted {
        Some(event) => format!(
            "`{HOOKS_TABLE}.{name}` is not an event name: write the event in quotes, \
             `[{HOOKS_TABLE}.\"{event}\"]`"
        ),
        None => format!(
            "`{HOOKS_TABLE}.\"{name}\"` is not an event name: lower-case words of \
             letters, digits and underscores, starting with a letter, joined by dots, \
             such as `doc.opened`"
        ),
    })
}

/// Whether `name` has the shape of an event name: two or more dotted
/// segments, each a lower-case letter followed by lower-case letters,
/// digits or underscores.
fn is_event_name(name: &str) -> bool {
    let segment = |s: &str| {
        let mut chars = s.chars();
        chars.next().is_some_and(|c| c.is_ascii_lowercase())
            && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    name.contains('.') && name.split('.').all(segment)
}

/// Whether the core publishes the event `name`.
pub fn is_published(name: &str) -> bool {
    PUBLISHED.contains(&name)
}

/// The command a hook on `event` runs its job as: `hook:<event>`.
pub fn job_command(event: &str) -> String {
    format!("{JOB_PREFIX}{event}")
}

/// Whether the hook on event `hook` may run for an event caused by
/// `causes`: not when it is itself among those of each who asked for it, so a hook is never
/// re-entered by an event its own action raised, directly or through
/// other hooks.
pub fn may_run(hook: &str, causes: &Causes) -> bool {
    !causes.of_each.contains(hook)
}

/// How often each hook ran in its current window. A window starts at the
/// first event after the previous one ended and lasts a second; once a
/// hook ran `limit` times in it, its further events in the window are
/// dropped, never queued.
#[derive(Debug, Default)]
pub struct RateLimit {
    windows: HashMap<String, (Instant, u64)>,
}

impl RateLimit {
    /// Whether the hook on `hook` may run at `now`, at most `limit` times
    /// a window; counts the run when it may.
    pub fn admit(&mut self, hook: &str, now: Instant, limit: u64) -> bool {
        let window = self.windows.entry(hook.to_owned()).or_insert((now, 0));
        if now >= window.0 + WINDOW {
            *window = (now, 0);
        }
        if window.1 >= limit {
            return false;
        }
        window.1 += 1;
        true
    }
}

/// Which hooks the jobs that hooks started were caused by, so that the
/// events of such a job (`job.finished`, `user.finished`, progress:
/// every event whose `data.job` names it) are caused by them too.
#[derive(Debug, Default)]
pub struct Guard {
    jobs: HashMap<String, Causes>,
}

impl Guard {
    /// Records the job `job` (its id) as caused by `causes`.
    pub fn started(&mut self, job: &str, causes: Causes) {
        self.jobs.insert(job.to_owned(), causes);
    }

    /// The hooks the event `name` with `data` was caused by: those of the
    /// job its `data.job` names, if a hook started it. The job is
    /// forgotten once its namespace's finished event, the last it
    /// publishes (after `job.finished`), goes by.
    pub fn causes(&mut self, name: &str, data: &Value) -> Causes {
        let Some(job) = data.get("job").and_then(Value::as_str) else {
            return Causes::new();
        };
        let last = name.ends_with(".finished") && name != "job.finished";
        let causes = if last {
            self.jobs.remove(job)
        } else {
            self.jobs.get(job).cloned()
        };
        causes.unwrap_or_default()
    }
}
