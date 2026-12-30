//! The site's hubs (`crates/live`), with what is sent and heard as values.

use std::pin::Pin;

use serde_json::{Map, Value};

pub enum Heard {
    /// Joined, the first time or `again`: the hub has forgotten what the old socket was in.
    Connected {
        again: bool,
    },
    Lost,
    Event(String, Value),
}

pub type Auth = Box<dyn Fn() -> Pin<Box<dyn Future<Output = Map<String, Value>>>>>;

#[derive(Clone)]
pub struct Socket(live::socket::Socket);

impl Socket {
    /// Connects to the hub at `origin` under `path`, and stays connected. `protocol` is the version the hub expects
    /// (`lib/shared/realtime/protocol.ts`); `auth` is asked anew for every try.
    pub fn open(
        origin: &str,
        path: &str,
        protocol: String,
        auth: Auth,
        heard: impl Fn(&Socket, Heard) + 'static,
    ) -> Self {
        let auth: live::socket::Auth = Box::new(move || {
            let asked = auth();
            Box::pin(async move { Value::Object(asked.await).to_string() })
        });
        Self(live::socket::Socket::open(origin, path, protocol, auth, move |socket, what| {
            let what = match what {
                live::socket::Heard::Connected { again } => Heard::Connected { again },
                live::socket::Heard::Lost => Heard::Lost,
                live::socket::Heard::Event(name, data) => {
                    Heard::Event(name.to_owned(), serde_json::from_str(data).unwrap_or_default())
                }
            };
            heard(&Self(socket.clone()), what);
        }))
    }

    /// The hub has given its last answer, or this was stopped.
    pub fn over(&self) -> bool {
        self.0.over()
    }

    /// Leaves for good.
    pub fn stop(&self) {
        self.0.stop();
    }

    /// Sends an event. False if it could not go: nothing is queued.
    pub fn emit(&self, name: &str, data: &Value) -> bool {
        self.0.emit(name, &data.to_string())
    }
}
