//! The native clipboard: which program, where on `PATH`, and that it
//! outlives the copy.

use codeless_platform::clipboard::{Backend, Os, Signals, candidates, choose_backend};

fn signals(os: Os, display: bool, wayland: bool) -> Signals {
    Signals {
        os,
        ssh_connection: None,
        ssh_tty: None,
        display: display.then(|| ":0".to_owned()),
        wayland_display: wayland.then(|| "wayland-0".to_owned()),
        zellij: None,
        tmux: None,
        sty: None,
    }
}

const WL: Backend = Backend {
    program: "wl-copy",
    args: &[],
};
const XCLIP: Backend = Backend {
    program: "xclip",
    args: &["-selection", "clipboard"],
};
const XSEL: Backend = Backend {
    program: "xsel",
    args: &["--clipboard", "--input"],
};
const PBCOPY: Backend = Backend {
    program: "pbcopy",
    args: &[],
};
const CLIP: Backend = Backend {
    program: "clip.exe",
    args: &[],
};

fn choose(s: &Signals, present: &[&str]) -> Option<Backend> {
    choose_backend(s, &|program| present.contains(&program))
}

#[test]
fn wayland_prefers_wl_copy_over_the_x11_tools() {
    let s = signals(Os::Unix, true, true);
    assert_eq!(choose(&s, &["xclip", "xsel", "wl-copy"]), Some(WL));
    let s = signals(Os::Unix, false, true);
    assert_eq!(choose(&s, &["xclip", "wl-copy"]), Some(WL));
}

#[test]
fn x11_prefers_xclip_then_xsel_with_the_clipboard_selection() {
    let s = signals(Os::Unix, true, false);
    assert_eq!(choose(&s, &["xsel", "xclip"]), Some(XCLIP));
    assert_eq!(choose(&s, &["xsel"]), Some(XSEL));
    // wl-copy is for Wayland sessions only.
    assert_eq!(choose(&s, &["wl-copy"]), None);
}

#[test]
fn xwayland_falls_back_to_the_x11_tools_when_wl_copy_is_missing() {
    let s = signals(Os::Unix, true, true);
    assert_eq!(choose(&s, &["xclip"]), Some(XCLIP));
    assert_eq!(choose(&s, &["xsel"]), Some(XSEL));
}

#[test]
fn a_unix_without_a_display_has_only_the_wsl_program() {
    let s = signals(Os::Unix, false, false);
    assert_eq!(choose(&s, &["xclip", "xsel", "wl-copy"]), None);
    assert_eq!(choose(&s, &["clip.exe"]), Some(CLIP));
}

#[test]
fn wsl_uses_clip_exe_only_after_the_display_tools() {
    let s = signals(Os::Unix, true, false);
    assert_eq!(choose(&s, &["clip.exe", "xclip"]), Some(XCLIP));
    assert_eq!(choose(&s, &["clip.exe"]), Some(CLIP));
}

#[test]
fn macos_and_windows_use_their_own_program_with_no_display() {
    for (display, wayland) in [(false, false), (true, false), (true, true)] {
        let mac = signals(Os::MacOs, display, wayland);
        assert_eq!(choose(&mac, &["pbcopy", "xclip", "wl-copy"]), Some(PBCOPY));
        assert_eq!(choose(&mac, &["xclip", "clip.exe"]), None);
        let win = signals(Os::Windows, display, wayland);
        assert_eq!(choose(&win, &["clip.exe", "xclip", "pbcopy"]), Some(CLIP));
        assert_eq!(choose(&win, &["pbcopy", "xclip"]), None);
    }
}

#[test]
fn nothing_present_chooses_nothing() {
    for os in [Os::Unix, Os::MacOs, Os::Windows] {
        assert_eq!(choose(&signals(os, true, true), &[]), None);
    }
}

#[test]
fn candidates_list_what_is_looked_for_in_order() {
    let names =
        |s: &Signals| -> Vec<&'static str> { candidates(s).iter().map(|b| b.program).collect() };
    assert_eq!(
        names(&signals(Os::Unix, true, true)),
        ["wl-copy", "xclip", "xsel", "clip.exe"]
    );
    assert_eq!(
        names(&signals(Os::Unix, true, false)),
        ["xclip", "xsel", "clip.exe"]
    );
    assert_eq!(
        names(&signals(Os::Unix, false, true)),
        ["wl-copy", "clip.exe"]
    );
    assert_eq!(names(&signals(Os::MacOs, false, false)), ["pbcopy"]);
    assert_eq!(names(&signals(Os::Windows, false, false)), ["clip.exe"]);
}

#[test]
fn the_os_is_an_input_not_a_cfg() {
    // Same environment, different platform, different answer.
    let present = ["pbcopy", "clip.exe"];
    assert_eq!(
        choose(&signals(Os::MacOs, false, false), &present),
        Some(PBCOPY)
    );
    assert_eq!(
        choose(&signals(Os::Windows, false, false), &present),
        Some(CLIP)
    );
}

#[cfg(unix)]
mod on_unix {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    use codeless_platform::clipboard::{NativeError, copy_native, find_on_path, spawn};

    use std::ffi::OsStr;

    use super::*;

    /// Writing a script while another test forks leaves it busy (text file
    /// busy): a test holds its directory, and so the lock, throughout.
    static SERIAL: Mutex<()> = Mutex::new(());

    struct Dir(PathBuf, #[allow(dead_code)] MutexGuard<'static, ()>);

    impl Dir {
        fn new(name: &str) -> Dir {
            let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
            let dir = std::env::temp_dir().join(format!("cl-nat-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Dir(dir, guard)
        }

        fn file(&self, name: &str, mode: u32, body: &str) -> PathBuf {
            let path = self.0.join(name);
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            path
        }

        fn script(&self, name: &str, body: &str) -> PathBuf {
            self.file(name, 0o755, &format!("#!/bin/sh\n{body}\n"))
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn wait_for(path: &Path, want: &str) {
        let give_up = Instant::now() + Duration::from_secs(10);
        while fs::read_to_string(path).ok().as_deref() != Some(want) {
            assert!(
                Instant::now() < give_up,
                "{} never held {want:?}",
                path.display()
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn alive(pid: &str) -> bool {
        std::process::Command::new("/bin/sh")
            .args(["-c", &format!("kill -0 {pid}")])
            .stderr(std::process::Stdio::null())
            .status()
            .unwrap()
            .success()
    }

    #[test]
    fn find_on_path_finds_an_executable_file_in_order() {
        let root = Dir::new("find");
        let (a, b) = (root.0.join("a"), root.0.join("b"));
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        let in_b = root.script("b/tool", "exit 0");
        let path = std::env::join_paths([&a, &b]).unwrap();
        assert_eq!(find_on_path("tool", &path), Some(in_b));
        let in_a = root.script("a/tool", "exit 0");
        assert_eq!(find_on_path("tool", &path), Some(in_a));
        assert_eq!(find_on_path("other", &path), None);
    }

    #[test]
    fn find_on_path_skips_files_that_are_not_executable_and_directories() {
        let dir = Dir::new("find-mode");
        dir.file("plain", 0o644, "x");
        fs::create_dir(dir.0.join("sub")).unwrap();
        let path = std::env::join_paths([&dir.0]).unwrap();
        assert_eq!(find_on_path("plain", &path), None);
        assert_eq!(find_on_path("sub", &path), None);
    }

    #[test]
    fn find_on_path_takes_a_program_name_not_a_path() {
        let dir = Dir::new("find-name");
        fs::create_dir_all(dir.0.join("sub")).unwrap();
        dir.script("sub/tool", "exit 0");
        let path = std::env::join_paths([&dir.0]).unwrap();
        assert_eq!(find_on_path("sub/tool", &path), None);
        assert_eq!(find_on_path("sub\\tool", &path), None);
        assert_eq!(find_on_path("", &path), None);
    }

    #[test]
    fn find_on_path_skips_relative_and_empty_entries() {
        let dir = Dir::new("find-rel");
        dir.script("tool", "exit 0");
        let relative = Path::new("rel-dir-for-test");
        for path in [
            // An empty entry means the current directory in a shell.
            OsStr::new("").to_owned(),
            OsStr::new(":").to_owned(),
            relative.as_os_str().to_owned(),
            OsStr::new(".").to_owned(),
        ] {
            assert_eq!(find_on_path("tool", &path), None, "{path:?}");
        }
        // Even when the relative entry really holds the program.
        let cwd = std::env::current_dir().unwrap();
        let rel_to_cwd = pathdiff(&dir.0, &cwd);
        if let Some(rel) = rel_to_cwd {
            assert_eq!(find_on_path("tool", rel.as_os_str()), None);
        }
        // The absolute entry after the bad ones still works.
        let mixed = std::env::join_paths([Path::new(""), Path::new("."), &dir.0]).unwrap();
        assert_eq!(find_on_path("tool", &mixed), Some(dir.0.join("tool")));
    }

    /// `to` relative to `from`, for plain absolute paths.
    fn pathdiff(to: &Path, from: &Path) -> Option<PathBuf> {
        let mut out = PathBuf::new();
        for _ in from.components().skip(1) {
            out.push("..");
        }
        out.push(to.strip_prefix("/").ok()?);
        Some(out)
    }

    #[test]
    fn find_on_path_refuses_a_program_name_with_a_separator() {
        let dir = Dir::new("find-sep");
        dir.script("tool", "exit 0");
        let path = std::env::join_paths([&dir.0]).unwrap();
        assert_eq!(find_on_path("../tool", &path), None);
        assert_eq!(find_on_path("", &path), None);
    }

    fn fake_path(dir: &Dir) -> std::ffi::OsString {
        std::env::join_paths([&dir.0]).unwrap()
    }

    #[test]
    fn copy_native_runs_the_found_backend_with_its_arguments_and_the_text_on_stdin() {
        let dir = Dir::new("copy");
        let out = dir.0.join("out");
        let args = dir.0.join("args");
        dir.script(
            "xclip",
            &format!(
                "printf '%s|' \"$@\" > '{a}'; /bin/cat > '{o}.tmp'; /bin/mv '{o}.tmp' '{o}'",
                a = args.display(),
                o = out.display()
            ),
        );
        let s = signals(Os::Unix, true, false);
        let text = "it's \"x\" $(touch pwned)\nline two\u{e9}";
        let used = copy_native(&s, &fake_path(&dir), text, &[]).unwrap();
        assert_eq!(used, XCLIP);
        wait_for(&out, text);
        wait_for(&args, "-selection|clipboard|");
    }

    #[test]
    fn copy_native_with_nothing_found_names_what_it_looked_for() {
        let dir = Dir::new("none");
        let s = signals(Os::Unix, true, true);
        match copy_native(&s, &fake_path(&dir), "x", &[]) {
            Err(NativeError::Missing { looked_for }) => {
                assert_eq!(looked_for, ["wl-copy", "xclip", "xsel", "clip.exe"]);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_backend_that_cannot_be_started_is_a_spawn_error() {
        let dir = Dir::new("nospawn");
        // Executable bit set, but the interpreter is missing.
        dir.file("xclip", 0o755, "#!/no/such/interpreter\n");
        let s = signals(Os::Unix, true, false);
        assert!(matches!(
            copy_native(&s, &fake_path(&dir), "x", &[]),
            Err(NativeError::Spawn(_))
        ));
    }

    /// A program that records its pid, reads stdin, and then lives on as
    /// a clipboard owner does.
    fn owner(dir: &Dir) -> (PathBuf, PathBuf) {
        let pid = dir.0.join("pid");
        let script = dir.script(
            "owner",
            &format!(
                "echo $$ > '{p}.tmp'; /bin/mv '{p}.tmp' '{p}'; /bin/cat > /dev/null; exec /bin/sleep 20",
                p = pid.display()
            ),
        );
        (script, pid)
    }

    fn read_pid(path: &Path) -> String {
        let give_up = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok(text) = fs::read_to_string(path) {
                return text.trim().to_owned();
            }
            assert!(Instant::now() < give_up, "no pid");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn the_environment_given_reaches_the_backend_set_and_removed() {
        let dir = Dir::new("env");
        let out = dir.0.join("out");
        dir.script(
            "xclip",
            &format!(
                "/bin/cat > /dev/null; printf '%s|%s' \"${{CL_NAT_SET-unset}}\" \"${{HOME-unset}}\" > '{o}.tmp'; /bin/mv '{o}.tmp' '{o}'",
                o = out.display()
            ),
        );
        let s = signals(Os::Unix, true, false);
        let env = [
            (
                std::ffi::OsString::from("CL_NAT_SET"),
                Some(std::ffi::OsString::from("a b")),
            ),
            (std::ffi::OsString::from("HOME"), None),
        ];
        copy_native(&s, &fake_path(&dir), "x", &env).unwrap();
        wait_for(&out, "a b|unset");
    }

    #[test]
    fn a_leak_guard_kills_a_program_that_outlives_it() {
        let dir = Dir::new("guard");
        let (script, pidfile) = owner(&dir);
        spawn(&script, &[], "x", Some(Duration::from_millis(1500)), &[]).unwrap();
        let pid = read_pid(&pidfile);
        let give_up = Instant::now() + Duration::from_secs(5);
        while alive(&pid) {
            assert!(Instant::now() < give_up, "the guard never killed it");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    #[test]
    fn without_a_guard_the_program_keeps_running_after_the_copy() {
        let dir = Dir::new("noguard");
        let (script, pidfile) = owner(&dir);
        spawn(&script, &[], "x", None, &[]).unwrap();
        let pid = read_pid(&pidfile);
        std::thread::sleep(Duration::from_millis(800));
        let still = alive(&pid);
        let _ = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("kill {pid}")])
            .status();
        assert!(still, "the clipboard owner was killed");
    }

    #[test]
    fn copy_native_never_kills_the_clipboard_owner() {
        let dir = Dir::new("owner");
        let (script, pidfile) = owner(&dir);
        fs::rename(&script, dir.0.join("xclip")).unwrap();
        let s = signals(Os::Unix, true, false);
        let start = Instant::now();
        copy_native(&s, &fake_path(&dir), "x", &[]).unwrap();
        assert!(start.elapsed() < Duration::from_secs(2), "copy waited");
        let pid = read_pid(&pidfile);
        std::thread::sleep(Duration::from_millis(800));
        let still = alive(&pid);
        let _ = std::process::Command::new("/bin/sh")
            .args(["-c", &format!("kill {pid}")])
            .status();
        assert!(still, "the clipboard owner was killed");
    }
}
