//! A headless session with only `ctl` clients: nobody paints colour
//! or highlights, and `doc.outline` of an opened source file still
//! ends complete. The real binary, in a private home and runtime
//! directory.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use codeless_platform::ipc::Stream;
use serde_json::Value;

const DEADLINE: Duration = Duration::from_secs(30);

/// A private home and runtime directory, removed on drop.
struct Home(PathBuf);

impl Home {
    fn new() -> Home {
        let dir = std::env::temp_dir().join(format!("cl-owc-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        Home(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("codeless").join("t1.sock")
    }

    fn codeless(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_codeless"));
        command
            .args(args)
            .env("HOME", &self.0)
            .env("XDG_RUNTIME_DIR", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("XDG_DATA_HOME", self.0.join("data"))
            .env("XDG_STATE_HOME", self.0.join("state"))
            .env("XDG_CACHE_HOME", self.0.join("cache"))
            .env("TERM", "xterm")
            .env("NO_COLOR", "1")
            .env_remove("CODELESS")
            .env_remove("CODELESS_SOCKET")
            .env_remove("CODELESS_CONFIG")
            .current_dir(&self.0);
        command
    }

    /// `codeless ctl --session t1 ARGS`: its result.
    fn ctl(&self, args: &[&str]) -> Value {
        let mut command = self.codeless(&["ctl", "--session", "t1"]);
        let output = command.args(args).output().unwrap();
        assert_eq!(
            output.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A running `serve --headless`, killed on drop.
struct Server(Child);

impl Server {
    fn start(home: &Home) -> Server {
        let child = home
            .codeless(&["serve", "--headless", "--session", "t1", "--size", "100x30"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let mut server = Server(child);
        let socket = home.socket();
        let give_up = Instant::now() + DEADLINE;
        while Stream::connect(Path::new(&socket)).is_err() {
            assert!(server.0.try_wait().unwrap().is_none(), "exited early");
            assert!(Instant::now() < give_up, "the socket never came up");
            std::thread::sleep(Duration::from_millis(10));
        }
        server
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
#[cfg_attr(
    feature = "tree-sitter",
    ignore = "the scope tier's results for Rust, which tree-sitter reads with its grammar"
)]
fn ctl_doc_outline_of_an_opened_rust_file_ends_complete_with_its_definitions() {
    let path = fs::canonicalize(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/code/symbols.rs"
    ))
    .unwrap();
    let path = path.to_str().unwrap();
    let home = Home::new();
    let _server = Server::start(&home);
    home.ctl(&["doc.open", &format!("path={path}")]);

    let give_up = Instant::now() + DEADLINE;
    let outline = loop {
        let outline = home.ctl(&["doc.outline"]);
        if outline["complete"] == true {
            break outline;
        }
        assert!(
            Instant::now() < give_up,
            "doc.outline never completed: {outline}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(outline["headings"].as_array().unwrap().len(), 12);
}
