//! What the event-forwarder tests share: the process's thread count, a
//! server whose sink answers every line at once, and a client that can
//! end its connection completely.
//!
//! Each of those tests is the only test of its binary: a test running
//! beside it in the same process would change the thread count.

use std::io::{BufRead, BufReader, Write};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use pathlamp_command::Bus;
use pathlamp_platform::host;
use pathlamp_platform::ipc::Stream;
use pathlamp_rpc::Server;
use serde_json::{Value, json};

/// The process's thread count, or `None`, saying why, where the system
/// cannot count threads; the test then has nothing to measure.
pub fn thread_count_or_skip() -> Option<usize> {
    let count = host::thread_count();
    if count.is_none() {
        println!("skipped: this system does not count a process's threads");
    }
    count
}

/// The thread count once it is `expected`, or the last count read when
/// it is not within a few seconds: a joined thread can stay listed for
/// a moment after the join returns.
pub fn settled_count(expected: usize) -> usize {
    let give_up = Instant::now() + Duration::from_secs(5);
    loop {
        let count = host::thread_count().expect("counted before");
        if count == expected || Instant::now() >= give_up {
            return count;
        }
        thread::yield_now();
    }
}

/// A server with events on its own bus. Its sink answers every line on
/// the connection's thread with an empty result, so the server starts
/// no thread beyond its own.
pub struct Served {
    pub server: Server,
    /// Held as the session holds its registry's bus: past the server's
    /// shutdown. A bus dropped with the server would close every
    /// subscription and so end the forwarders by itself.
    _bus: Bus,
    /// Last field: removed after the server is gone.
    _dir: tempfile::TempDir,
}

impl Served {
    pub fn bind(name: &str) -> Served {
        let dir = tempfile::Builder::new()
            .prefix(&format!("cl-fw-{name}-"))
            .tempdir()
            .unwrap();
        let sink = |line: String, reply: Sender<String>| {
            let request: Value = serde_json::from_str(&line).unwrap();
            let response = json!({"jsonrpc": "2.0", "id": request["id"], "result": {}});
            reply.send(response.to_string()).is_ok()
        };
        let bus = Bus::new();
        let server =
            Server::bind_with_events(&dir.path().join("s.sock"), sink, bus.clone()).unwrap();
        Served {
            server,
            _bus: bus,
            _dir: dir,
        }
    }

    pub fn client(&self) -> Client {
        Client::connect(self)
    }
}

/// A client whose lines are read on a thread of its own, so waits are
/// bounded.
pub struct Client {
    writer: Stream,
    lines: Receiver<String>,
    reader: JoinHandle<()>,
}

impl Client {
    fn connect(served: &Served) -> Client {
        let writer = Stream::connect(&served.server.path()).unwrap();
        let mut reader = BufReader::new(writer.try_clone().unwrap());
        let (tx, lines) = mpsc::channel();
        let reader = thread::spawn(move || {
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                if tx.send(std::mem::take(&mut line)).is_err() {
                    return;
                }
            }
        });
        Client {
            writer,
            lines,
            reader,
        }
    }

    /// Sends a request and returns its reply, asserting it succeeded.
    pub fn call(&mut self, id: u64, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
        writeln!(self.writer, "{request}").unwrap();
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(10))
            .expect("a reply within 10 s");
        let reply: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(reply["id"], id, "{reply}");
        assert_eq!(reply["result"], json!({}), "{reply}");
        reply
    }

    /// Ends the connection in both directions and waits for the reading
    /// thread, so the client holds neither a thread nor the socket.
    pub fn disconnect(self) {
        let _ = self.writer.shutdown_write();
        let _ = self.writer.shutdown_read();
        drop(self.writer);
        self.reader.join().unwrap();
    }
}
