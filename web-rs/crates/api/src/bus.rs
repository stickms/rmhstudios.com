//! Telling open streams what has happened (`createBus` in `lib/realtime-bus.server.ts`): a message on
//! `rt:<namespace>:<key>` in Redis, which every process with a listener passes on. The streams themselves are Node's.
//!
//! Without Redis nothing is told: Node then passes on only what happens within one of its own processes.

use serde::Serialize;

use crate::App;

/// `publish(key, payload)` of the bus `namespace`: `"feed"`, `"msg"`, `"group"`. The mention toast, for one, goes to
/// `publish(app, "feed", &format!("user:{id}"), &event)`.
pub async fn publish<T: Serialize + ?Sized>(app: &App, namespace: &str, key: &str, payload: &T) {
    let Some(redis) = &app.redis else { return };
    match crate::js::stringify(payload) {
        Ok(message) => redis.publish(&format!("rt:{namespace}:{key}"), &message).await,
        Err(error) => eprintln!("[api] bus {namespace}: {error}"),
    }
}
