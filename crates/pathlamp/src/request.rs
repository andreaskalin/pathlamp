//! Turning the command line of `codeless run` and `codeless ctl` into a
//! request: the method and its parameter object.

use pathlamp_command::parse_command_args;
use serde_json::Value;

/// The method and parameters named by `COMMAND [KEY=VALUE …]`, or by
/// `COMMAND --json JSON`. The error is the usage message.
pub fn parse(
    command: &str,
    json: Option<&str>,
    params: &[String],
) -> Result<(String, Value), String> {
    match json {
        Some(_) if !params.is_empty() => {
            Err("--json replaces KEY=VALUE parameters; give one or the other".to_owned())
        }
        Some(json) => match serde_json::from_str::<Value>(json) {
            Ok(params @ Value::Object(_)) => parse_command_args(command, &[] as &[&str])
                .map(|(method, _)| (method, params))
                .map_err(|e| e.to_string()),
            Ok(_) => Err("--json must be a JSON object".to_owned()),
            Err(e) => Err(format!("--json is not valid JSON: {e}")),
        },
        None => parse_command_args(command, params).map_err(|e| e.to_string()),
    }
}
