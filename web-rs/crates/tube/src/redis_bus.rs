//! The three channels the web tier tells the hub on (`lib/rmhtube/events.ts`): a removed message, a closed room, an
//! erased member. Without Redis there is nothing to hear, as in Node.

use std::sync::Arc;
use std::time::Duration;

use futures_util::StreamExt;

use crate::hub::App;
use crate::log;

pub const CHAT_REMOVED: &str = "rmhtube:chat:removed";
pub const ROOM_CLOSED: &str = "rmhtube:room:closed";
pub const MEMBER_ERASED: &str = "rmhtube:member:erased";

/// Listens for as long as the process lives, and again after every loss.
pub async fn listen(app: Arc<App>, client: redis::Client) {
    let mut wait = Duration::from_millis(200);
    loop {
        let heard: redis::RedisResult<()> = async {
            let mut link = tokio::time::timeout(Duration::from_secs(5), client.get_async_pubsub())
                .await
                .map_err(|_| std::io::Error::from(std::io::ErrorKind::TimedOut))??;
            link.subscribe(&[CHAT_REMOVED, ROOM_CLOSED, MEMBER_ERASED]).await?;
            wait = Duration::from_millis(200);
            let mut messages = link.into_on_message();
            while let Some(message) = messages.next().await {
                let Some(data) = std::str::from_utf8(message.get_payload_bytes()).ok().and_then(crate::js::parse)
                else {
                    continue;
                };
                app.heard(message.get_channel_name(), &data);
            }
            Ok(())
        }
        .await;
        if let Err(error) = heard {
            log::warn("redis_subscribe_lost", serde_json::json!({ "error": error.category() }));
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(Duration::from_secs(5));
    }
}
