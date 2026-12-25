# Print an optspec for argparse to handle cmd's options that are independent of any subcommand.
function __fish_pathlamp_global_optspecs
    string join \n no-query query-timeout= color= glyphs= background= config= profile= set= keys= mouse= N S i R F X acknowledgements no-socket session= generate= h/help V/version
end

function __fish_pathlamp_needs_command
    # Figure out if the current invocation already has a command.
    set -l cmd (commandline -opc)
    set -e cmd[1]
    argparse -s (__fish_pathlamp_global_optspecs) -- $cmd 2>/dev/null
    or return
    if set -q argv[1]
        # Also print the command, so this can be used to figure out what it is.
        echo $argv[1]
        return 1
    end
    return 0
end

function __fish_pathlamp_using_subcommand
    set -l cmd (__fish_pathlamp_needs_command)
    test -z "$cmd"
    and return 1
    contains -- $cmd[1] $argv
end

complete -c pathlamp -n "__fish_pathlamp_needs_command" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l session -d 'Name this viewer\'s own session (default: the project folder\'s name, NAME-2 when it is taken; `session.rename` changes it). To choose the session a `ctl` command talks to, use `ctl --session NAME`' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l generate -d '`list`, or the kind of one manual page or completion script to print; used by `cargo xtask docs`, not part of the interface' -r
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l acknowledgements -d 'Print the licences of everything pathlamp bundles, and exit'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -l no-socket -d 'Open no control socket'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -s V -l version -d 'Print version'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "run" -d 'Run one command (or one --batch) in a fresh core, with no server, and exit'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "caps" -d 'Show what the terminal can do and where each value came from: `pathlamp run term.caps`, printed one field per line'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "render" -d 'Print a file laid out as text, in colour only when `--color` says so; no terminal UI'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "serve" -d 'Run a session with no terminal attached, controlled through its socket'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "ctl" -d 'Run one command in a running session, through its socket, and exit'
complete -c pathlamp -n "__fish_pathlamp_needs_command" -a "help" -d 'Print this message or the help of the given subcommand(s)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l json -d 'The whole parameter object, instead of KEY=VALUE pairs' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l raw -d 'Print a string result unquoted, an array of strings one per line'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l batch -d 'Read JSON-RPC 2.0 requests from stdin, one per line, and print one response per line'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l wait -d 'When the result is a job handle, wait for the job and print its result instead'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand run" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand caps" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l width -d 'Columns to lay out for' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand render" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l session -d 'The session\'s name, which names its socket (`<runtime dir>/pathlamp/NAME.sock`). Default: the name of the project folder of the working directory, NAME-2 when it is taken' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l size -d 'The virtual client\'s size in cells, as WIDTHxHEIGHT' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l headless -d 'Serve without a terminal: the session\'s client is virtual'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand serve" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l socket -d 'The session\'s socket' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l session -d 'The session\'s name, as given to `serve --session`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l json -d 'The whole parameter object, instead of KEY=VALUE pairs' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l query-timeout -d 'How long to wait for the terminal\'s replies to queries, in milliseconds; what has not replied by then keeps the value the environment gave it' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l color -d 'auto, always, never, or a depth: none, 16, 256, rgb' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l glyphs -d 'Use this glyph set whatever the locale and TERM say; `render` and a viewer that is not on a terminal draw `unicode` unless it is given' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l background -d 'Use the light or the dark theme, whatever the terminal says' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l config -d 'Read configuration from PATH instead of the default location (`$PATHLAMP_CONFIG`, else `$XDG_CONFIG_HOME/pathlamp/config.toml`, else `~/.config/pathlamp/config.toml`, on Windows `%APPDATA%\\pathlamp\\config.toml`)' -r -F
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l profile -d 'Layer the configuration profile NAME (`profiles/NAME.toml` in the configuration directory) over the base file; repeat to layer several, later winning. Replaces the `profile` setting. This is not a key profile: for the key bindings use `--keys`' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l set -d 'Set the option NAME to VALUE, over the file and `$PATHLAMP` layers; VALUE is JSON, or a plain string when it is not. Repeat for several' -r
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l keys -d 'The key profile: vi, emacs or less (`keys.profile`)' -r -f -a "vi\t''
emacs\t''
less\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l mouse -d 'Mouse reporting in the viewer: auto or never (`term.mouse`)' -r -f -a "auto\t''
never\t''"
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l raw -d 'Print a string result unquoted, an array of strings one per line'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l batch -d 'Read JSON-RPC 2.0 requests from stdin, one per line, and print one response per line'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l stream -d 'Stay connected after the response, printing what the session sends'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l wait -d 'When the result is a job handle, wait for the job and print its result instead'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -l no-query -d 'Do not query the terminal; rely on the environment and overrides'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s N -d 'Line numbers (`view.line_numbers`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s S -d 'Chop long lines instead of wrapping them (`view.wrap`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s i -d 'Smart-case search (`search.case`); not in effect yet'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s R -d 'Accepted for `less`, no change (`view.raw_control`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s F -d 'Quit if one screen (`term.quit_if_one_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s X -d 'No alternate screen, the last screen stays (`term.alternate_screen`)'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand ctl" -s h -l help -d 'Print help'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "run" -d 'Run one command (or one --batch) in a fresh core, with no server, and exit'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "caps" -d 'Show what the terminal can do and where each value came from: `pathlamp run term.caps`, printed one field per line'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "render" -d 'Print a file laid out as text, in colour only when `--color` says so; no terminal UI'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "serve" -d 'Run a session with no terminal attached, controlled through its socket'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "ctl" -d 'Run one command in a running session, through its socket, and exit'
complete -c pathlamp -n "__fish_pathlamp_using_subcommand help; and not __fish_seen_subcommand_from run caps render serve ctl help" -f -a "help" -d 'Print this message or the help of the given subcommand(s)'
