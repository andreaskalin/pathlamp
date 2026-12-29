//! `config.*`: the options registry of `pathlamp-config`, held as a state
//! slot. `config.set` changes a value for the running session only.

use std::path::PathBuf;
use std::sync::Arc;

use pathlamp_model::{Document, DocumentKind};

use super::open::Open;
use super::{hooks, keys, open_with, send, user};
use crate::config_files::{ConfigIssue, ConfigLoad};
use crate::draw::Drawings;
use crate::highlight::Highlights;
use crate::index::Indexing;
use crate::jobs::Jobs;
use crate::links::Links;
use pathlamp_command::{
    CommandSpec, Context, Empty, Error, Layer, NoParams, RegisterError, Registry, Stability,
};
use pathlamp_config::{OptionInfo, Source};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Deserialize, JsonSchema)]
struct NameParams {
    /// The option's name, such as `tui.breadcrumbs`.
    name: String,
}

#[derive(Deserialize, JsonSchema)]
struct SetParams {
    /// The option's name.
    name: String,
    /// The new value; it must fit the option's schema.
    value: Value,
}

/// One option, as `config.list` lists it.
#[derive(Serialize, JsonSchema)]
struct OptionEntry {
    name: String,
    description: String,
    default: Value,
    /// The current value.
    value: Value,
    /// The option's JSON Schema.
    schema: Value,
}

impl From<OptionInfo> for OptionEntry {
    fn from(o: OptionInfo) -> Self {
        OptionEntry {
            name: o.name,
            description: o.description,
            default: o.default,
            value: o.value,
            schema: o.schema,
        }
    }
}

#[derive(Serialize, JsonSchema)]
struct OptionList {
    options: Vec<OptionEntry>,
}

/// Where one option's effective value came from.
#[derive(Serialize, JsonSchema)]
struct SourceEntry {
    name: String,
    /// `built-in`, `base`, `profile`, `user`, `environment`, `command-line` or `runtime`.
    layer: &'static str,
    /// The file the value was read from, for `base`, `profile` and
    /// `user`.
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<String>,
    /// The 1-based line of the value in `file`.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
}

#[derive(Serialize, JsonSchema)]
struct SourceList {
    sources: Vec<SourceEntry>,
}

/// One problem found reading a configuration file.
#[derive(Serialize, JsonSchema)]
struct Failure {
    file: String,
    /// The 1-based line, when the problem is on one.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    message: String,
}

#[derive(Serialize, JsonSchema)]
struct ReloadResult {
    failures: Vec<Failure>,
}

/// Puts the symbol rules and tags queries the configuration holds in
/// effect at start-up, for the highlighting of open documents and for
/// the index. A query the chooser refuses is an issue of the
/// configuration, as a rule file's error is.
pub(crate) fn apply_rules(registry: &mut Registry) {
    let config = registry
        .state::<ConfigLoad>()
        .expect("the configuration slot is inserted at registration");
    let rules = Arc::new(config.rules.clone());
    let queries = config.queries.clone();
    let highlights = registry
        .state_mut::<Highlights>()
        .expect("the highlighting slot is inserted at registration");
    highlights.set_rules(Arc::clone(&rules), &queries);
    let refused = query_issues(highlights);
    registry
        .state_mut::<Indexing>()
        .expect("the indexing slot is inserted at registration")
        .set_rules(rules, &queries);
    registry
        .state_mut::<ConfigLoad>()
        .expect("the configuration slot is inserted at registration")
        .issues
        .extend(refused);
}

/// The queries `highlights` refused, as issues of the configuration.
fn query_issues(highlights: &Highlights) -> Vec<ConfigIssue> {
    highlights
        .query_issues()
        .iter()
        .map(|issue| ConfigIssue {
            file: PathBuf::from(&issue.path),
            line: None,
            message: issue.reason.clone(),
        })
        .collect()
}

/// Frees the woven documents the detection holds once the option
/// `nav.implicit_links` is off; what was found stays.
fn release_woven_when_off(ctx: &mut Context<'_, ConfigLoad>) {
    if ctx.state_mut().implicit_links() {
        return;
    }
    if let Some(links) = ctx.other_state::<Links>() {
        links.release_woven();
    }
}

/// Stops the reads of image files when the options `view.images` and
/// `view.draw` let none be shown any more.
fn stop_images_when_off(ctx: &mut Context<'_, ConfigLoad>) {
    if ctx.state_mut().shows_images() {
        return;
    }
    let drawings = ctx.other_state::<Drawings>();
    let stopped = drawings.map_or_else(Vec::new, Drawings::turn_images_off);
    if let Some(jobs) = ctx.other_state::<Jobs>() {
        for number in stopped {
            jobs.cancel(number);
        }
    }
}

/// The same after a reload. When the files are not those that were in
/// effect, the jobs that began under the old rules are cancelled, and
/// the highlighting of each open `source` document that had a job is
/// started again, as an outline would start it, so that `sym.upgraded`
/// follows for each and every client refreshes by what it already
/// does. A document never highlighted has nothing to renew: its first
/// outline starts its job.
fn renew_rules(ctx: &mut Context<'_, ConfigLoad>) {
    let rules = Arc::new(ctx.state_mut().rules.clone());
    let queries = ctx.state_mut().queries.clone();
    let threshold = ctx.state_mut().long_line_threshold();
    let mut refused = Vec::new();
    let stopped = ctx.other_state::<Highlights>().and_then(|highlights| {
        let stopped = highlights.set_rules(Arc::clone(&rules), &queries);
        refused = query_issues(highlights);
        stopped
    });
    ctx.state_mut().issues.extend(refused);
    if let Some(indexing) = ctx.other_state::<Indexing>() {
        indexing.set_rules(Arc::clone(&rules), &queries);
    }
    let Some(stopped) = stopped else {
        return;
    };
    if let Some(jobs) = ctx.other_state::<Jobs>() {
        for (_, job) in &stopped {
            jobs.cancel(*job);
        }
    }
    let documents: Vec<Arc<Document>> = ctx
        .other_state::<Open>()
        .map(|open| {
            open.documents()
                .iter()
                .filter(|document| document.kind == DocumentKind::Source)
                .filter(|document| stopped.iter().any(|(path, _)| *path == document.path))
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    for document in documents {
        let (path, revision) = (document.path.clone(), document.revision);
        let Some(highlights) = ctx.other_state::<Highlights>() else {
            return;
        };
        highlights.first_ask(&path, revision);
        let plan = highlights.plan(document, threshold, None);
        let Some(jobs) = ctx.other_state::<Jobs>() else {
            return;
        };
        let (_, started) = plan.spawn(jobs);
        if let Some(highlights) = ctx.other_state::<Highlights>() {
            highlights.started(started);
        }
    }
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegisterError> {
    registry.insert_state(ConfigLoad::default())?;
    registry.register_with_state(
        CommandSpec::new(
            "config.get",
            Layer::Session,
            Stability::Unstable,
            "Returns the effective value of the option `name`. An unknown \
             option: error 1001, `config.unknown_option`, whose \
             `data.did_you_mean` names the closest option when one is close.",
        ),
        |config: &mut ConfigLoad, p: NameParams| config.options.get(&p.name).cloned(),
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "config.set",
            Layer::Session,
            Stability::Unstable,
            "Sets the option `name` to `value` for the running session; \
             nothing is written to a file. A value that does not fit the \
             option's schema: -32602, `config.invalid_value`, and the \
             option is unchanged. An unknown option: error 1001, with \
             `data.did_you_mean` when one is close. Returns an \
             empty object. The keymap follows `keys.profile`.",
        ),
        |ctx: &mut Context<'_, ConfigLoad>, p: SetParams| {
            ctx.state_mut().options.set(&p.name, p.value)?;
            keys::follow_profile_option(ctx);
            release_woven_when_off(ctx);
            stop_images_when_off(ctx);
            Ok::<Empty, Error>(Empty {})
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "config.toggle",
            Layer::Session,
            Stability::Unstable,
            "Flips the boolean option `name` and returns its new value. An \
             option that is not boolean: -32602, `config.not_boolean`; an \
             unknown option: error 1001.",
        ),
        |ctx: &mut Context<'_, ConfigLoad>, p: NameParams| {
            let value = ctx.state_mut().options.toggle(&p.name)?;
            release_woven_when_off(ctx);
            stop_images_when_off(ctx);
            Ok::<_, Error>(value)
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "config.list",
            Layer::Session,
            Stability::Unstable,
            "Lists every option, sorted by name, each with its `name`, \
             `description`, `default`, current `value` and JSON `schema`.",
        ),
        |config: &mut ConfigLoad, _: NoParams| {
            Ok::<OptionList, Error>(OptionList {
                options: config.options.list().into_iter().map(Into::into).collect(),
            })
        },
    )?;
    registry.register_with_state(
        CommandSpec::new(
            "config.sources",
            Layer::Session,
            Stability::Unstable,
            "Lists, for every option in the order of `config.list`, the layer \
             its effective value came from: `built-in`, `base`, `profile`, \
             `user`, `environment`, `command-line` or `runtime`, and for a file layer the \
             `file` and the `line` of the value.",
        ),
        |config: &mut ConfigLoad, _: NoParams| {
            let sources = config
                .options
                .list()
                .into_iter()
                .map(|o| {
                    let source = config.options.source(&o.name)?;
                    let (file, line) = match source {
                        Source::File { path, line, .. } => {
                            (Some(path.display().to_string()), Some(*line))
                        }
                        _ => (None, None),
                    };
                    Ok(SourceEntry {
                        name: o.name,
                        layer: source.layer_name(),
                        file,
                        line,
                    })
                })
                .collect::<Result<_, Error>>()?;
            Ok::<SourceList, Error>(SourceList { sources })
        },
    )?;
    registry.register_with_context(
        CommandSpec::new(
            "config.reload",
            Layer::Session,
            Stability::Unstable,
            "Reads the base, profile and user files and `PATHLAMP` again; \
             values set with `config.set` are kept. Returns `failures`, one \
             per problem found with `file` (for `PATHLAMP` or `--set`, that \
             name), `line` and `message`; a file that is broken falls \
             back to the layer below for the options it does not set \
             validly. The `[keys.<context>]` tables of the user file replace \
             the whole `user` keymap layer, and a problem in them is a \
             failure too; a key sequence half typed resolves against the \
             bindings it started with. The `[commands.<name>]` tables of \
             every file replace the whole set of `user.*` commands, before \
             the key tables are read, so a key may name a command added; \
             `rpc.discover` lists the new set. The `[hooks.\"<event>\"]` \
             tables of every file replace the whole set of hooks, and the \
             `[open_with.<ext>]` tables the whole set of open-with rules, and the `[send.<tool>]` tables the `submit` and `to` of the send commands (a pane set with `user.send_pane` stays). The symbol rules (`rules/<language>.toml`) and, in a \
             build with the `tree-sitter` feature, the tags queries \
             (`queries/<language>/tags.scm`) are read again; a query the \
             build refuses is a failure too and the bundled one stays; \
             when the files are not those in effect, each open \
             source document's highlighting job is started again, so \
             that its outline has the new rules once `sym.upgraded` is \
             published (until then it is empty), and the index is of other \
             rules, so `sym.search` is not complete until `sym.index` has \
             run. Otherwise session state and open documents are untouched.",
        ),
        |ctx: &mut Context<'_, ConfigLoad>, _: NoParams| {
            ctx.state_mut().reload();
            release_woven_when_off(ctx);
            stop_images_when_off(ctx);
            user::reload(ctx);
            hooks::reload(ctx);
            open_with::reload(ctx);
            send::reload(ctx);
            keys::reload_user_file(ctx);
            renew_rules(ctx);
            Ok::<ReloadResult, Error>(ReloadResult {
                failures: ctx
                    .state_mut()
                    .issues
                    .iter()
                    .map(|i| Failure {
                        file: i.file.display().to_string(),
                        line: i.line,
                        message: i.message.clone(),
                    })
                    .collect(),
            })
        },
    )?;
    Ok(())
}
