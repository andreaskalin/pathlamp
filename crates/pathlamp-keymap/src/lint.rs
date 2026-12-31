//! The keymap lint: checks a profile, layered on `base`, against the
//! rules of `docs/research/terminal-compatibility.md` section 0.
//!
//! A pure function over the loader's output. Errors fail the build; the
//! informational list does not.

use std::fmt;

use crate::layers::hidden_by;
use crate::{
    Bindings, Context, Key, KeyCode, Labels, Layer, Layers, LoadError, Loaded, Modifiers,
    PROFILE_NAMES, RawEntry, load, notation, parse,
};

/// One finding: where, which command, and what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub profile: String,
    pub context: Context,
    pub command: String,
    pub problem: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} / {}: `{}`: {}",
            self.profile, self.context, self.command, self.problem
        )
    }
}

/// What the lint found. Only `errors` fails a build; `info` lists chords
/// that a multiplexer's default configuration takes, which an alias is
/// allowed to be shadowed by, and the digits bound as keys where counts
/// are typed, which are allowed but hide the counts that start with them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub errors: Vec<Problem>,
    pub info: Vec<Problem>,
}

impl Report {
    fn extend(&mut self, other: Report) {
        self.errors.extend(other.errors);
        self.info.extend(other.info);
    }
}

/// Why a lint could not run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LintError {
    /// A name that is not a shipped profile.
    UnknownProfile(String),
    /// A file that does not load.
    Load(LoadError),
}

impl fmt::Display for LintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LintError::UnknownProfile(name) => write!(
                f,
                "unknown profile `{name}`; one of {}",
                PROFILE_NAMES.join(", ")
            ),
            LintError::Load(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LintError {}

impl From<LoadError> for LintError {
    fn from(e: LoadError) -> Self {
        LintError::Load(e)
    }
}

/// Lints the shipped profiles called `names`; every shipped profile when
/// `names` is empty.
pub fn lint_shipped(names: &[&str]) -> Result<Report, LintError> {
    let all: Vec<&str> = PROFILE_NAMES.to_vec();
    let names = if names.is_empty() { &all[..] } else { names };
    let base = crate::base();
    let mut report = Report::default();
    let mut profiles = Vec::new();
    for name in names {
        let profile =
            crate::profile(name).ok_or_else(|| LintError::UnknownProfile((*name).to_string()))?;
        report.extend(lint(name, &base, &profile));
        profiles.push(profile);
    }
    // A subset of the profiles cannot say that no profile binds a label.
    let all_profiles = names.len() == PROFILE_NAMES.len();
    report.errors.extend(label_problems(
        crate::labels(),
        &base,
        &profiles,
        all_profiles,
    ));
    Ok(report)
}

/// What the reader's `user` layer takes from the shipped profiles called
/// `names`, every one when `names` is empty: each shipped key that gives
/// way to a sequence that begins with it. Information, not errors. A name
/// that is no profile's gives nothing; [`lint_shipped`] reports it.
pub fn lint_user(names: &[&str], user: &Layer) -> Vec<Problem> {
    let names = if names.is_empty() {
        &PROFILE_NAMES[..]
    } else {
        names
    };
    let mut found = Vec::new();
    for name in names {
        let Some(profile) = crate::profile(name) else {
            continue;
        };
        let mut layers = Layers::new(crate::base().layer);
        layers.set_profile(*name, profile.layer);
        layers.set_user(user.clone());
        for (shipped, own) in layers.given_way() {
            let (key, own) = (shipped.notation(), notation(own));
            found.push(Problem {
                profile: (*name).to_string(),
                context: shipped.context,
                command: shipped.command,
                problem: format!(
                    "the shipped `{key}` gives way to `{own}` of your own keys, so `{key}` \
                     alone does nothing; bind `{key}` too to have both"
                ),
            });
        }
    }
    found
}

/// Checks the label table `labels` against the shipped files `base` and
/// `profiles`: a bound command with no label, a label for a command no
/// file binds, a group not in the group list. These problems have the
/// profile `labels`; a missing label names the context of the first
/// binding, and the others `document`, since a table row has none.
pub fn lint_labels(labels: &Labels, base: &Loaded, profiles: &[Loaded]) -> Vec<Problem> {
    label_problems(labels, base, profiles, true)
}

fn label_problems(
    labels: &Labels,
    base: &Loaded,
    profiles: &[Loaded],
    unused: bool,
) -> Vec<Problem> {
    let problem = |context, command: &str, problem: String| Problem {
        profile: "labels".to_string(),
        context,
        command: command.to_string(),
        problem,
    };
    let bound: Vec<&RawEntry> = std::iter::once(base)
        .chain(profiles)
        .flat_map(|loaded| &loaded.entries)
        .collect();
    let mut found = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    for e in &bound {
        if labels.get(&e.command).is_none() && !seen.contains(&e.command.as_str()) {
            seen.push(&e.command);
            found.push(problem(
                e.context,
                &e.command,
                "bound in a shipped profile but has no label in `profiles/labels.toml`".into(),
            ));
        }
    }
    for (command, label) in labels.entries() {
        if unused && !labels.is_own(command) && !bound.iter().any(|e| &e.command == command) {
            found.push(problem(
                Context::Document,
                command,
                "has a label, but is bound by no shipped profile".into(),
            ));
        }
        if !labels.groups().contains(&label.group) {
            found.push(problem(
                Context::Document,
                command,
                format!(
                    "unknown group `{}`; one of {}",
                    label.group,
                    labels.groups().join(", ")
                ),
            ));
        }
    }
    found
}

/// Lints profile file `text`, named `name`, layered on the shipped base.
pub fn lint_text(name: &str, text: &str) -> Result<Report, LoadError> {
    Ok(lint(name, &crate::base(), &load(name, text)?))
}

/// Lints `profile` layered on `base`.
pub fn lint(name: &str, base: &Loaded, profile: &Loaded) -> Report {
    let mut cx = Cx {
        name,
        effective: effective(base, profile),
        report: Report::default(),
    };
    cx.duplicates("base", base);
    cx.duplicates(name, profile);
    cx.give_way(&[base, profile]);
    cx.reachability();
    cx.backspace();
    cx.prefixes();
    cx.hidden();
    cx.intercepted();
    cx.digits();
    cx.report
}

struct Cx<'a> {
    name: &'a str,
    /// The bindings in force: `base` rows not overridden, then the
    /// profile's, the later row of a repeated sequence winning.
    effective: Vec<&'a RawEntry>,
    report: Report,
}

fn effective<'a>(base: &'a Loaded, profile: &'a Loaded) -> Vec<&'a RawEntry> {
    let mut rows: Vec<&RawEntry> = Vec::new();
    for e in base.entries.iter().chain(&profile.entries) {
        rows.retain(|r| (r.context, &r.keys) != (e.context, &e.keys));
        rows.push(e);
    }
    rows
}

fn is_chord(key: &Key) -> bool {
    key.mods.ctrl || key.mods.alt
}

/// A chord of the "Keys to avoid or double-bind" table that must never
/// be the only way to a command. `ctrl-z`, `ctrl-c` and `ctrl-\` are
/// not here: they are reserved for signals and have no bare key by nature.
fn is_forbidden(key: &Key) -> bool {
    match key.code {
        KeyCode::Char(c) if key.mods.ctrl && !key.mods.shift => {
            matches!(c, '/' | '_' | '7' | ' ' | '@' | '2' | 's' | 'q')
        }
        KeyCode::Enter => key.mods.shift || key.mods.ctrl,
        KeyCode::Tab => key.mods.ctrl,
        _ => key.mods.ctrl && key.mods.shift,
    }
}

fn is_cluster(key: &Key) -> bool {
    !matches!(
        key.code,
        KeyCode::Char(_) | KeyCode::Enter | KeyCode::Backspace
    )
}

/// A path to a command usable with no Ctrl or Alt and no forbidden chord.
fn is_unmodified(keys: &[Key]) -> bool {
    keys.iter().all(|k| !is_chord(k) && !is_forbidden(k))
}

/// An unmodified path that also avoids the navigation cluster, which is
/// missing on some keypads.
fn is_plain(keys: &[Key]) -> bool {
    is_unmodified(keys) && keys.iter().all(|k| !is_cluster(k))
}

/// The movement a command string is, by the lint's equivalences: the
/// scroll commands by line and page are each their own (`count`
/// included, so down and up need separate paths); "top" is
/// `target=top` or `target=line value=1`, "bottom" is `target=bottom`
/// or `target=line` with no value, and any other `target=line` is its own.
fn movement(command: &str) -> Option<String> {
    let mut words = command.split_whitespace();
    let method = words.next()?;
    let args: Vec<(&str, &str)> = words.filter_map(|w| w.split_once('=')).collect();
    let arg = |k: &str| args.iter().find(|(a, _)| *a == k).map(|(_, v)| *v);
    match (method, arg("unit"), arg("target")) {
        ("view.scroll", Some("line" | "page"), _) => Some(command.to_string()),
        ("view.goto", _, Some("top")) => Some("top".into()),
        ("view.goto", _, Some("line")) if arg("value") == Some("1") => Some("top".into()),
        ("view.goto", _, Some("bottom")) => Some("bottom".into()),
        ("view.goto", _, Some("line")) if arg("value").is_none() => Some("bottom".into()),
        ("view.goto", _, Some("line")) => Some(command.to_string()),
        _ => None,
    }
}

impl<'a> Cx<'a> {
    fn error(&mut self, context: Context, command: &str, problem: String) {
        self.report.errors.push(Problem {
            profile: self.name.to_string(),
            context,
            command: command.to_string(),
            problem,
        });
    }

    /// Bindings of `context` and the contexts it falls through to, minus
    /// the ones a nearer context shadows by binding the same sequence
    /// and the ones it hides by binding or beginning their first key.
    fn visible(&self, context: Context) -> Vec<&'a RawEntry> {
        self.layered(context)
            .into_iter()
            .filter_map(|(row, hidden_by)| hidden_by.is_none().then_some(row))
            .collect()
    }

    /// The rows `visible` walks, each with the nearest row of a nearer
    /// context that hides it, if any. Rows a nearer context binds under
    /// the same sequence are left out.
    fn layered(&self, context: Context) -> Vec<(&'a RawEntry, Option<&'a RawEntry>)> {
        let mut seen: Vec<&[Key]> = Vec::new();
        let mut nearer: Vec<&'a RawEntry> = Vec::new();
        let mut trie = Bindings::new();
        let mut out = Vec::new();
        let mut at = Some(context);
        while let Some(c) = at {
            let here: Vec<&RawEntry> = self
                .effective
                .iter()
                .copied()
                .filter(|e| e.context == c)
                .collect();
            for e in &here {
                if !seen.contains(&e.keys.as_slice()) {
                    let hider = hidden_by(&trie, &e.keys).then(|| {
                        let alone = |n: &RawEntry| {
                            let mut one = Bindings::new();
                            one.insert(&n.keys, "")
                                .expect("a row holds no empty sequence");
                            hidden_by(&one, &e.keys)
                        };
                        nearer
                            .iter()
                            .copied()
                            .find(|n| alone(n))
                            .unwrap_or(nearer[0])
                    });
                    out.push((*e, hider));
                }
            }
            seen.extend(here.iter().map(|e| e.keys.as_slice()));
            for n in &here {
                trie.insert(&n.keys, "")
                    .expect("a row holds no empty sequence");
            }
            nearer.extend(here);
            at = c.fallback();
        }
        out
    }

    /// A binding of a fallback context that a nearer context hides by
    /// binding or beginning its first key: a choice of the profile, so
    /// information and not an error.
    fn hidden(&mut self) {
        for context in Context::ALL {
            for (row, hider) in self.layered(context) {
                let Some(hider) = hider else { continue };
                self.report.info.push(Problem {
                    profile: self.name.to_string(),
                    context,
                    command: row.command.clone(),
                    problem: format!(
                        "`{}` of `{}` is hidden by `{}`, which this context binds or \
                         begins, so it is not reached in `{context}`",
                        row.notation, row.context, hider.notation,
                    ),
                });
            }
        }
    }

    /// Check (c): the same sequence twice in one context of one file.
    fn duplicates(&mut self, file: &str, loaded: &Loaded) {
        for context in Context::ALL {
            let rows: Vec<&RawEntry> = loaded
                .entries
                .iter()
                .filter(|e| e.context == context)
                .collect();
            for (i, a) in rows.iter().enumerate() {
                for (j, b) in rows.iter().enumerate().skip(i + 1) {
                    if a.keys == b.keys {
                        self.error(
                            context,
                            &b.command,
                            format!(
                                "`{}` is bound twice in {file}: rows {} and {} of `{context}`",
                                b.notation,
                                i + 1,
                                j + 1
                            ),
                        );
                    }
                }
            }
        }
    }

    /// Every key a `give_way` list names is bound alone in that context
    /// by the files.
    fn give_way(&mut self, files: &[&Loaded]) {
        for context in Context::ALL {
            let mut unbound: Vec<String> = files
                .iter()
                .flat_map(|loaded| loaded.layer.giving_way(context))
                .filter(|key| {
                    !self
                        .effective
                        .iter()
                        .any(|e| e.context == context && e.keys == [*key])
                })
                .map(|key| crate::format(&key))
                .collect();
            unbound.sort();
            for key in unbound {
                self.error(
                    context,
                    "give_way",
                    format!("`{key}` is in `give_way` but is not bound in `{context}`"),
                );
            }
        }
    }

    /// Checks (a) and (b): every bound command has an unmodified path,
    /// and the movements one off the navigation cluster.
    fn reachability(&mut self) {
        let mut done: Vec<(Context, String)> = Vec::new();
        let rows: Vec<&RawEntry> = self.effective.clone();
        for e in rows {
            if done.contains(&(e.context, e.command.clone())) {
                continue;
            }
            done.push((e.context, e.command.clone()));
            let visible = self.visible(e.context);
            let paths: Vec<&RawEntry> = visible
                .iter()
                .copied()
                .filter(|o| o.command == e.command)
                .collect();
            let exempt = matches!(e.command.as_str(), "term.suspend" | "view.redraw")
                && visible
                    .iter()
                    .any(|o| o.command == "prompt.open kind=command" && is_plain(&o.keys));
            if !exempt && !paths.iter().any(|o| is_unmodified(&o.keys)) {
                let all_forbidden = paths.iter().all(|o| o.keys.iter().any(is_forbidden));
                let spelled: Vec<String> = paths.iter().map(|o| notation(&o.keys)).collect();
                let problem = if all_forbidden {
                    format!(
                        "only bound to a forbidden chord ({}); see `Keys to avoid or double-bind`",
                        spelled.join(", ")
                    )
                } else {
                    format!(
                        "no path without ctrl or alt (bound: {})",
                        spelled.join(", ")
                    )
                };
                self.error(e.context, &e.command, problem);
                continue;
            }
            if exempt && paths.iter().all(|o| o.keys.iter().any(is_forbidden)) {
                self.error(
                    e.context,
                    &e.command,
                    "only bound to a forbidden chord".to_string(),
                );
            }
            if let Some(class) = movement(&e.command) {
                let reached = visible.iter().any(|o| {
                    movement(&o.command).as_deref() == Some(class.as_str()) && is_plain(&o.keys)
                });
                if !reached {
                    let spelled: Vec<String> = visible
                        .iter()
                        .filter(|o| movement(&o.command).as_deref() == Some(class.as_str()))
                        .map(|o| notation(&o.keys))
                        .collect();
                    self.error(
                        e.context,
                        &e.command,
                        format!(
                            "movement reachable only through the navigation cluster or chords ({}); \
                             it needs a letter, digit, punctuation, space, enter or backspace",
                            spelled.join(", ")
                        ),
                    );
                }
            }
        }
    }

    /// `ctrl-h` and `backspace` must mean the same in every context that
    /// binds either.
    fn backspace(&mut self) {
        let ctrl_h = parse("ctrl-h").expect("a valid key");
        let backspace = parse("backspace").expect("a valid key");
        for context in Context::ALL {
            let binds = |k: &Key| {
                self.effective
                    .iter()
                    .any(|e| e.context == context && e.keys == [*k])
            };
            if !binds(&ctrl_h) && !binds(&backspace) {
                continue;
            }
            let visible = self.visible(context);
            let command = |k: &Key| {
                visible
                    .iter()
                    .find(|e| e.keys == [*k])
                    .map(|e| e.command.clone())
            };
            let (a, b) = (command(&ctrl_h), command(&backspace));
            if a != b {
                let show = |c: &Option<String>| {
                    c.as_ref()
                        .map_or("nothing".to_string(), |c| format!("`{c}`"))
                };
                self.error(
                    context,
                    a.as_deref().or(b.as_deref()).unwrap_or_default(),
                    format!(
                        "`ctrl-h` is bound to {} but `backspace` to {}; they must mean the same",
                        show(&a),
                        show(&b)
                    ),
                );
            }
        }
    }

    /// `ctrl-c` and `ctrl-h` as the first key of a sequence.
    fn prefixes(&mut self) {
        let reserved = [
            parse("ctrl-c").expect("a valid key"),
            parse("ctrl-h").expect("a valid key"),
        ];
        let rows: Vec<&RawEntry> = self.effective.clone();
        for e in rows {
            if e.keys.len() > 1 && reserved.contains(&e.keys[0]) {
                self.error(
                    e.context,
                    &e.command,
                    format!(
                        "`{}` starts a sequence with `{}`, which is reserved",
                        e.notation,
                        crate::format(&e.keys[0])
                    ),
                );
            }
        }
    }

    /// Check (e): a digit `1`-`9` bound as a key where counts are typed
    /// (`document` and the contexts that fall through to it) hides the
    /// counts that start with it.
    fn digits(&mut self) {
        let rows: Vec<&RawEntry> = self.effective.clone();
        for e in rows {
            let counts =
                e.context == Context::Document || e.context.fallback() == Some(Context::Document);
            let [key] = e.keys[..] else { continue };
            let digit =
                matches!(key.code, KeyCode::Char('1'..='9')) && key.mods == Modifiers::default();
            if counts && digit {
                self.report.info.push(Problem {
                    profile: self.name.to_string(),
                    context: e.context,
                    command: e.command.clone(),
                    problem: format!(
                        "`{}` bound as a key hides counts that start with it",
                        e.notation
                    ),
                });
            }
        }
    }

    /// Check (d): chords the default zellij and tmux configurations take.
    fn intercepted(&mut self) {
        let rows: Vec<&RawEntry> = self.effective.clone();
        for e in rows {
            let first = e.keys[0];
            let Some(who) = intercepting(&first) else {
                continue;
            };
            self.report.info.push(Problem {
                profile: self.name.to_string(),
                context: e.context,
                command: e.command.clone(),
                problem: format!("`{}` is intercepted by {who}", crate::format(&first)),
            });
        }
    }
}

/// Who takes `key` in a default configuration, per section 0 of the
/// terminal compatibility research.
fn intercepting(key: &Key) -> Option<&'static str> {
    if !is_chord(key) {
        return None;
    }
    let KeyCode::Char(c) = key.code else {
        return (key.mods.alt
            && !key.mods.ctrl
            && matches!(
                key.code,
                KeyCode::Up | KeyCode::Down | KeyCode::Left | KeyCode::Right
            ))
        .then_some("zellij (focus movement)");
    };
    if key.mods.ctrl && !key.mods.alt {
        return match c {
            'g' => Some("zellij (lock)"),
            'p' => Some("zellij (pane mode)"),
            't' => Some("zellij (tab mode)"),
            'n' => Some("zellij (resize mode)"),
            'h' => Some("zellij (move mode)"),
            's' => Some("zellij (scroll mode)"),
            'o' => Some("zellij (session mode)"),
            'b' => Some("zellij (tmux mode) and the tmux prefix"),
            'q' => Some("zellij (quit)"),
            _ => None,
        };
    }
    if key.mods.alt && !key.mods.ctrl {
        return match c {
            'f' | 'n' | 'i' | 'o' | 'p' => {
                Some("zellij (floating panes, new pane, move tab, pane groups)")
            }
            'h' | 'j' | 'k' | 'l' => Some("zellij (focus movement)"),
            '=' | '+' | '-' => Some("zellij (resize)"),
            '[' | ']' => Some("zellij (swap layouts)"),
            _ => None,
        };
    }
    None
}
