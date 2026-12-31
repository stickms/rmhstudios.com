//! The site's hub, for the games that are played with others (`crates/live`).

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

impl Line for Socket {
    fn emit(&self, name: &str, data: &str) {
        Socket::emit(self, name, data);
    }
    fn ask(&self, name: &str, data: &str) {
        Socket::ask(self, name, data);
    }
    fn leave(&self) {
        self.stop();
    }
}

pub fn open(hub: &Hub, path: &str, auth: Option<String>, hear: Box<dyn Fn(Live)>) -> Box<dyn Line> {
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
    let told = Box::new(move || {
        let auth = auth.clone();
        Box::pin(async move {
            match auth {
                Some(auth) => auth,
                None => who().await,
            }
        }) as _
    });
    Box::new(Socket::open(&origin, path, hub.protocol.clone(), told, heard))
}
