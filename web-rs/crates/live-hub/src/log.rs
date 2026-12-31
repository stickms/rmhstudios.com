//! A line of JSON for each thing that happens, as `server/shared/logger.ts` writes them.

use serde_json::{Map, Value};
use site_api::js::At;

fn line(level: &str, event: &str, data: Value) {
    let mut line = Map::new();
    line.insert("level".into(), level.into());
    line.insert("service".into(), "live-hub".into());
    line.insert("event".into(), event.into());
    line.insert("timestamp".into(), serde_json::to_value(At::now()).unwrap_or_default());
    if let Value::Object(data) = data {
        line.extend(data);
    }
    let line = Value::Object(line).to_string();
    if level == "info" { println!("{line}") } else { eprintln!("{line}") }
}

pub fn info(event: &str, data: Value) {
    line("info", event, data);
}

pub fn warn(event: &str, data: Value) {
    line("warn", event, data);
}

pub fn error(event: &str, data: Value) {
    line("error", event, data);
}
