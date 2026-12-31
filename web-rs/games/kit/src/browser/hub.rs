//! The site's hub, for the games that are played with others (`crates/live`).

use std::rc::Rc;

use live::socket::{Heard, Socket};
use serde::Deserialize;

use super::net::ask;
use crate::cx::{Hub, Line, Live};

#[derive(Default, Deserialize)]
struct Session {
    #[serde(default)]
    token: Option<String>,
}

#[derive(Deserialize)]
struct Signed {
    session: Option<Session>,
}

/// The member's token, read anew for every try, or nothing for a guest.
async fn who() -> String {
    let signed = ask("GET", "/api/auth/get-session", None).await.found::<Option<Signed>>().flatten();
    let token = signed.and_then(|signed| signed.session?.token);
    let token = token.and_then(|token| crate::json::write(&token));
    token.map_or_else(|| "{}".to_owned(), |token| ["{\"token\":", &token, "}"].concat())
}

/// Sixteen of the longest packets that may be lost: what is behind them would come too late.
const WAITING: u32 = 16 * 1200;

impl Line for Socket {
    fn emit(&self, name: &str, data: &str) {
        Socket::emit(self, name, data);
    }
    fn ask(&self, name: &str, data: &str) {
        Socket::ask(self, name, data);
    }
    fn emit_bytes(&self, name: &str, bytes: &[u8], lossy: bool) {
        if !lossy || self.waiting() <= WAITING {
            self.emit_binary(name, bytes);
        }
    }
    fn leave(&self) {
        self.stop();
    }
}

pub fn open(hub: &Hub, path: &str, hear: Box<dyn Fn(Live)>) -> Box<dyn Line> {
    let hear = Rc::new(hear);
    let said = hear.clone();
    let heard = move |socket: &Socket, what: Heard| {
        // What the hub calls this connection, before `Connected` is heard of: an event named `$id`.
        if matches!(what, Heard::Connected { .. })
            && let Some(id) = crate::json::write(&socket.id())
        {
            hear(Live::Event("$id".to_owned(), id));
        }
        hear(match what {
            Heard::Connected { again } => Live::Connected { again },
            Heard::Lost => Live::Lost,
            Heard::Event(name, data) => Live::Event(name.to_owned(), data.to_owned()),
        });
    };
    // A hub with no address of its own is the site's origin, as socket.io takes none to mean.
    let origin = match hub.url.as_str() {
        "" => crate::browser::window().location().origin().unwrap_or_default(),
        url => url.to_owned(),
    };
    let socket = Socket::open(&origin, path, hub.protocol.clone(), Box::new(|| Box::pin(who())), heard);
    socket.on_binary(move |name, bytes| {
        let text: String = bytes.into_iter().map(char::from).collect();
        if let Some(data) = crate::json::write(&text) {
            said(Live::Event(name.to_owned(), data));
        }
    });
    Box::new(socket)
}
