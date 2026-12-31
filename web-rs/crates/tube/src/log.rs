//! `server/shared/logger.ts`: one JSON object a line.

use serde_json::{Value, json};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Debug = 10,
    Info = 20,
    Warn = 30,
    Error = 40,
}

fn threshold() -> u8 {
    match std::env::var("LOG_LEVEL").unwrap_or_default().to_ascii_lowercase().as_str() {
        "debug" => 10,
        "info" => 20,
        "warn" => 30,
        "error" => 40,
        "silent" => 100,
        _ if std::env::var("NODE_ENV").is_ok_and(|env| env == "production") => 20,
        _ => 10,
    }
}

pub fn write(level: Level, event: &str, fields: Value) {
    if (level as u8) < threshold() {
        return;
    }
    let name = match level {
        Level::Debug => "debug",
        Level::Info => "info",
        Level::Warn => "warn",
        Level::Error => "error",
    };
    let now = crate::js::now();
    let in_day = now.rem_euclid(86_400_000);
    let timestamp = format!(
        "{}T{:02}:{:02}:{:02}.{:03}Z",
        crate::js::utc_day(now),
        in_day / 3_600_000,
        in_day / 60_000 % 60,
        in_day / 1000 % 60,
        in_day % 1000
    );
    let mut line = json!({ "level": name, "service": "rmhtube", "timestamp": timestamp, "event": event });
    if let (Some(line), Value::Object(fields)) = (line.as_object_mut(), fields) {
        line.extend(fields);
    }
    if level >= Level::Warn {
        eprintln!("{line}");
    } else {
        println!("{line}");
    }
}

pub fn info(event: &str, fields: Value) {
    write(Level::Info, event, fields);
}

pub fn warn(event: &str, fields: Value) {
    write(Level::Warn, event, fields);
}

pub fn error(event: &str, fields: Value) {
    write(Level::Error, event, fields);
}
