//! go-services/pkg/log: one JSON object to a line, with the field names the Node services write.

use std::io::Write;
use std::sync::atomic::{AtomicU8, Ordering};

use serde_json::Value;

#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

static MINIMUM: AtomicU8 = AtomicU8::new(1);

pub fn set_level(level: &str) {
    let level = match level.to_lowercase().as_str() {
        "debug" => 0,
        "warn" | "warning" => 2,
        "error" => 3,
        _ => 1,
    };
    MINIMUM.store(level, Ordering::Relaxed);
}

/// Where the lines go: a test may collect them.
pub type Sink = fn(&str);

fn stdout(line: &str) {
    let _ = writeln!(std::io::stdout().lock(), "{line}");
}

pub fn write(level: Level, service: &str, message: &str, fields: &[(&str, Value)]) {
    if (level as u8) < MINIMUM.load(Ordering::Relaxed) {
        return;
    }
    let name = match level {
        Level::Debug => "DEBUG",
        Level::Info => "INFO",
        Level::Warn => "WARN",
        Level::Error => "ERROR",
    };
    let mut line = format!(
        "{{\"timestamp\":\"{}\",\"level\":\"{name}\",\"msg\":{},\"service\":{}",
        crate::gotime::iso(crate::gotime::unix_ms()),
        Value::from(message),
        Value::from(service),
    );
    for (key, value) in fields {
        line.push(',');
        line.push_str(&Value::from(*key).to_string());
        line.push(':');
        line.push_str(&value.to_string());
    }
    line.push('}');
    stdout(&line);
}

/// A logger bound to one service.
#[derive(Clone, Copy)]
pub struct Logger(pub &'static str);

impl Logger {
    pub fn info(self, message: &str, fields: &[(&str, Value)]) {
        write(Level::Info, self.0, message, fields);
    }
    pub fn warn(self, message: &str, fields: &[(&str, Value)]) {
        write(Level::Warn, self.0, message, fields);
    }
    pub fn error(self, message: &str, fields: &[(&str, Value)]) {
        write(Level::Error, self.0, message, fields);
    }
}
