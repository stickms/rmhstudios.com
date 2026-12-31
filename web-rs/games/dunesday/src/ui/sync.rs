//! Cloud sync (`useCloudSync`): once on, each change to the plan is saved a moment later, which the calendar feed, RSS
//! and Discord read. The Sync Center app turns it on and off with `Msg::Sync` and draws from `desk.sync`.

use kit::{Answer, Cx};
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use super::dom;
use super::msg::Msg as Desktop;
use crate::engine::state::State;
use crate::engine::value::Object;

/// `{feedId, token}`: the token is the edit credential.
pub const SLOT: &str = "dunesday:sync";
const HEADER: &str = "x-dunesday-token";
const DEBOUNCE_MS: f64 = 1500.0;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub feed_id: String,
    pub token: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Off,
    Saving,
    Saved,
    Error,
}

#[derive(Default)]
pub struct Sync {
    pub slot: Option<Slot>,
    pub status: Status,
    /// The server's `discord` of the plan, as JSON: `{webhook, daily, progress, name}`.
    pub discord: Option<String>,
    /// The newest change: an older wait is dropped.
    change: u32,
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Enable,
    Disable,
    Due(u32),
    Loaded(bool, u16, String),
    Saved(u16),
    Enabled(u16, String),
    Disabled,
}

fn answer(then: fn(u16, String) -> Msg) -> impl FnOnce(Answer) -> Desktop {
    move |a| Desktop::Sync(then(a.status, a.text))
}

fn headers(slot: &Slot) -> Vec<(&'static str, String)> {
    vec![(HEADER, slot.token.clone()), ("content-type", "application/json".to_owned())]
}

fn path(slot: &Slot) -> String {
    ["/api/dunesday/sync/", &slot.feed_id].concat()
}

fn body(state: &State) -> Option<String> {
    let mut body = Object::default();
    body.set("state", state);
    body.set("timeZone", &dom::time_zone());
    Some(body.text())
}

/// A `#sync=<feedId>.<token>` link's slot.
fn linked(hash: &str) -> Option<Slot> {
    let code = hash.split_once("sync=")?.1;
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let (feed, rest) = code.split_once('.')?;
    let token: String = rest.chars().take_while(|&c| word(c)).take(100).collect();
    let ok = (8..=32).contains(&feed.len()) && feed.chars().all(word) && token.len() >= 16;
    ok.then(|| Slot { feed_id: feed.to_owned(), token })
}

impl Sync {
    /// The page began: a link's slot, else the stored one, and the server's copy is asked for.
    pub(crate) fn begin(&mut self, stored: Option<String>, hash: &str, cx: &mut Cx<Desktop>) -> bool {
        let link = linked(hash);
        let adopt = link.is_some();
        if let Some(slot) = &link {
            cx.store_json(SLOT, slot);
        }
        self.slot = link.or_else(|| stored.and_then(|text| kit::json::read(&text)));
        if let Some(slot) = &self.slot {
            self.status = Status::Saved;
            let then = move |a: Answer| Desktop::Sync(Msg::Loaded(adopt, a.status, a.text));
            cx.send_once("GET", &path(slot), None, headers(slot), then);
        }
        adopt
    }

    /// The plan changed.
    pub(crate) fn changed(&mut self, cx: &mut Cx<Desktop>) {
        if self.slot.is_some() {
            self.change += 1;
            self.status = Status::Saving;
            cx.later(DEBOUNCE_MS, Desktop::Sync(Msg::Due(self.change)));
        }
    }

    fn forget(&mut self, cx: &mut Cx<Desktop>) {
        cx.forget(SLOT);
        (self.slot, self.discord, self.status) = (None, None, Status::Off);
        self.change += 1;
    }
}

/// The plan the server gave is taken on, without being saved back.
pub(crate) fn update(msg: Msg, desk: &mut Desk, cx: &mut Cx<Desktop>) -> Option<State> {
    let t = desk.words();
    let lost = |desk: &mut Desk, cx: &mut Cx<Desktop>| {
        desk.sync.forget(cx);
        let text = "Your synced copy no longer exists, so sync was turned off. Your plan is still here.";
        desk.notify(cx, "Dunesday".to_owned(), t.s("sync-lost", text).to_owned());
    };
    match msg {
        Msg::Enable => {
            // A second press while the first is on its way makes no second copy.
            if desk.sync.slot.is_some() || desk.sync.status == Status::Saving {
                return None;
            }
            desk.sync.status = Status::Saving;
            let kind = vec![("content-type", "application/json".to_owned())];
            cx.send_once("POST", "/api/dunesday/sync", body(&desk.book.state), kind, answer(Msg::Enabled));
        }
        Msg::Enabled(status, text) => match kit::json::read::<Slot>(&text).filter(|_| status / 100 == 2) {
            Some(slot) => {
                cx.store_json(SLOT, &slot);
                desk.sync.slot = Some(slot);
                desk.sync.status = Status::Saved;
                desk.sync.discord = Some(r#"{"webhook":null,"daily":true,"progress":true,"name":null}"#.to_owned());
                let text = t.s("sync-on", "Sync is on. Your calendar, RSS and Discord links are ready.");
                desk.notify(cx, "Dunesday".to_owned(), text.to_owned());
            }
            None => {
                desk.sync.status = Status::Error;
                let text = t.s("sync-failed", "Couldn’t turn sync on. Try again in a moment.");
                desk.notify(cx, "Dunesday".to_owned(), text.to_owned());
            }
        },
        Msg::Disable => {
            // Stopping is local either way: a refusing or unreachable server must not keep sync on.
            if let Some(slot) = &desk.sync.slot {
                cx.send_once("DELETE", &path(slot), None, headers(slot), |_| Desktop::Sync(Msg::Disabled));
            }
            desk.sync.forget(cx);
        }
        Msg::Disabled => {
            let text = t.s("sync-off", "Sync is off and the online copy is deleted.");
            desk.notify(cx, "Dunesday".to_owned(), text.to_owned());
        }
        Msg::Due(change) => {
            if let Some(slot) = desk.sync.slot.as_ref().filter(|_| change == desk.sync.change) {
                let then = |a: Answer| Desktop::Sync(Msg::Saved(a.status));
                cx.send_once("PUT", &path(slot), body(&desk.book.state), headers(slot), then);
            }
        }
        Msg::Saved(404) if desk.sync.slot.is_some() => lost(desk, cx),
        Msg::Saved(status) => {
            if desk.sync.slot.is_some() {
                desk.sync.status = if status / 100 == 2 { Status::Saved } else { Status::Error };
            }
        }
        Msg::Loaded(_, 404, _) => lost(desk, cx),
        Msg::Loaded(adopt, status, text) => {
            if status / 100 != 2 || desk.sync.slot.is_none() {
                return None;
            }
            let view = Object::read(&text);
            desk.sync.discord = view.get::<kit::json::Raw>("discord").map(|raw| raw.0).filter(|d| d != "null");
            if adopt && view.has("state") {
                let restored = State::hydrate(&view.object("state"), &desk.book.today);
                let text = t.s("sync-restored", "Synced plan loaded on this device.").to_owned();
                desk.notify(cx, "Dunesday".to_owned(), text);
                return Some(restored);
            }
        }
    }
    None
}
