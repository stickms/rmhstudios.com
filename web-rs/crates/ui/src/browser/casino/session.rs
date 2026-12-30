//! One table's socket, from the moment it is chosen until it is left (`engine/table-client.ts` and each `<Game>.tsx`).
//! A message is sent once: nothing is queued while the socket is down, and a drop sends again only `JOIN_ROOM` for the
//! seat the hub holds, never at Hold'em.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use web_sys::Element;

use super::morph::morph;
use super::wheel;
use crate::browser::socket::{Auth, Heard, Socket};
use crate::browser::{api, dom};
use crate::calc::casino::clock::Clocks;
use crate::calc::casino::lock::Lock;
use crate::calc::casino::{Game, Table};
use crate::i18n::use_t;
use crate::islands::toast;

/// How long a refusal stays (`ERROR_VISIBLE_MS`).
const ERROR_SHOWN: Duration = Duration::from_millis(3000);
/// How often the lobby asks for its rooms.
const LOBBY_MS: f64 = 5000.0;

struct Held {
    table: Table,
    clocks: Clocks,
    lock: Lock,
    /// The room a new socket asked to sit back down at, until the hub answers.
    rejoining: bool,
    /// The invite's code, until it has been used.
    invite: Option<String>,
    /// When the lobby last asked, and whether it was the lobby then.
    asked: f64,
    lobby: bool,
}

struct Inner {
    host: Element,
    held: RefCell<Held>,
    socket: RefCell<Option<Socket>>,
    /// Left: whatever is still on its way is for nobody.
    over: Cell<bool>,
    coins: Rc<dyn Fn() -> i64>,
    balance: Rc<dyn Fn(i64)>,
}

#[derive(Clone)]
pub struct Session(Rc<Inner>);

fn now() -> f64 {
    js_sys::Date::now()
}

async fn session() -> (Option<String>, Option<String>) {
    let session = api::get::<Value>("/api/auth/get-session").await.unwrap_or_default();
    let text = |value: &Value| value.as_str().map(str::to_owned);
    (text(&session["session"]["token"]), text(&session["user"]["id"]))
}

impl Session {
    pub fn start(
        game: Game,
        host: Element,
        invite: Option<String>,
        coins: Rc<dyn Fn() -> i64>,
        balance: Rc<dyn Fn(i64)>,
    ) -> Self {
        let mut table = Table::new(game);
        table.store.set("connectionStatus", "connecting");
        let held = Held {
            table,
            clocks: Clocks::default(),
            lock: Lock::default(),
            rejoining: false,
            invite,
            asked: 0.0,
            lobby: true,
        };
        let this = Self(Rc::new(Inner {
            host,
            held: RefCell::new(held),
            socket: RefCell::default(),
            over: Cell::new(false),
            coins,
            balance,
        }));
        this.draw();
        let connecting = this.clone();
        spawn_local(async move { connecting.connect().await });
        this
    }

    fn failed(&self) {
        self.0.held.borrow_mut().table.store.set("connectionStatus", "error");
        self.draw();
    }

    async fn connect(&self) {
        let (token, user) = session().await;
        if self.0.over.get() {
            return;
        }
        let hub = dom::body().and_then(|b| Some((b.get_attribute("data-hub")?, b.get_attribute("data-hub-protocol")?)));
        let (Some(token), Some((origin, protocol))) = (token, hub) else { return self.failed() };
        self.0.held.borrow_mut().table.store.set("myUserId", user);
        // Read again for each try, so a new token goes with a reconnect.
        let auth: Auth = Box::new(move || {
            let token = token.clone();
            Box::pin(async move {
                let token = session().await.0.unwrap_or(token);
                Map::from_iter([("token".to_owned(), Value::from(token))])
            })
        });
        let heard = {
            let this = self.clone();
            move |socket: &Socket, heard: Heard| this.heard(socket, heard)
        };
        *self.0.socket.borrow_mut() = Some(Socket::open(&origin, "/socket/", protocol, auth, heard));
    }

    fn emit(&self, event: &str, body: &Value) -> bool {
        let game = self.0.held.borrow().table.game;
        let name = [game.prefix(), ":", event].concat();
        self.0.socket.borrow().as_ref().is_some_and(|socket| socket.emit(&name, body))
    }

    /// `backToLobby`.
    fn back(&self) {
        {
            let mut held = self.0.held.borrow_mut();
            if held.table.store.get("roomInfo").is_object() {
                held.table.heard("room_left", &Value::Null);
            }
        }
        self.emit("list_rooms", &Value::Null);
    }

    /// The hub dropped this socket's place at the table on disconnect; restore what it allows.
    fn recover(&self) {
        let (game, room) = {
            let mut held = self.0.held.borrow_mut();
            held.rejoining = false;
            (held.table.game, held.table.store.get("roomInfo")["roomId"].as_str().map(str::to_owned))
        };
        if let Some(room) = room.as_deref().filter(|_| game.rejoins()) {
            self.0.held.borrow_mut().rejoining = true;
            self.emit("join_room", &json!({ "roomId": room }));
            return;
        }
        self.back();
        // A seated player was cashed out on the drop, and that balance went to the dead socket: read it once.
        if room.is_some() {
            let balance = self.0.balance.clone();
            spawn_local(async move {
                if let Ok(answer) = api::get::<Value>("/api/coins").await
                    && let Some(coins) = answer["coins"].as_i64()
                {
                    balance(coins);
                }
            });
        }
    }

    fn heard(&self, socket: &Socket, heard: Heard) {
        if self.0.over.get() {
            return;
        }
        // The first events can come before `open` has returned the socket.
        if self.0.socket.borrow().is_none() {
            *self.0.socket.borrow_mut() = Some(socket.clone());
        }
        match heard {
            Heard::Connected { again } => {
                {
                    let mut held = self.0.held.borrow_mut();
                    held.table.store.set("connectionStatus", "connected");
                    held.lock.release();
                }
                if again {
                    self.recover();
                } else {
                    self.emit("list_rooms", &Value::Null);
                    self.0.held.borrow_mut().asked = now();
                }
                self.invited();
            }
            Heard::Lost => self.0.held.borrow_mut().table.store.set("connectionStatus", "reconnecting"),
            Heard::Event(name, data) => {
                let prefix = self.0.held.borrow().table.game.prefix();
                let Some(name) = name.strip_prefix(prefix).and_then(|n| n.strip_prefix(':')) else { return };
                match name {
                    "balance_update" => {
                        if let Some(coins) = data["coins"].as_i64() {
                            (self.0.balance)(coins);
                        }
                    }
                    "error" => self.refused(&data),
                    _ => {
                        let mut held = self.0.held.borrow_mut();
                        if name == "room_joined" {
                            held.rejoining = false;
                        }
                        held.table.heard(name, &data);
                    }
                }
            }
        }
        self.draw();
    }

    fn refused(&self, data: &Value) {
        let lost = {
            let mut held = self.0.held.borrow_mut();
            held.table.heard("error", data);
            held.lock.release();
            std::mem::take(&mut held.rejoining)
        };
        let this = self.clone();
        set_timeout(
            move || {
                if !this.0.over.get() {
                    this.0.held.borrow_mut().table.store.set("error", Value::Null);
                    this.draw();
                }
            },
            ERROR_SHOWN,
        );
        // The table did not survive the drop: show the lobby rather than a dead table.
        if lost {
            self.back();
        }
    }

    /// Joins the table an invite link named, once, and takes the code off the address.
    fn invited(&self) {
        let code = {
            let mut held = self.0.held.borrow_mut();
            if held.table.store.get("roomInfo").is_object() {
                return;
            }
            held.invite.take()
        };
        let Some(code) = code else { return };
        self.send("join_room", &json!({ "joinCode": code.to_uppercase() }));
        drop_invite();
    }

    fn send(&self, event: &str, body: &Value) -> bool {
        {
            let mut held = self.0.held.borrow_mut();
            let Held { table, lock, .. } = &mut *held;
            if !lock.send(event, table, now()) {
                return false;
            }
        }
        let sent = self.emit(event, body);
        if !sent {
            self.0.held.borrow_mut().lock.release();
        }
        sent
    }

    /// A button of the table.
    pub fn press(&self, act: &str) {
        let coins = (self.0.coins)();
        let (next, sent, connected) = {
            let held = self.0.held.borrow();
            // Tried on a copy: nothing is shown as laid or done that did not go.
            let mut next = held.table.clone();
            let sent = next.press(act, coins);
            (next, sent, held.table.store.text("connectionStatus") == "connected")
        };
        if !sent.is_empty() && !connected {
            toast::error(use_t("c-rmhcoins").s("connecting", "Connecting..."));
            return;
        }
        for (event, body) in &sent {
            if !self.send(event, body) {
                return;
            }
        }
        self.0.held.borrow_mut().table = next;
        self.draw();
    }

    /// Something was typed or chosen.
    pub fn field(&self, name: &str, value: &str) {
        {
            let mut held = self.0.held.borrow_mut();
            let ui = &mut held.table.ui;
            let number = || crate::calc::casino::js_int(value).unwrap_or(0);
            match name {
                "code" => ui.join_code = value.to_uppercase(),
                "name" => ui.form.name = value.to_owned(),
                "max" => ui.form.max_players = number(),
                "blind" => ui.form.small_blind = number(),
                "buyin" => ui.form.buy_in = number(),
                "privacy" => ui.form.unlisted = value == "1",
                "bet" => ui.bet = value.to_owned(),
                "raise" => ui.raise = value.to_owned(),
                _ => return,
            }
        }
        self.draw();
    }

    /// By the clock: the countdowns, the lobby's asking, and a hub that has stopped answering.
    pub fn tick(&self) {
        if self.0.over.get() {
            return;
        }
        let stopped = self.0.socket.borrow().as_ref().is_some_and(Socket::over);
        let ask = {
            let mut held = self.0.held.borrow_mut();
            let status = held.table.store.text("connectionStatus");
            if stopped && status != "connected" && status != "error" {
                held.table.store.set("connectionStatus", "error");
            }
            let lobby = !held.table.seated();
            let due = lobby && (!held.lobby || now() - held.asked >= LOBBY_MS);
            held.lobby = lobby;
            if due {
                held.asked = now();
            }
            due
        };
        if ask {
            self.emit("list_rooms", &Value::Null);
        }
        self.draw();
    }

    pub fn draw(&self) {
        if self.0.over.get() {
            return;
        }
        let coins = (self.0.coins)();
        let html = {
            let mut held = self.0.held.borrow_mut();
            let Held { table, clocks, .. } = &mut *held;
            let time = clocks.time(table, now());
            table.view(coins, &time)
        };
        morph(&self.0.host, &html);
        wheel::spin(&self.0.host);
    }

    /// Gets up and hangs up, as leaving the table does.
    pub fn leave(&self) {
        if self.0.over.replace(true) {
            return;
        }
        self.emit("leave_room", &Value::Null);
        if let Some(socket) = self.0.socket.borrow_mut().take() {
            socket.stop();
        }
    }
}

/// The invite has served: left in the address, a reload would pull a player back into a room they walked out of.
fn drop_invite() {
    let Ok(history) = window().history() else { return };
    let Ok(href) = window().location().href() else { return };
    let Ok(url) = web_sys::Url::new(&href) else { return };
    url.search_params().delete("lobby");
    let state = history.state().unwrap_or(wasm_bindgen::JsValue::NULL);
    let _ = history.replace_state_with_url(&state, "", Some(&url.href()));
}
