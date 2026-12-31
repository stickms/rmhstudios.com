//! `createBus` (`lib/realtime-bus.server.ts`): messages by namespace and key, over Redis so that Rust and Node hear each
//! other. The channel is `rt:{namespace}:{key}` and a message is JSON. Without Redis, or when it does not take a
//! message, the listeners of this process hear it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use futures_util::StreamExt;
use serde::Serialize;
use tokio::sync::{broadcast, mpsc, oneshot};

use crate::redis::Redis;

/// How many messages a listener may be behind before the oldest are lost to it.
const BEHIND: usize = 256;
/// How long `subscribe` waits for Redis to say it listens.
const PATIENCE: Duration = Duration::from_secs(2);

enum Order {
    Hear(String, oneshot::Sender<()>),
    Forget(String),
}

type Channels = Arc<Mutex<HashMap<String, broadcast::Sender<Bytes>>>>;

pub struct Bus {
    redis: Option<Arc<Redis>>,
    channels: Channels,
    orders: mpsc::UnboundedSender<Order>,
    waiting: Mutex<Option<mpsc::UnboundedReceiver<Order>>>,
}

fn name(namespace: &str, key: &str) -> String {
    format!("rt:{namespace}:{key}")
}

/// One listener. Dropping it ends its part, and the last one of a channel ends Redis's.
pub struct Heard {
    bus: Arc<Bus>,
    channel: String,
    receiver: Option<broadcast::Receiver<Bytes>>,
}

impl Heard {
    /// The next message, as it was published. None once there can be no more.
    pub async fn next(&mut self) -> Option<Bytes> {
        loop {
            match self.receiver.as_mut()?.recv().await {
                Ok(message) => return Some(message),
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => return None,
            }
        }
    }
}

impl Drop for Heard {
    fn drop(&mut self) {
        self.receiver = None;
        let mut channels = lock(&self.bus.channels);
        if channels.get(&self.channel).is_some_and(|sender| sender.receiver_count() == 0) {
            channels.remove(&self.channel);
            // Said under the lock, so that it cannot overtake a new listener's `Hear`.
            let _ = self.bus.orders.send(Order::Forget(std::mem::take(&mut self.channel)));
        }
    }
}

fn lock<T>(of: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Bus {
    pub fn new(redis: Option<Arc<Redis>>) -> Arc<Bus> {
        let (orders, waiting) = mpsc::unbounded_channel();
        Arc::new(Bus { redis, channels: Arc::default(), orders, waiting: Mutex::new(Some(waiting)) })
    }

    /// Listens to Redis, where there is one. `subscribe` does it if nobody has.
    pub fn start(&self) {
        let Some(redis) = self.redis.clone() else { return };
        let Some(orders) = lock(&self.waiting).take() else { return };
        tokio::spawn(keep(redis, self.channels.clone(), orders));
    }

    /// Hears `key` of `namespace` from the moment this returns.
    pub async fn subscribe(self: &Arc<Self>, namespace: &str, key: &str) -> Heard {
        self.start();
        let channel = name(namespace, key);
        let (receiver, ready) = {
            let mut channels = lock(&self.channels);
            let sender = channels.entry(channel.clone()).or_insert_with(|| broadcast::channel(BEHIND).0);
            let receiver = sender.subscribe();
            let (told, ready) = oneshot::channel();
            if self.redis.is_some() {
                let _ = self.orders.send(Order::Hear(channel.clone(), told));
            }
            (receiver, ready)
        };
        let _ = tokio::time::timeout(PATIENCE, ready).await;
        Heard { bus: self.clone(), channel, receiver: Some(receiver) }
    }

    pub async fn publish<T: Serialize + ?Sized>(&self, namespace: &str, key: &str, payload: &T) {
        let Ok(message) = crate::js::stringify(payload) else { return };
        let channel = name(namespace, key);
        let message = Bytes::from(message);
        if let Some(redis) = &self.redis
            && redis.sent(&channel, &message).await
        {
            return;
        }
        if let Some(sender) = lock(&self.channels).get(&channel) {
            let _ = sender.send(message);
        }
    }
}

/// The one connection that listens, made again when it is lost. What is said while it is away is lost, as in Node.
async fn keep(redis: Arc<Redis>, channels: Channels, mut orders: mpsc::UnboundedReceiver<Order>) {
    let mut wait = Duration::from_millis(200);
    loop {
        let link = tokio::time::timeout(PATIENCE, redis.pubsub()).await.ok().flatten();
        let Some(link) = link else {
            // Nobody is kept waiting for a Redis that is away.
            while orders.try_recv().is_ok() {}
            tokio::time::sleep(wait).await;
            wait = (wait * 2).min(PATIENCE);
            continue;
        };
        wait = Duration::from_millis(200);
        let (mut sink, mut messages) = link.split();
        let known: Vec<String> = lock(&channels).keys().cloned().collect();
        let mut broken = false;
        for channel in known {
            broken |= sink.subscribe(&channel).await.is_err();
        }
        while !broken {
            tokio::select! {
                order = orders.recv() => match order {
                    Some(Order::Hear(channel, told)) => {
                        broken = sink.subscribe(&channel).await.is_err();
                        let _ = told.send(());
                    }
                    Some(Order::Forget(channel)) => {
                        if !lock(&channels).contains_key(&channel) {
                            broken = sink.unsubscribe(&channel).await.is_err();
                        }
                    }
                    None => return,
                },
                message = messages.next() => match message {
                    Some(message) => {
                        if let Some(sender) = lock(&channels).get(message.get_channel_name()) {
                            let _ = sender.send(Bytes::copy_from_slice(message.get_payload_bytes()));
                        }
                    }
                    None => broken = true,
                },
            }
        }
        tokio::time::sleep(wait).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn without_redis_the_process_hears_itself() {
        let bus = Bus::new(None);
        let mut heard = bus.subscribe("feed", "created").await;
        let mut other = bus.subscribe("feed", "user:1").await;
        bus.publish("feed", "created", &serde_json::json!({"a": 1})).await;
        assert_eq!(heard.next().await.unwrap(), r#"{"a":1}"#);
        drop(heard);
        bus.publish("feed", "user:1", "x").await;
        assert_eq!(other.next().await.unwrap(), "\"x\"");
        drop(other);
        assert!(lock(&bus.channels).is_empty());
    }

    #[tokio::test]
    async fn with_redis_two_buses_hear_each_other() {
        let Ok(url) = std::env::var("REDIS_URL") else { return };
        let open = || {
            let redis = Arc::new(Redis::open(&url, None).unwrap());
            redis.start();
            Bus::new(Some(redis))
        };
        let (ours, theirs) = (open(), open());
        tokio::time::sleep(Duration::from_millis(300)).await;
        let mut heard = ours.subscribe("test", "k").await;
        theirs.publish("test", "k", &1).await;
        let message = tokio::time::timeout(PATIENCE, heard.next()).await.unwrap();
        assert_eq!(message.unwrap(), "1");
    }
}
