//! JSON-RPC 2.0 framing, one message per line, and the one function
//! that turns any JSON pathlamp emits into text: [`encode`].
//!
//! [`handle_line`] takes one request line (an object, or a batch array)
//! and gives the response line, or `None` when there is nothing to
//! answer (notifications). It does no I/O, so `pathlamp run --batch`
//! and a socket server frame messages identically.

use pathlamp_command::Error;
use pathlamp_text::is_unsafe;
use serde::Serialize;
use serde_json::{Map, Value};

use crate::Session;

/// A JSON-RPC response: `result` or `error`, never both.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Response {
    jsonrpc: &'static str,
    id: Value,
    #[serde(flatten)]
    outcome: Outcome,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
enum Outcome {
    Result(Value),
    Error(Error),
}

impl Response {
    fn new(id: Value, outcome: Result<Value, Error>) -> Self {
        Response {
            jsonrpc: "2.0",
            id,
            outcome: match outcome {
                Ok(value) => Outcome::Result(value),
                Err(error) => Outcome::Error(error),
            },
        }
    }
}

/// Handles one line: a request or a batch array of requests. Returns
/// the encoded response line (without a newline), or `None` if every
/// request was a notification. The client catches up between the
/// requests of a batch ([`Session::set_between_commands`]). A request finds
/// every search before it done.
pub fn handle_line(session: &mut Session, line: impl AsRef<[u8]>) -> Option<String> {
    session.as_script(|session| handle_message(session, line.as_ref()))
}

fn handle_message(session: &mut Session, line: &[u8]) -> Option<String> {
    let message: Value = match serde_json::from_slice(line) {
        Ok(message) => message,
        Err(e) => {
            let error = Error::parse_error(format!("invalid JSON: {e}"));
            return Some(encode(&Response::new(Value::Null, Err(error))));
        }
    };
    match message {
        Value::Array(requests) if requests.is_empty() => {
            let error = Error::invalid_request("empty batch");
            Some(encode(&Response::new(Value::Null, Err(error))))
        }
        Value::Array(requests) => {
            let mut responses = Vec::new();
            for (at, request) in requests.into_iter().enumerate() {
                if at > 0 {
                    session.catch_up_client();
                }
                responses.extend(handle(session, request));
            }
            (!responses.is_empty()).then(|| encode(&responses))
        }
        request => handle(session, request).map(|response| encode(&response)),
    }
}

/// Handles one request value; `None` for a notification.
fn handle(session: &mut Session, request: Value) -> Option<Response> {
    let Value::Object(mut request) = request else {
        let error = Error::invalid_request("a request must be a JSON object");
        return Some(Response::new(Value::Null, Err(error)));
    };
    let id = request.remove("id");
    let valid_id = match &id {
        None => None,
        Some(id @ (Value::Null | Value::Number(_) | Value::String(_))) => Some(id.clone()),
        Some(_) => {
            let error = Error::invalid_request("`id` must be a string, number or null");
            return Some(Response::new(Value::Null, Err(error)));
        }
    };
    let outcome = call(session, &mut request);
    valid_id.map(|id| Response::new(id, outcome))
}

fn call(session: &mut Session, request: &mut Map<String, Value>) -> Result<Value, Error> {
    if request.get("jsonrpc") != Some(&Value::from("2.0")) {
        return Err(Error::invalid_request("`jsonrpc` must be \"2.0\""));
    }
    let Some(Value::String(method)) = request.remove("method") else {
        return Err(Error::invalid_request("`method` must be a string"));
    };
    let params = request.remove("params").unwrap_or(Value::Null);
    session.dispatch(&method, params)
}

/// Serialises `value` as one line of JSON that is safe to write to a
/// terminal. serde_json escapes C0 controls but writes DEL, the C1
/// controls (U+0080–U+009F), the bidi embedding, override and isolate
/// characters and the tag characters (U+E0000–U+E007F) raw; here every
/// `is_unsafe` character becomes a `\uXXXX` escape too (a surrogate pair
/// above the BMP). Such characters can only occur inside
/// JSON strings, so the escaping is lossless for a JSON reader.
///
/// Every JSON pathlamp writes, results and errors alike, goes through
/// this function.
pub fn encode<T: Serialize + ?Sized>(value: &T) -> String {
    let json = serde_json::to_string(value).expect("a JSON value always serialises");
    let mut out = String::with_capacity(json.len());
    for c in json.chars() {
        if is_unsafe(c) {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        } else {
            out.push(c);
        }
    }
    out
}
