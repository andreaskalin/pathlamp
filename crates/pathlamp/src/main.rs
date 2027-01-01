//! The `pathlamp` binary: the viewer (`pathlamp FILE`), `pathlamp run`,
//! which runs commands in a transient core and exits, `pathlamp caps`
//! `pathlamp render` and `pathlamp serve --headless`.

// `eprintln!` writes what it is given raw: see `say`.
#![deny(clippy::print_stderr)]

use std::io::{self, IsTerminal, Write};
use std::process::ExitCode;
use std::time::Duration;

use clap::{CommandFactory, FromArgMatches, Parser, Subcommand};
use pathlamp_command::MAX_REQUEST_LINE;
use pathlamp_core::Session;
use pathlamp_core::jobs::handle_job;
use pathlamp_core::wire::{encode, handle_line_waiting};
use pathlamp_layout::Glyphs;
use pathlamp_platform::signals::{Signal, before_an_end_by, is_ending, wait_for_an_end};
use pathlamp_platform::spawn::end_listed;
use pathlamp_rpc::lines::{Line, read_bounded_line, request_too_large_response};
use pathlamp_term::{Background, ColorMode, GlyphSet, Overrides, lifecycle};
use pathlamp_text::sanitise;
use serde_json::{Value, json};

mod clip_commands;
mod ctl;
mod generate;
mod names;
mod opening;
mod render;
mod request;
mod serve;
mod term_commands;
mod viewer;

/// A read-only terminal viewer and navigator for markdown and source code.
#[derive(Parser)]
// clap does not wrap the usage line, so it is written in two lines that
// fit 80 columns: the viewer's form, and the subcommands'.
#[command(
    name = "pathlamp",
    version,
    subcommand_precedence_over_arg = true,
    override_usage = "pathlamp [OPTIONS] [+LINE | +G | +/PATTERN] [FILE[:LINE[:COL]]]...\n       pathlamp [OPTIONS] COMMAND [ARGS]",
    after_help = "Written largely by AI (Claude), directed by Andreas Kalin."
)]
struct Cli {
    /// Do not query the terminal; rely on the environment and overrides.
    #[arg(long, global = true)]
    no_query: bool,
    /// How long to wait for the terminal's replies to queries, in
    /// milliseconds; what has not replied by then keeps the value the
    /// environment gave it.
    #[arg(long, global = true, value_name = "MS", default_value_t = 1000)]
    query_timeout: u64,
    /// auto, always, never, or a depth: none, 16, 256, rgb
    #[arg(long, global = true, value_name = "WHEN", value_parser = str::parse::<ColorMode>)]
    color: Option<ColorMode>,
    /// Use this glyph set whatever the locale and TERM say; `render`
    /// and a viewer that is not on a terminal draw `unicode` unless it
    /// is given.
    #[arg(long, global = true, value_name = "SET", value_parser = str::parse::<GlyphSet>)]
    glyphs: Option<GlyphSet>,
    /// Use the light or the dark theme, whatever the terminal says.
    #[arg(long, global = true, value_name = "MODE", value_parser = str::parse::<Background>)]
    background: Option<Background>,
    /// Read configuration from PATH instead of the default location
    /// (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`,
    /// else `~/.config/pathlamp/config.toml`, on Windows
    /// `%APPDATA%\pathlamp\config.toml`).
    #[arg(long, global = true, value_name = "PATH")]
    config: Option<std::path::PathBuf>,

    /// Layer the configuration profile NAME (`profiles/NAME.toml` in the
    /// configuration directory) over the base file; repeat to layer
    /// several, later winning. Replaces the `profile` setting. This is
    /// not a key profile: for the key bindings use `--keys`.
    #[arg(long, global = true, value_name = "NAME")]
    profile: Vec<String>,
    /// Set the option NAME to VALUE, over the file and `$PATHLAMP`
    /// layers; VALUE is JSON, or a plain string when it is not. Repeat
    /// for several.
    #[arg(long, global = true, value_name = "NAME=VALUE")]
    set: Vec<String>,
    /// The key profile: vi, emacs or less (`keys.profile`)
    #[arg(long, value_name = "NAME", value_enum, global = true)]
    keys: Option<KeysProfile>,
    /// Mouse reporting in the viewer: auto or never (`term.mouse`)
    #[arg(
        long,
        value_name = "WHEN",
        value_enum,
        hide_possible_values = true,
        global = true
    )]
    mouse: Option<MouseWhen>,
    /// Line numbers (`view.line_numbers`)
    #[arg(short = 'N', global = true)]
    line_numbers: bool,
    /// Chop long lines instead of wrapping them (`view.wrap`)
    #[arg(short = 'S', global = true)]
    chop: bool,
    /// Smart-case search (`search.case`); not in effect yet
    #[arg(short = 'i', global = true)]
    smart_case: bool,
    /// Accepted for `less`, no change (`view.raw_control`)
    #[arg(short = 'R', global = true)]
    raw_control: bool,
    /// Quit if one screen (`term.quit_if_one_screen`)
    #[arg(short = 'F', global = true)]
    quit_if_one_screen: bool,
    /// No alternate screen, the last screen stays (`term.alternate_screen`)
    #[arg(short = 'X', global = true)]
    no_alternate_screen: bool,
    /// Print the licences of everything pathlamp bundles, and exit.
    #[arg(long)]
    acknowledgements: bool,
    /// Open no control socket.
    #[arg(long)]
    no_socket: bool,
    /// Name this viewer's own session (default: the project folder's
    /// name, NAME-2 when it is taken; `session.rename` changes it). To
    /// choose the session a `ctl` command talks to, use `ctl --session NAME`.
    #[arg(long, value_name = "NAME", conflicts_with = "no_socket")]
    session: Option<String>,
    /// `list`, or the kind of one manual page or completion script to
    /// print; used by `cargo xtask docs`, not part of the interface.
    #[arg(long, hide = true, value_name = "KIND")]
    generate: Option<String>,
    #[command(subcommand)]
    mode: Option<Mode>,
    /// View FILE, or a directory as a listing, opened at a place:
    /// `+LINE`, `+G` (the last line) or `+/PATTERN` (a regular
    /// expression; the first match, which `n` and `N` continue) before
    /// or after FILE, or `FILE:LINE[:COL]`. A name that starts with a
    /// plus is given as `./+name`. With several FILEs the first is
    /// shown and the list of them is the document behind it (`nav.back`
    /// shows it, `tab` to a name and `enter` opens that file); the
    /// place is for the first. Where there is no terminal to draw on
    /// (output piped or redirected, or TERM=dumb) this is `pathlamp
    /// render FILE` for each FILE in turn, a file that fails reported
    /// on standard error and the status 1 at the end, and the place is
    /// ignored. `-` is the document on standard input, and so is no FILE
    /// with standard input not a terminal; it is read once, so
    /// `doc.reload` shows only what has arrived since, and `-` cannot be
    /// one of several FILEs.
    #[arg(value_name = "[+LINE | +G | +/PATTERN] FILE[:LINE[:COL]]...")]
    file: Vec<String>,
}

/// The values of `--keys`, the names of the shipped key profiles, those
/// of the option `keys.profile`. `--keys=NAME` is short for
/// `--set keys.profile=NAME`, and wins over it.
#[derive(Clone, Copy, clap::ValueEnum)]
enum KeysProfile {
    Vi,
    Emacs,
    Less,
}

impl KeysProfile {
    /// The `--set` assignment it stands for.
    fn assignment(self) -> String {
        let name = match self {
            KeysProfile::Vi => "vi",
            KeysProfile::Emacs => "emacs",
            KeysProfile::Less => "less",
        };
        format!("keys.profile={name}")
    }
}

/// The values of `--mouse`, those of the option `term.mouse`: auto
/// (clicks, drags and the wheel, when the terminal supports it) or never
/// (the mouse stays the terminal's). `--mouse=WHEN` is short for
/// `--set term.mouse=WHEN`, and wins over it.
#[derive(Clone, Copy, clap::ValueEnum)]
enum MouseWhen {
    Auto,
    Never,
}

impl MouseWhen {
    /// The `--set` assignment it stands for.
    fn assignment(self) -> String {
        let when = match self {
            MouseWhen::Auto => "auto",
            MouseWhen::Never => "never",
        };
        format!("term.mouse={when}")
    }
}

/// The `--set` assignment a short flag stands for, from the table
/// `PATHLAMP` uses.
fn flag_assignment(letter: char) -> Option<String> {
    pathlamp_config::flag(letter).map(|(name, value)| format!("{name}={value}"))
}

#[derive(Subcommand)]
enum Mode {
    /// Run one command (or one --batch) in a fresh core, with no server,
    /// and exit.
    #[command(after_help = RUN_HELP)]
    Run(RunArgs),
    /// Show what the terminal can do and where each value came from:
    /// `pathlamp run term.caps`, printed one field per line.
    Caps,
    /// Print a file laid out as text, in colour only when `--color`
    /// says so; no terminal UI.
    #[command(after_help = RENDER_HELP)]
    Render(RenderArgs),
    /// Run a session with no terminal attached, controlled through its
    /// socket.
    Serve(ServeArgs),
    /// Run one command in a running session, through its socket, and
    /// exit.
    #[command(after_help = ctl::HELP)]
    Ctl(ctl::CtlArgs),
}

impl Mode {
    /// The word of the mode and the command to run, for a mode that runs
    /// one.
    fn command(&self) -> Option<(&'static str, &str)> {
        match self {
            Mode::Run(args) => Some(("run", args.command.as_deref()?)),
            Mode::Ctl(args) => Some(("ctl", args.command.as_deref()?)),
            Mode::Caps | Mode::Render(_) | Mode::Serve(_) => None,
        }
    }
}

#[derive(clap::Args)]
struct ServeArgs {
    /// Serve without a terminal: the session's client is virtual.
    #[arg(long, required = true)]
    headless: bool,
    /// The session's name, which names its socket
    /// (`<runtime dir>/pathlamp/NAME.sock`). Default: the name of the
    /// project folder of the working directory, NAME-2 when it is taken.
    #[arg(long, value_name = "NAME")]
    session: Option<String>,
    /// The virtual client's size in cells, as WIDTHxHEIGHT.
    #[arg(long, required = true, value_name = "WxH")]
    size: serve::SizeArg,
}

const RENDER_HELP: &str = "\
Width, first that applies:
  1. --width
  2. the COLUMNS environment variable, when a positive integer
  3. the width of the terminal on standard output, when it is one
  4. 80

Each line has its trailing whitespace removed and ends in a newline.

Colour, by the global --color:
  auto    (default) colour only when standard output is a terminal
  always  colour even when piped, at least 16 colours, whatever NO_COLOR
          and TERM say
  never   no escape sequences at all
  none, 16, 256, rgb
          colour at that depth even when piped; none keeps bold, underline
          and the other attributes
Code in fenced blocks is highlighted. Without the escape sequences the
lines are the plain ones.

Exit status:
  0  success
  1  the file could not be read (the error object goes to stderr as JSON)
  2  usage error";

#[derive(clap::Args)]
struct RenderArgs {
    /// The file or directory to render; markdown is recognised as by
    /// `doc.parse`, any other file is shown as text. `-`, or no FILE
    /// with standard input not a terminal, is the document on standard
    /// input.
    file: Option<String>,
    /// Columns to lay out for.
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..))]
    width: Option<u16>,
}

const RUN_HELP: &str = "\
Output:
  The result is printed as one line of JSON. With --wait, a result that is
  a job handle ({\"job\":\"j1\",\"state\":\"running\"}) is waited for in the
  process, and the job's result or error is printed instead. With --raw, a string result
  is printed without quotes and an array of strings one line per item (an
  empty item is an empty line); an
  object with exactly one field whose value is a string or an array of
  strings is unwrapped the same way (so `doc.text ... --raw` prints the
  text). Any other result is printed as JSON. Raw text is sanitised:
  control and bidi characters are shown as visible stand-ins.

Exit status:
  0  success
  1  the command returned an error (the error object goes to stderr as JSON)
  2  usage error";

#[derive(clap::Args)]
struct RunArgs {
    /// Print a string result unquoted, an array of strings one per line.
    #[arg(long)]
    raw: bool,
    /// The whole parameter object, instead of KEY=VALUE pairs.
    #[arg(long, value_name = "JSON")]
    json: Option<String>,
    /// Read JSON-RPC 2.0 requests from stdin, one per line, and print one
    /// response per line.
    #[arg(long)]
    batch: bool,
    /// When the result is a job handle, wait for the job and print its
    /// result instead.
    #[arg(long, conflicts_with = "batch")]
    wait: bool,
    /// The command: namespace.verb.
    command: Option<String>,
    /// Parameters. VALUE is JSON when it is valid JSON, otherwise a
    /// string: count=3 is a number, path=a.md a string.
    #[arg(value_name = "KEY=VALUE")]
    params: Vec<String>,
}

const USAGE_ERROR: i32 = 2;

/// The widest the help is wrapped to, whatever the terminal's width.
const HELP_MAX_WIDTH: usize = 100;

/// The command as the binary runs it: the help wraps at the terminal's
/// width, and at most `HELP_MAX_WIDTH` columns.
fn cli_command() -> clap::Command {
    command_saying(option_env!("PATHLAMP_BUILD_COMMIT"))
}

/// The command of a build whose `--version` and `-V` say `commit` after
/// the version.
fn command_saying(commit: Option<&str>) -> clap::Command {
    let command = Cli::command().max_term_width(HELP_MAX_WIDTH);
    let Some(commit) = commit else {
        return command;
    };
    // clap takes a `&'static str` without its `string` feature; a
    // process makes a few commands at most.
    let version = format!("{} ({commit})", env!("CARGO_PKG_VERSION"));
    command.version(&*String::leak(version))
}

/// A viewer-only option (one that is not `global`, and FILE) given before
/// the subcommand is a usage error: it would otherwise be silently ignored.
fn refuse_viewer_options_before(matches: &clap::ArgMatches) -> Result<(), clap::Error> {
    let Some(subcommand) = matches.subcommand_name() else {
        return Ok(());
    };
    let mut command = cli_command();
    let given = command
        .get_arguments()
        .filter(|arg| !arg.is_global_set())
        .find(|arg| {
            matches.value_source(arg.get_id().as_str())
                == Some(clap::parser::ValueSource::CommandLine)
        })
        .map(|arg| {
            let flag = match arg.get_long() {
                Some(long) => format!("--{long}"),
                None => "FILE".to_owned(),
            };
            (flag, arg.get_id().as_str() == "session")
        });
    let Some((flag, is_session)) = given else {
        return Ok(());
    };
    let mut message = format!(
        "{flag} applies to the viewer only; it cannot come before the subcommand `{subcommand}`"
    );
    if is_session {
        message.push_str(
            "; to choose a session, put it after the subcommand, e.g. `pathlamp ctl --session x …`",
        );
    }
    Err(command.error(clap::error::ErrorKind::ArgumentConflict, message))
}

/// The hidden `--generate KIND`: `list`, or one generated file on
/// standard output; an unknown KIND is a usage error.
fn generate_file(kind: &str) -> ExitCode {
    let command = cli_command();
    let text = if kind == "list" {
        let mut list = generate::kinds(&command).join("\n").into_bytes();
        list.push(b'\n');
        Some(list)
    } else {
        generate::render(&command, kind)
    };
    let Some(text) = text else {
        say("pathlamp", &format!("unknown --generate kind `{kind}`"));
        return ExitCode::from(USAGE_ERROR as u8);
    };
    exit_code(io::stdout().write_all(&text).map(|()| 0))
}

/// What is left to do when it is dropped, however pathlamp comes to its own
/// end: ends the gits that still run, and lets a signal that came before
/// end the process. A signal that ends it ends the gits too ([`run`],
/// [`serve::run`], [`viewer::run`]).
struct AtTheEnd;

impl Drop for AtTheEnd {
    fn drop(&mut self) {
        end_listed();
        wait_for_an_end();
    }
}

/// The last work before a signal ends `run` or `serve`.
pub fn before_a_signal_ends_us() {
    #[cfg(debug_assertions)]
    debug_hooks::slow_end();
    end_listed();
}

fn main() -> ExitCode {
    let _at_the_end = AtTheEnd;
    lifecycle::caught_panics(|| pathlamp_markdown::is_parsing() || pathlamp_draw::is_drawing());
    // Before all that reads something: nothing is read for an option that
    // nobody gave.
    if let Err(message) = names::refuse_options(std::env::args_os().skip(1)) {
        return exit_code(usage_error(&message));
    }
    #[cfg(debug_assertions)]
    if let Some(code) = debug_hooks::run() {
        return code;
    }
    let parsed = cli_command().try_get_matches().and_then(|matches| {
        refuse_viewer_options_before(&matches)?;
        Cli::from_arg_matches(&matches)
    });
    let cli = match parsed {
        Ok(cli) => cli,
        Err(error) => {
            let text = sanitise(&error.render().to_string()).into_owned();
            let written = if error.use_stderr() {
                write_text(&mut io::stderr(), &text)
            } else {
                write_text(&mut io::stdout(), &text)
            };
            return exit_code(written.map(|()| error.exit_code()));
        }
    };
    if let Some((mode, command)) = cli.mode.as_ref().and_then(Mode::command)
        && let Err(message) = names::refuse_command(mode, command)
    {
        return exit_code(usage_error(&message));
    }
    let Cli {
        no_query,
        query_timeout,
        color,
        glyphs,
        background,
        config,
        profile,
        mut set,
        keys,
        mouse,
        line_numbers,
        chop,
        smart_case,
        raw_control,
        quit_if_one_screen,
        no_alternate_screen,
        acknowledgements,
        no_socket,
        session,
        generate,
        mode,
        file,
    } = cli;
    if let Some(kind) = generate {
        return generate_file(&kind);
    }
    if acknowledgements {
        return exit_code(print_acknowledgements().map(|()| 0));
    }
    set.extend(keys.map(KeysProfile::assignment));
    set.extend(mouse.map(MouseWhen::assignment));
    let letters = [
        (line_numbers, 'N'),
        (chop, 'S'),
        (smart_case, 'i'),
        (raw_control, 'R'),
        (quit_if_one_screen, 'F'),
        (no_alternate_screen, 'X'),
    ];
    set.extend(
        letters
            .into_iter()
            .filter(|(given, _)| *given)
            .filter_map(|(_, letter)| flag_assignment(letter)),
    );
    if let Some(config) = config {
        term_commands::set_config_flag(config);
    }
    term_commands::set_profile_flags(profile);
    term_commands::set_set_flags(set);
    let color = color.unwrap_or_default();
    term_commands::set_overrides(Overrides {
        color: color.depth_override(),
        glyphs,
        background,
        ..Overrides::default()
    });
    #[cfg(debug_assertions)]
    {
        debug_hooks::panic_on_a_thread();
        debug_hooks::panic_at("mode");
    }
    exit_code(match (mode, file) {
        (Some(Mode::Run(args)), _) => run(args),
        (Some(Mode::Caps), _) => caps(),
        (Some(Mode::Render(args)), _) => render_command(args, glyphs, color),
        (Some(Mode::Serve(args)), _) => serve::run(args.session, args.size.0),
        (Some(Mode::Ctl(args)), _) => ctl::run(args),
        (None, args) if args.is_empty() && io::stdin().is_terminal() => missing_file_help(),
        (None, args) => match opening::parse(&args, io::stdin().is_terminal()) {
            Ok(request) => view(
                request,
                viewer::Socket::new(no_socket, session),
                glyphs,
                color,
                (!no_query).then_some(Duration::from_millis(query_timeout)),
            ),
            Err(message) => usage_error(&message),
        },
    })
}

/// `pathlamp render FILE`.
fn render_command(args: RenderArgs, glyphs: Option<GlyphSet>, color: ColorMode) -> io::Result<i32> {
    let width = render::resolve_width(args.width.map(usize::from));
    let file = match args.file {
        Some(file) => file,
        None if io::stdin().is_terminal() => {
            return usage_error("a FILE is required");
        }
        None => opening::STDIN.to_owned(),
    };
    print_rendered(&file, width, requested_glyphs(glyphs), color)
}

/// `pathlamp FILE...`, with no subcommand: the viewer on a terminal, the
/// renderings one after the other anywhere else. Several files are the
/// viewer's first file with the list of them behind it; the place
/// argument is for the first. `query` is the deadline for the
/// terminal's replies, `None` for `--no-query`.
fn view(
    request: opening::Request,
    socket: viewer::Socket,
    glyphs: Option<GlyphSet>,
    color: ColorMode,
    query: Option<Duration>,
) -> io::Result<i32> {
    let list = file_list(&request.files);
    let mut openings = request.locate(&mut Session::new());
    if render::stdout_is_interactive() {
        let first = openings.swap_remove(0);
        if list.is_empty()
            && let Some(printed) = print_if_it_fits(&first.path, glyphs, color)
        {
            return printed;
        }
        return viewer::run(&first.path, first.target, &list, socket, query, color)
            .or_else(|error| refuse_unsupported_viewer(error, &first.path, &mut io::stderr()));
    }
    let mut status = 0;
    for opening in &openings {
        let printed = print_rendered(
            &opening.path,
            render::resolve_width(None),
            requested_glyphs(glyphs),
            color,
        )?;
        status = status.max(printed);
    }
    Ok(status)
}

/// The `(text, target)` entries of the list of `files`, empty for one
/// file or none: each name as written, and where it leads from any
/// directory.
fn file_list(files: &[String]) -> Vec<(String, String)> {
    if files.len() < 2 {
        return Vec::new();
    }
    files
        .iter()
        .map(|file| {
            let target = std::path::absolute(file)
                .map_or_else(|_| file.clone(), |path| path.to_string_lossy().into_owned());
            (file.clone(), target)
        })
        .collect()
}

/// `-F` (`term.quit_if_one_screen`): a file whose rendering at the
/// terminal's width is at most one line fewer than its rows is printed
/// on the main screen, as `pathlamp render` prints it, without entering
/// the terminal, so the shell prompt follows without scrolling the first
/// line away (the rule of `less -F`). `None` when the option is off,
/// when `path` is a directory, standard input or a pipe, which the viewer
/// reads and decides on, or when the rendering
/// does not fit or cannot be made: the viewer then runs and reports.
fn print_if_it_fits(
    path: &str,
    glyphs: Option<GlyphSet>,
    color: ColorMode,
) -> Option<io::Result<i32>> {
    if path == opening::STDIN
        || pathlamp_core::leads_to_pipe(path)
        || std::path::Path::new(path).is_dir()
    {
        return None;
    }
    let mut session = term_commands::session();
    let wanted = session
        .dispatch("config.get", json!({ "name": "term.quit_if_one_screen" }))
        .ok()?;
    if wanted != json!(true) {
        return None;
    }
    let size = pathlamp_platform::tty::size().ok()?;
    let width = usize::from(size.cols);
    let rendered = render::render_file(&mut session, path, width, requested_glyphs(glyphs)).ok()?;
    (rendered.lines.len() < usize::from(size.rows))
        .then(|| print_rendered(path, width, requested_glyphs(glyphs), color))
}

/// The glyphs of `--glyphs`; plain rendering draws `unicode` without it.
fn requested_glyphs(glyphs: Option<GlyphSet>) -> Glyphs {
    glyphs.map_or_else(Glyphs::default, render::layout_glyphs)
}

/// Renders `path` to stdout, in colour when `color` says so for this
/// output; a failure is the command's JSON error on stderr and exit
/// status 1, as for `pathlamp run`.
fn print_rendered(path: &str, width: usize, glyphs: Glyphs, color: ColorMode) -> io::Result<i32> {
    let mut caps = term_commands::detected().caps;
    let (depth, _sequences) = render::output_depth(color, caps.color);
    let mut session = term_commands::session();
    tell_left_out(&mut session);
    let rendered = match depth {
        None => render::render_file(&mut session, path, width, glyphs),
        Some(depth) => {
            caps.color = depth;
            render::render_file_styled(&mut session, path, width, glyphs, &caps)
        }
    };
    match rendered {
        Ok(rendered) => print_lines(path, &rendered).map(|()| 0),
        Err(error) => {
            write_text(&mut io::stderr(), &(encode(&error) + "\n"))?;
            Ok(1)
        }
    }
}

/// Writes what `path` was rendered to on stdout, and on stderr when that is
/// the text of a markdown file that the parser failed on.
fn print_lines(path: &str, rendered: &render::Rendered) -> io::Result<()> {
    let mut text = String::new();
    for line in &rendered.lines {
        text.push_str(line);
        text.push('\n');
    }
    write_text(&mut io::stdout(), &text)?;
    if rendered.parse_failed {
        let said = format!("{path}: {}", pathlamp_tui::PARSE_FAILED);
        say("pathlamp", &said);
    }
    Ok(())
}

fn exit_code(result: io::Result<i32>) -> ExitCode {
    // A closed stdout or stderr (`| head`) leaves nothing to report to,
    // and is a normal end for a reader that stopped early (P71).
    let code = match result {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(error) => {
            say("pathlamp", &error);
            1
        }
        Ok(code) => code,
    };
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}

/// Says `message` on stderr, as [`error_line`] writes it. Every message
/// that holds an argument, a path or an error goes through here or is
/// sanitised where it is written: `eprintln!` would write it raw.
fn say(speaker: &str, message: &impl std::fmt::Display) {
    // A failing write here has nowhere left to report to.
    let _ = write_text(&mut io::stderr(), &error_line(speaker, message));
}

/// The one sanitised line for `message`, behind who says it (`pathlamp`,
/// `pathlamp serve`).
fn error_line(speaker: &str, message: &impl std::fmt::Display) -> String {
    raw_line(&format!("{speaker}: {message}").replace(['\n', '\r'], " "))
}

/// Has `session` say on stderr which of a project's settings files are
/// left out: for a session without a screen of its own.
pub fn tell_left_out(session: &mut Session) {
    session.set_left_out_teller(|line| {
        say("pathlamp", &line);
    });
}

fn run(args: RunArgs) -> io::Result<i32> {
    // Its caller sees it ended by the signal itself, as without this. When no
    // thread can be started for it, the signals end it as ever.
    let signals = [Signal::Int, Signal::Quit, Signal::Term, Signal::Hup];
    let _ = before_an_end_by(&signals, before_a_signal_ends_us);
    if args.batch {
        if args.command.is_some() || args.json.is_some() || args.raw {
            return usage("--batch takes no command, parameters, --json or --raw");
        }
        return batch();
    }
    let Some(command) = args.command else {
        return usage("a command is required, or --batch");
    };
    let (method, params) = match request::parse(&command, args.json.as_deref(), &args.params) {
        Ok(parsed) => parsed,
        Err(message) => return usage(&message),
    };
    let mut session = term_commands::session();
    tell_left_out(&mut session);
    for issue in session.config_issues() {
        write_text(
            &mut io::stderr(),
            &format!("pathlamp: {}\n", sanitise(&issue.to_string())),
        )?;
    }
    match call(&mut session, &method, params, args.wait) {
        Ok(result) => {
            let text = match args.raw.then(|| raw_text(&result)).flatten() {
                Some(text) => text,
                None => encode(&result) + "\n",
            };
            write_text(&mut io::stdout(), &text)?;
            Ok(0)
        }
        Err(error) => {
            write_text(&mut io::stderr(), &(encode(&error) + "\n"))?;
            Ok(1)
        }
    }
}

/// Runs `method`; with `wait`, a job handle it returns is waited for
/// here, in the process, which has no loop to keep serving.
fn call(
    session: &mut Session,
    method: &str,
    params: Value,
    wait: bool,
) -> Result<Value, pathlamp_command::Error> {
    let result = session.dispatch(method, params)?;
    match handle_job(&result) {
        Some(job) if wait => {
            let job = job.to_owned();
            session.wait_job(&job, None)
        }
        _ => Ok(result),
    }
}

/// `pathlamp caps`: `term.caps`, one `field: value (source)` line each.
fn caps() -> io::Result<i32> {
    let result = term_commands::session()
        .dispatch("term.caps", Value::Null)
        .expect("term.caps takes no parameters and cannot fail");
    let mut text = String::new();
    if let (Some(caps), Some(sources)) = (result["caps"].as_object(), result["sources"].as_object())
    {
        for (field, value) in caps {
            let value = match value {
                Value::String(text) => text.clone(),
                other => other.to_string(),
            };
            let source = sources[field].as_str().unwrap_or("default");
            text.push_str(&format!("{field}: {value} ({source})\n"));
        }
    }
    write_text(&mut io::stdout(), &sanitise(&text))?;
    Ok(0)
}

/// A bare `pathlamp` with a terminal on standard input: the help, on
/// standard error, and the usage error status.
fn missing_file_help() -> io::Result<i32> {
    let help = cli_command().render_help().to_string();
    write_text(&mut io::stderr(), &sanitise(&help))?;
    Ok(USAGE_ERROR)
}

/// The one line `pathlamp FILE` prints on a console without a viewer.
fn no_viewer_message(file: &str) -> String {
    sanitise(&format!(
        "pathlamp: this console does not process the escape sequences the \
         interactive viewer needs; \
         use `pathlamp render {file}` or `pathlamp serve --headless`\n"
    ))
    .into_owned()
}

/// Where the viewer cannot start because the console does not process
/// escape sequences (the `Unsupported` error kind, which
/// `pathlamp_platform::tty::raw_mode` gives on such a Windows console,
/// left as it was), says so on `err` and ends with status 1; any other
/// error is the caller's to report.
fn refuse_unsupported_viewer(
    error: io::Error,
    file: &str,
    err: &mut impl Write,
) -> io::Result<i32> {
    if error.kind() != io::ErrorKind::Unsupported {
        return Err(error);
    }
    write_text(err, &no_viewer_message(file))?;
    Ok(1)
}

/// A usage error of the viewer, on stderr; status 2.
fn usage_error(message: &str) -> io::Result<i32> {
    let text = format!("pathlamp: {message}\nFor more information, try 'pathlamp --help'.\n");
    write_text(&mut io::stderr(), &sanitise(&text))?;
    Ok(USAGE_ERROR)
}

fn usage(message: &str) -> io::Result<i32> {
    usage_for("run", message)
}

/// A usage error of the subcommand `mode`, on stderr; status 2.
fn usage_for(mode: &str, message: &str) -> io::Result<i32> {
    let text = format!(
        "pathlamp {mode}: {message}\nFor more information, try 'pathlamp {mode} --help'.\n"
    );
    write_text(&mut io::stderr(), &sanitise(&text))?;
    Ok(USAGE_ERROR)
}

/// The `--raw` form of a result, or `None` when it is printed as JSON.
fn raw_text(result: &Value) -> Option<String> {
    let value = match result {
        Value::Object(fields) if fields.len() == 1 => fields.values().next()?,
        other => other,
    };
    match value {
        Value::String(text) => Some(raw_line(text)),
        Value::Array(items) => items
            .iter()
            .map(|item| item.as_str().map(raw_item))
            .collect(),
        _ => None,
    }
}

/// Sanitised text, ending in a newline unless it is empty or already
/// ends in one.
fn raw_line(text: &str) -> String {
    let mut line = sanitise(text).into_owned();
    if !line.is_empty() && !line.ends_with('\n') {
        line.push('\n');
    }
    line
}

/// One item of an array: sanitised text and exactly one newline, so an
/// empty item is an empty line.
fn raw_item(text: &str) -> String {
    let mut line = sanitise(text).into_owned();
    line.push('\n');
    line
}

fn batch() -> io::Result<i32> {
    let mut session = term_commands::session();
    tell_left_out(&mut session);
    session.set_stdin_holds_requests();
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        match read_bounded_line(&mut stdin, &mut line, MAX_REQUEST_LINE)? {
            Line::Eof => {
                session.take_last_reports();
                return Ok(0);
            }
            Line::TooLong => {
                writeln!(stdout, "{}", request_too_large_response())?;
                stdout.flush()?;
                continue;
            }
            Line::Complete => {}
        }
        if is_ending() {
            return Ok(0);
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if let Some(response) = handle_line_waiting(&mut session, &line) {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
}

/// What `--acknowledgements` prints: pathlamp's licence, the crates'
/// notices (generated into `acknowledgements.md` by `cargo xtask
/// third-party`), then the licences of the syntax definitions from
/// two-face's own listing.
fn print_acknowledgements() -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    write_text(&mut stdout, include_str!("../acknowledgements.md"))?;
    write_text(
        &mut stdout,
        &format!(
            "\n## Syntax definitions\n\n{}",
            pathlamp_highlight::syntax_acknowledgements()
        ),
    )
}

fn write_text(out: &mut impl Write, text: &str) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.flush()
}

/// Test hooks for the terminal lifecycle, in debug builds only and not
/// part of the command line clap knows, so never in `--help`:
///
/// * `--debug-hold` enters the terminal, shows one line, waits for `q`,
///   leaves and exits 0;
/// * `--debug-panic` enters the terminal and panics;
/// * `--debug-parse-panic THEN` enters the terminal and parses a text that
///   the markdown parser panics on, on the main thread and on another; if
///   THEN is `worker` a thread panics after that, and it leaves and exits
///   0; if it is `main` the main thread panics.
///
/// With `PATHLAMP_DEBUG_PARSER_PANICS_ON` set the program runs as ever, but
/// the markdown parser panics on each text that has its value in it; with
/// `PATHLAMP_DEBUG_FORMULA_PANICS_ON` so does what draws formulas. With
/// `PATHLAMP_DEBUG_SLOW_END` set, the last work before a signal ends `run`
/// or `serve` takes so many milliseconds longer.
///
/// `PATHLAMP_DEBUG_PANIC=PLACE:TEXT` forces a panic with TEXT outside the
/// viewer. PLACE is `start` (before the arguments are read), `mode` (before
/// the subcommand runs), `thread` (there, on a thread of its own, after
/// which the program goes on) or `serve` (the socket is bound).
///
/// `--no-query` may come with either. The viewer (tui milestone 1)
/// brings the real full-screen mode and may retire `--debug-hold`.
#[cfg(debug_assertions)]
mod debug_hooks {
    use std::process::ExitCode;

    use pathlamp_term::{lifecycle, mouse};
    use pathlamp_text::TextStore;

    /// Runs the hook the arguments name, or returns `None` when they
    /// name none.
    pub fn run() -> Option<ExitCode> {
        if let Ok(mark) = std::env::var("PATHLAMP_DEBUG_PARSER_PANICS_ON") {
            pathlamp_markdown::panic_on(&mark);
        }
        if let Ok(mark) = std::env::var("PATHLAMP_DEBUG_FORMULA_PANICS_ON") {
            pathlamp_draw::panic_on(&mark);
        }
        panic_at("start");
        // `args_os`: an argument that is not UTF-8 is clap's to report.
        let args: Vec<_> = std::env::args_os()
            .skip(1)
            .filter(|arg| arg != "--no-query")
            .collect();
        match args.as_slice() {
            [flag] if flag == "--debug-hold" => {
                allow_mouse();
                Some(hold())
            }
            [flag] if flag == "--debug-panic" => {
                allow_mouse();
                // Once entered, the panic hook restores the terminal.
                if let Err(error) = lifecycle::enter() {
                    crate::say("pathlamp", &error);
                    return Some(ExitCode::FAILURE);
                }
                panic!("forced by --debug-panic");
            }
            [flag, then] if flag == "--debug-parse-panic" => {
                Some(parse_panic(then.to_str().unwrap_or_default()))
            }
            _ => None,
        }
    }

    /// Panics if `PATHLAMP_DEBUG_PANIC` names `place`.
    pub fn panic_at(place: &str) {
        if let Some(text) = forced_at(place) {
            panic!("{text}");
        }
    }

    /// The same on a thread of its own, for the place `thread`.
    pub fn panic_on_a_thread() {
        if let Some(text) = forced_at("thread") {
            let _ = std::thread::spawn(move || panic!("{text}")).join();
        }
    }

    fn forced_at(place: &str) -> Option<String> {
        let told = std::env::var("PATHLAMP_DEBUG_PANIC").ok()?;
        let text = told.strip_prefix(place)?.strip_prefix(':')?;
        Some(text.to_owned())
    }

    /// Waits as long as `PATHLAMP_DEBUG_SLOW_END` says.
    pub fn slow_end() {
        let slow = std::env::var("PATHLAMP_DEBUG_SLOW_END").ok();
        if let Some(slow) = slow.and_then(|slow| slow.parse().ok()) {
            std::thread::sleep(std::time::Duration::from_millis(slow));
        }
    }

    /// A panic of the parser, then a real one of the thread `then`.
    fn parse_panic(then: &str) -> ExitCode {
        const MARK: &str = "a mark of --debug-parse-panic";
        allow_mouse();
        pathlamp_markdown::panic_on(MARK);
        if let Err(error) = lifecycle::enter() {
            crate::say("pathlamp", &error);
            return ExitCode::FAILURE;
        }
        let parse = || pathlamp_markdown::parse("a.md", TextStore::from_bytes(MARK.as_bytes()));
        parse();
        let _ = std::thread::spawn(parse).join();
        match then {
            "worker" => {
                let worker = std::thread::spawn(|| panic!("a worker panics for real"));
                let _ = worker.join();
            }
            _ => panic!("the main thread panics for real"),
        }
        match lifecycle::leave() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::FAILURE,
        }
    }

    /// The mouse as the viewer uses it by default: on where `TERM`
    /// supports it.
    fn allow_mouse() {
        mouse::allow(crate::term_commands::detected().caps.mouse);
    }

    fn hold() -> ExitCode {
        let held =
            lifecycle::enter().and_then(|()| lifecycle::hold("pathlamp: holding, q to quit", 'q'));
        let left = lifecycle::leave();
        match held.and(left) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                crate::say("pathlamp", &error);
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pathlamp_command::{CommandSpec, Error, Layer, RegisterError, Registry, Stability};
    use serde_json::json;

    #[derive(serde::Deserialize, schemars::JsonSchema)]
    struct NoParams {}

    #[test]
    fn an_error_line_is_one_sanitised_line_with_the_prefix() {
        let error = io::Error::other("cannot read a\u{1b}[31mb\nc");
        let line = error_line("pathlamp", &error);
        assert!(line.starts_with("pathlamp: cannot read a"), "{line:?}");
        assert!(line.ends_with('\n'));
        assert_eq!(line.matches('\n').count(), 1, "{line:?}");
        assert!(!line.contains('\u{1b}'), "{line:?}");
        let served = error_line("pathlamp serve", &error);
        assert!(served.starts_with("pathlamp serve: cannot "), "{served:?}");
    }

    /// The help of the top level and of every subcommand, rendered at
    /// a set width, has no line longer than that width.
    #[test]
    fn help_lines_fit_the_terminal_width() {
        const WIDTH: usize = 80;
        let top = cli_command().term_width(WIDTH);
        let mut helps = vec![top.clone().render_long_help().to_string()];
        for sub in top.get_subcommands() {
            let mut sub = sub.clone().term_width(WIDTH);
            helps.push(sub.render_long_help().to_string());
        }
        for line in helps.iter().flat_map(|help| help.lines()) {
            assert!(
                line.chars().count() <= WIDTH,
                "{} columns: {line:?}",
                line.chars().count()
            );
        }
    }

    /// `test.job`: a test-only job (never shipped, P19) whose worker
    /// returns `{"worked": true}`.
    fn test_job(registry: &mut Registry) -> Result<(), RegisterError> {
        pathlamp_core::jobs::register(
            registry,
            CommandSpec::new("test.job", Layer::Primitive, Stability::Internal, "Works."),
            |_: NoParams| {
                Ok::<_, Error>(|_: &pathlamp_core::jobs::Worker| Ok(json!({"worked": true})))
            },
        )
    }

    #[test]
    fn the_refusal_is_one_line_naming_the_render_of_the_file_and_the_headless_server() {
        let message = no_viewer_message("docs/a b.md");
        assert_eq!(message.lines().count(), 1, "{message:?}");
        assert!(message.ends_with('\n'), "{message:?}");
        assert!(message.starts_with("pathlamp: "), "{message:?}");
        assert!(message.contains("pathlamp render docs/a b.md"), "{message}");
        assert!(message.contains("pathlamp serve --headless"), "{message}");
    }

    #[test]
    fn an_unsupported_viewer_is_refused_on_stderr_with_status_1() {
        let mut err = Vec::new();
        let status = refuse_unsupported_viewer(
            io::Error::from(io::ErrorKind::Unsupported),
            "README.md",
            &mut err,
        );
        assert_eq!(status.unwrap(), 1);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            no_viewer_message("README.md")
        );
    }

    #[test]
    fn any_other_viewer_error_is_left_to_the_caller_and_nothing_is_written() {
        let mut err = Vec::new();
        let status = refuse_unsupported_viewer(
            io::Error::from(io::ErrorKind::PermissionDenied),
            "README.md",
            &mut err,
        );
        assert_eq!(status.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert!(err.is_empty());
    }

    #[test]
    fn the_refusal_cannot_carry_an_escape_sequence_from_the_file_name() {
        let message = no_viewer_message("a\x1b[31mb.md");
        assert!(!message.contains('\x1b'), "{message:?}");
    }

    #[test]
    fn run_wait_waits_in_process_for_a_job_and_returns_its_result() {
        let mut session = Session::with_extensions(&[test_job]);
        let handle = call(&mut session, "test.job", json!({}), false).unwrap();
        assert_eq!(handle, json!({"job": "j1", "state": "running"}));
        let result = call(&mut session, "test.job", json!({}), true).unwrap();
        assert_eq!(result, json!({"worked": true}));
        let ping = call(&mut session, "rpc.ping", json!({}), true).unwrap();
        assert_eq!(ping, json!({}));
    }

    #[test]
    fn no_query_is_a_global_flag_accepted_before_and_after_the_mode() {
        for argv in [
            ["pathlamp", "--no-query", "run", "doc.lines"],
            ["pathlamp", "run", "--no-query", "doc.lines"],
        ] {
            let cli = Cli::try_parse_from(argv).unwrap();
            assert!(cli.no_query, "{argv:?}");
        }
        assert!(
            !Cli::try_parse_from(["pathlamp", "run", "doc.lines"])
                .unwrap()
                .no_query
        );
    }

    #[test]
    fn raw_text_keeps_every_item_of_an_array_as_a_line() {
        assert_eq!(
            raw_text(&json!(["a", "", "b"])).as_deref(),
            Some("a\n\nb\n")
        );
        assert_eq!(raw_text(&json!("a")).as_deref(), Some("a\n"));
        assert_eq!(raw_text(&json!("a\n")).as_deref(), Some("a\n"));
        assert_eq!(raw_text(&json!("")).as_deref(), Some(""));
    }

    proptest::proptest! {
        #[test]
        fn raw_text_of_an_array_has_one_line_per_item(
            items in proptest::collection::vec("[^\n]{0,12}", 0..8)
        ) {
            let text = raw_text(&json!(items)).unwrap();
            let lines: Vec<&str> = text.lines().collect();
            let expected: Vec<String> =
                items.iter().map(|item| sanitise(item).into_owned()).collect();
            proptest::prop_assert_eq!(lines, expected);
        }
    }
}

#[cfg(test)]
mod version_commit_tests {
    use super::*;
    use clap::error::ErrorKind;

    const COMMIT: &str = "3f2a91c";

    /// What `pathlamp FLAG` prints for a build that says `commit`.
    fn printed(commit: Option<&str>, flag: &str) -> (ErrorKind, String) {
        let error = command_saying(commit)
            .try_get_matches_from(["pathlamp", flag])
            .unwrap_err();
        (error.kind(), error.render().to_string())
    }

    #[test]
    fn the_version_flags_say_the_commit_after_the_version() {
        let expected = format!("pathlamp {} ({COMMIT})\n", env!("CARGO_PKG_VERSION"));
        for flag in ["--version", "-V"] {
            assert_eq!(
                printed(Some(COMMIT), flag),
                (ErrorKind::DisplayVersion, expected.clone()),
                "{flag}"
            );
        }
    }

    #[test]
    fn the_version_flags_say_the_version_alone_without_a_commit() {
        let expected = format!("pathlamp {}\n", env!("CARGO_PKG_VERSION"));
        for flag in ["--version", "-V"] {
            assert_eq!(
                printed(None, flag),
                (ErrorKind::DisplayVersion, expected.clone()),
                "{flag}"
            );
        }
    }

    #[test]
    fn the_help_the_pages_and_the_completions_never_say_the_commit() {
        // Else the rest would hold for a command that ignores the commit.
        let version = printed(Some(COMMIT), "--version").1;
        assert!(version.contains(COMMIT), "{version}");

        for flag in ["--help", "-h"] {
            assert_eq!(printed(Some(COMMIT), flag), printed(None, flag), "{flag}");
        }
        let (with, without) = (command_saying(Some(COMMIT)), command_saying(None));
        assert_eq!(generate::kinds(&with), generate::kinds(&without));
        for kind in generate::kinds(&without) {
            let text = |command| String::from_utf8(generate::render(command, &kind).unwrap());
            assert_eq!(text(&with), text(&without), "{kind}");
        }
    }
}
