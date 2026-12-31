//! What the coin games share in the browser: the balance, a redraw that keeps what has not changed, and the client of
//! the four live tables (`features/casino/engine/table-client.ts`) with their lobby and room head. Each game is a part
//! of its own (`lazy.rs`) and says only what its table speaks and shows.
//!
//! A table's whole state is one JSON value, as its hub sends it: `status`, `rooms`, `room`, `t` (the table itself),
//! `ui` (what the reader has chosen) and `error`. Every change draws the table anew and [`morph`] writes the
//! difference, so what has not changed keeps its element: a typed field, the focus, a card that has been turned over.

pub mod baccarat;
pub mod blackjack;
mod cards;
pub mod holdem;
pub mod plinko;
pub mod roulette;
pub mod watch;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, HtmlInputElement, HtmlSelectElement, Node};

use super::dom::{find, set_attr};
use super::socket::{Auth, Heard, Socket};
use super::{api, document, listen};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;
use crate::ui::button::{Size, Variant};

/// How long a hub's refusal stays on screen.
const ERROR_SHOWN: Duration = Duration::from_secs(3);

/// The place on the page of the game `id`, once.
pub fn root(id: &str) -> Option<Element> {
    document().query_selector(&format!(r#".cs[data-casino="{id}"]"#)).ok().flatten()
}

/// The balance as the page's head shows it.
pub fn coins() -> i64 {
    document()
        .query_selector(".dep-balance")
        .ok()
        .flatten()
        .and_then(|b| b.get_attribute("data-coins")?.parse().ok())
        .unwrap_or_default()
}

pub fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or_default()
}

pub fn int(value: &Value, name: &str) -> i64 {
    value[name].as_i64().unwrap_or_default()
}

pub fn list<'a>(value: &'a Value, name: &str) -> &'a [Value] {
    value[name].as_array().map(Vec::as_slice).unwrap_or_default()
}

/// A button of the kit. `class` adds to the kit's.
pub fn button(variant: Variant, class: &str, extra: &str, label: &str) -> String {
    format!(
        r#"<button type="button" data-slot="button" data-variant="{}" data-size="default" class="{} {class}" {extra}><span data-slot="button-label" class="contents">{label}</span></button>"#,
        variant.name(),
        variant.class(Size::Default),
    )
}

/// A button that does `act` when pressed.
pub fn act(act: &str, label: &str, variant: Variant, disabled: bool) -> String {
    let off = if disabled { " disabled" } else { "" };
    button(variant, "", &format!(r#"data-cs="{act}"{off}"#), &esc(label))
}

/// A line of the table's quiet words.
pub fn said(words: &str) -> String {
    format!(r#"<p class="cs-said">{}</p>"#, esc(words))
}

fn matches(old: &Node, new: &Node) -> bool {
    if old.node_type() != new.node_type() {
        return false;
    }
    match (old.dyn_ref::<Element>(), new.dyn_ref::<Element>()) {
        (Some(a), Some(b)) => a.tag_name() == b.tag_name() && a.get_attribute("data-k") == b.get_attribute("data-k"),
        _ => true,
    }
}

fn names(element: &Element) -> Vec<String> {
    element.get_attribute_names().iter().filter_map(|n| n.as_string()).collect()
}

fn sync(old: &Node, new: &Node) {
    let (Some(a), Some(b)) = (old.dyn_ref::<Element>(), new.dyn_ref::<Element>()) else {
        if old.text_content() != new.text_content() {
            old.set_text_content(new.text_content().as_deref());
        }
        return;
    };
    for name in names(b) {
        let value = b.get_attribute(&name);
        if a.get_attribute(&name) != value {
            set_attr(a, &name, value.as_deref());
        }
    }
    for name in names(a) {
        if !b.has_attribute(&name) {
            set_attr(a, &name, None);
        }
    }
    children(old, new);
}

fn children(old: &Node, new: &Node) {
    let mut at = old.first_child();
    let mut next = new.first_child();
    while let Some(fresh) = next {
        next = fresh.next_sibling();
        // The same element where it was, or one with the same key further on.
        let mut found = at.clone();
        let keyed = fresh.dyn_ref::<Element>().is_some_and(|e| e.has_attribute("data-k"));
        while keyed && found.as_ref().is_some_and(|n| !matches(n, &fresh)) {
            found = found.and_then(|n| n.next_sibling());
        }
        match found.filter(|n| matches(n, &fresh)) {
            Some(kept) => {
                if at.as_ref().is_some_and(|a| a.is_same_node(Some(&kept))) {
                    at = kept.next_sibling();
                } else {
                    let _ = old.insert_before(&kept, at.as_ref());
                }
                sync(&kept, &fresh);
            }
            None => {
                let _ = old.insert_before(&fresh, at.as_ref());
            }
        }
    }
    while let Some(stale) = at {
        at = stale.next_sibling();
        let _ = old.remove_child(&stale);
    }
}

/// Makes what is inside `element` read as `html`, changing only what differs.
pub fn morph(element: &Element, html: &str) {
    let Ok(holder) = document().create_element("template") else { return };
    holder.set_inner_html(html);
    children(element, &holder.unchecked_into::<web_sys::HtmlTemplateElement>().content());
}

/// One table's game.
pub struct Spec {
    /// As the address names it.
    pub id: &'static str,
    /// What its events begin with.
    pub prefix: &'static str,
    /// The hub holds a seat through a drop, so the same table is asked for again.
    pub rejoin: bool,
    pub max_seats: u32,
    /// Takes one of the game's own events into the table.
    pub apply: fn(&mut Value, &str, &Value),
    /// The table and what is beside it.
    pub room: fn(&Table) -> (String, String),
    pub act: fn(&Table, &str, &Element),
}

pub struct Table {
    spec: Spec,
    root: Element,
    state: RefCell<Value>,
    socket: RefCell<Option<Socket>>,
    /// Each running countdown: what it counts, and when it ends.
    clocks: RefCell<HashMap<&'static str, (String, f64)>>,
    drawn: RefCell<String>,
    rejoining: Cell<bool>,
    /// The join code of an invite link, until it has been used.
    invite: RefCell<Option<String>>,
    errors: Cell<u32>,
}

impl Table {
    pub fn state(&self) -> std::cell::Ref<'_, Value> {
        self.state.borrow()
    }

    pub fn change(&self, run: impl FnOnce(&mut Value)) {
        run(&mut self.state.borrow_mut());
    }

    pub fn root(&self) -> &Element {
        &self.root
    }

    /// Whether this is the reader's own id.
    pub fn me(&self, id: &str) -> bool {
        super::member().is_some_and(|own| own == id)
    }

    pub fn emit(&self, event: &str, data: Value) {
        let socket = self.socket.borrow().clone();
        if let Some(socket) = socket {
            socket.emit(&[self.spec.prefix, ":", event].concat(), &data);
        }
    }

    /// The seconds left of the countdown `name`, begun at `from` when `what` changes. None when there is none.
    pub fn clock(&self, name: &'static str, what: Option<String>, from: i64) -> Option<i64> {
        let mut clocks = self.clocks.borrow_mut();
        let Some(what) = what else {
            clocks.remove(name);
            return None;
        };
        let now = js_sys::Date::now();
        let entry = clocks.entry(name).or_insert_with(|| (String::new(), 0.0));
        if entry.0 != what {
            *entry = (what, now + from as f64 * 1000.0);
        }
        Some(((entry.1 - now) / 1000.0).ceil().max(0.0) as i64)
    }

    fn lobby_shown(&self) -> bool {
        self.state().get("room").is_none_or(Value::is_null)
    }

    pub fn draw(&self) {
        let status = text(&self.state(), "status").to_owned();
        let t = use_t("c-rmhcoins");
        let html = match status.as_str() {
            "connecting" => {
                format!(r#"<p class="cs-wait" role="status">{}</p>"#, esc(t.s("connecting", "Connecting...")))
            }
            "error" => format!(
                r#"<p class="cs-wait cs-bad" role="alert">{}</p>"#,
                esc(t.s("failed-to-connect", "Failed to connect. Please try again."))
            ),
            _ if self.lobby_shown() => lobby(self),
            _ => room(self),
        };
        if *self.drawn.borrow() != html {
            morph(&self.root, &html);
            *self.drawn.borrow_mut() = html;
        }
    }

    /// Back to the list of rooms, with nothing kept of the table.
    fn leave_table(&self) {
        self.change(|s| {
            s["room"] = Value::Null;
            s["t"] = json!({});
            s["ui"] = json!({});
        });
        self.clocks.borrow_mut().clear();
    }

    fn back_to_lobby(&self) {
        if !self.lobby_shown() {
            self.leave_table();
        }
        self.emit("list_rooms", Value::Null);
    }

    /// The hub forgot this socket's table on the drop: restore what it allows.
    fn recover(&self) {
        self.rejoining.set(false);
        let id = text(&self.state()["room"], "roomId").to_owned();
        if !id.is_empty() && self.spec.rejoin {
            self.rejoining.set(true);
            self.emit("join_room", json!({ "roomId": id }));
            return;
        }
        self.back_to_lobby();
        // A seated player was cashed out on the drop, and that push went to the dead socket.
        if !id.is_empty() {
            spawn_local(async {
                if let Ok(answer) = api::get::<Value>("/api/coins").await
                    && let Some(coins) = answer["coins"].as_i64()
                {
                    super::predictions::balance(coins);
                }
            });
        }
    }

    fn heard(self: &Rc<Self>, event: &str, data: Value) {
        match event {
            "room_list" => self.change(|s| s["rooms"] = data["rooms"].clone()),
            "room_joined" => {
                self.rejoining.set(false);
                self.change(|s| {
                    // What was half typed in the lobby goes with it.
                    if s["room"].is_null() {
                        s["ui"] = json!({});
                    }
                    s["room"] = data;
                });
            }
            "room_left" => self.leave_table(),
            "room_updated" => self.change(|s| {
                if let (Some(room), Some(new)) = (s["room"].as_object_mut(), data.as_object()) {
                    room.extend(new.clone());
                }
            }),
            "table_state" => self.change(|s| {
                if let (Some(t), Some(new)) = (s["t"].as_object_mut(), data.as_object()) {
                    t.extend(new.clone());
                }
                (self.spec.apply)(&mut s["t"], event, &data);
            }),
            "player_joined" => self.change(|s| {
                let mut players = list(&s["t"], "players").to_vec();
                if !players.iter().any(|p| p["userId"] == data["userId"]) {
                    let mut player = data.clone();
                    // Who sits down is not yet playing hold'em.
                    player["sittingOut"] = true.into();
                    player["status"] = "waiting".into();
                    players.push(player);
                    s["t"]["players"] = players.into();
                }
            }),
            "player_left" => self.change(|s| {
                if let Some(players) = s["t"]["players"].as_array_mut() {
                    players.retain(|p| p["userId"] != data["userId"]);
                }
            }),
            "balance_update" => {
                if let Some(coins) = data["coins"].as_i64() {
                    super::predictions::balance(coins);
                }
            }
            "error" => {
                self.change(|s| s["error"] = data["message"].clone());
                let shown = self.errors.get().wrapping_add(1);
                self.errors.set(shown);
                let table = self.clone();
                set_timeout(
                    move || {
                        if table.errors.get() == shown {
                            table.change(|s| s["error"] = Value::Null);
                            table.draw();
                        }
                    },
                    ERROR_SHOWN,
                );
                // The table did not survive the drop: show the lobby, not a dead table.
                if self.rejoining.replace(false) {
                    self.back_to_lobby();
                }
            }
            _ => self.change(|s| (self.spec.apply)(&mut s["t"], event, &data)),
        }
        self.draw();
    }

    fn click(&self, pressed: &Element) {
        let what = pressed.get_attribute("data-cs").unwrap_or_default();
        match what.as_str() {
            "refresh" => self.emit("list_rooms", Value::Null),
            "open" | "shut" => self.change(|s| s["ui"]["creating"] = (what == "open").into()),
            "join" => {
                if let Some(id) = pressed.get_attribute("data-room") {
                    self.emit("join_room", json!({ "roomId": id }));
                }
            }
            "leave" => self.emit("leave_room", Value::Null),
            "copy" => self.copy(),
            _ => (self.spec.act)(self, &what, pressed),
        }
        self.draw();
    }

    /// The table's invite link to the clipboard.
    fn copy(&self) {
        let code = text(&self.state()["room"], "joinCode").to_owned();
        let link = format!(
            "{}/predictions?tab=games&game={}&lobby={}",
            window().location().origin().unwrap_or_default(),
            self.spec.id,
            String::from(js_sys::encode_uri_component(&code)),
        );
        let done = window().navigator().clipboard().write_text(&link);
        spawn_local(async move {
            let t = use_t("c-ui");
            if wasm_bindgen_futures::JsFuture::from(done).await.is_ok() {
                toast::success(t.s("copied", "Copied"));
            } else {
                crate::islands::dialogs::copy_fallback(t.s("copy-link-manually", "Copy this link"), &link);
            }
        });
    }

    fn typed(&self, target: &Element) {
        let Some(name) = target.get_attribute("name") else { return };
        let value = if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
            if name == "code" {
                let upper = input.value().to_uppercase();
                if upper != input.value() {
                    input.set_value(&upper);
                }
            }
            input.value()
        } else if let Some(select) = target.dyn_ref::<HtmlSelectElement>() {
            select.value()
        } else {
            return;
        };
        self.change(|s| s["ui"][name] = value.into());
        self.draw();
    }

    fn submit(&self, form: &str) {
        let ui = self.state()["ui"].clone();
        match form {
            "code" => {
                let code = text(&ui, "code").trim().to_uppercase();
                if code.is_empty() {
                    return;
                }
                self.emit("join_room", json!({ "joinCode": code }));
                self.clear("code");
            }
            "create" => {
                let number = |name: &str, or: i64| text(&ui, name).parse().unwrap_or(or);
                let privacy = if text(&ui, "privacy") == "unlisted" { "unlisted" } else { "public" };
                let mut room = json!({ "maxPlayers": number("max", 6), "privacy": privacy });
                let name = text(&ui, "name").trim();
                if !name.is_empty() {
                    room["name"] = name.into();
                }
                if self.spec.id == "holdem" {
                    let buy = number("buyin", 200);
                    if coins() < buy {
                        return;
                    }
                    room["smallBlind"] = number("blind", 5).into();
                    room["buyIn"] = buy.into();
                }
                self.emit("create_room", room);
                self.change(|s| s["ui"]["creating"] = false.into());
                self.clear("name");
            }
            _ => {}
        }
        self.draw();
    }

    /// Empties a field, here and in the state.
    pub fn clear(&self, name: &str) {
        if let Some(input) = find::<HtmlInputElement>(&self.root, &format!("[name={name}]")) {
            input.set_value("");
        }
        self.change(|s| s["ui"][name] = "".into());
    }
}

/// The code an invite link carries (`lib/lobby-link.ts`), which leaves the address once read.
fn take_invite() -> Option<String> {
    let location = window().location();
    let search = location.search().ok()?;
    let params = web_sys::UrlSearchParams::new_with_str(&search).ok()?;
    let code = params.get("lobby")?.trim().to_owned();
    params.delete("lobby");
    let rest = String::from(params.to_string());
    let address = [location.pathname().ok()?, "?".to_owned(), rest].concat();
    let history = window().history().ok()?;
    let _ = history.replace_state_with_url(&history.state().unwrap_or(JsValue::NULL), "", Some(&address));
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    (code.len() >= 3
        && code.len() <= 32
        && code.chars().all(word)
        && code.starts_with(|c: char| c.is_ascii_alphanumeric()))
    .then_some(code)
}

async fn token() -> Option<String> {
    let session = api::get::<Value>("/api/auth/get-session").await.ok()?;
    session["session"]["token"].as_str().map(str::to_owned)
}

/// Sits the reader down at the game `spec` speaks, if the page has its place.
pub fn table(spec: Spec) {
    let Some(root) = root(spec.id) else { return };
    let table = Rc::new(Table {
        spec,
        root,
        state: RefCell::new(json!({ "status": "connecting", "rooms": [], "t": {}, "ui": {} })),
        socket: RefCell::default(),
        clocks: RefCell::default(),
        drawn: RefCell::default(),
        rejoining: Cell::new(false),
        invite: RefCell::new(take_invite()),
        errors: Cell::new(0),
    });

    let held = table.clone();
    listen(&table.root, "click", false, move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if let Some(pressed) = target.and_then(|t| t.closest("[data-cs]").ok().flatten()) {
            held.click(&pressed);
        }
    });
    for name in ["input", "change"] {
        let held = table.clone();
        listen(&table.root, name, false, move |event| {
            if let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) {
                held.typed(&target);
            }
        });
    }
    let held = table.clone();
    listen(&table.root, "submit", false, move |event| {
        event.prevent_default();
        let form = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.get_attribute("data-form"));
        held.submit(form.as_deref().unwrap_or_default());
    });
    let held = table.clone();
    listen(&document(), "rmh:coins", false, move |_| held.draw());

    // The page goes: the seat is given up, as React's table does when it unmounts.
    let held = table.clone();
    listen(&window(), "pagehide", false, move |_| {
        held.emit("leave_room", Value::Null);
        held.leave_table();
        if let Some(socket) = held.socket.borrow().as_ref() {
            socket.drop_line();
        }
    });

    let held = table.clone();
    let tick = move || {
        if !held.clocks.borrow().is_empty() {
            held.draw();
        }
    };
    let _ = set_interval_with_handle(tick, Duration::from_millis(250));
    // The open rooms are asked again while they are on screen.
    let held = table.clone();
    let poll = move || {
        if held.lobby_shown() {
            held.emit("list_rooms", Value::Null);
        }
    };
    let _ = set_interval_with_handle(poll, Duration::from_secs(5));

    spawn_local(async move { connect(table).await });
}

async fn connect(table: Rc<Table>) {
    if token().await.is_none() {
        table.change(|s| s["status"] = "error".into());
        table.draw();
        return;
    }
    let body = super::dom::body();
    let attribute = |name: &str| body.as_ref().and_then(|b| b.get_attribute(name));
    let origin = attribute("data-hub").unwrap_or_else(|| window().location().origin().unwrap_or_default());
    let auth: Auth =
        Box::new(|| Box::pin(async { Map::from_iter(token().await.map(|token| ("token".into(), token.into()))) }));
    let held = table.clone();
    let heard = move |socket: &Socket, heard: Heard| match heard {
        Heard::Connected { again } => {
            *held.socket.borrow_mut() = Some(socket.clone());
            held.change(|s| s["status"] = "connected".into());
            if again {
                held.recover();
            } else {
                held.emit("list_rooms", Value::Null);
            }
            if held.lobby_shown()
                && let Some(code) = held.invite.take()
            {
                held.emit("join_room", json!({ "joinCode": code.to_uppercase() }));
            }
            held.draw();
        }
        Heard::Lost => {
            held.change(|s| s["status"] = "lost".into());
            held.draw();
        }
        Heard::Event(name, data) => {
            if let Some(event) = name.strip_prefix(held.spec.prefix).and_then(|n| n.strip_prefix(':')) {
                held.heard(event, data);
            }
        }
    };
    let protocol = attribute("data-hub-protocol").unwrap_or_default();
    let socket = Socket::open(&origin, "/socket/", protocol, auth, heard);
    *table.socket.borrow_mut() = Some(socket);
}

/// Whether the hub is there, said by a shape and a word as well as a colour.
fn dot(table: &Table) -> String {
    if text(&table.state(), "status") == "connected" {
        return r#"<span class="cs-link" role="status"><span class="sr-only">●</span></span>"#.to_owned();
    }
    let word = use_t("c-rmhcoins").s("connecting", "Connecting...");
    format!(r#"<span class="cs-link cs-link--off" role="status">{}</span>"#, esc(word))
}

fn refused(state: &Value) -> String {
    match state["error"].as_str().filter(|e| !e.is_empty()) {
        Some(error) => format!(r#"<p class="cs-said cs-bad" data-k="error" role="alert">{}</p>"#, esc(error)),
        None => String::new(),
    }
}

fn option(value: &str, label: &str, chosen: &str) -> String {
    let on = if value == chosen { " selected" } else { "" };
    format!(r#"<option value="{value}"{on}>{}</option>"#, esc(label))
}

fn field(label: &str, control: &str) -> String {
    format!(r#"<label class="cs-field"><span class="cs-dim">{}</span>{control}</label>"#, esc(label))
}

fn lobby(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let state = table.state();
    let (ui, spec) = (&state["ui"], &table.spec);
    let holdem = spec.id == "holdem";
    let title = match spec.id {
        "blackjack" => t.s("blackjack-rooms", "Blackjack Rooms"),
        "holdem" => t.s("texas-holdem-rooms", "Texas Hold'em Rooms"),
        "baccarat" => t.s("baccarat-rooms", "Baccarat Rooms"),
        _ => t.s("roulette-rooms", "Roulette Rooms"),
    };
    let code = text(ui, "code");
    let code_label = esc(t.s("field-join-code", "Join code"));
    let mut out = format!(
        r#"<div class="cs-lobby" data-k="lobby"><div class="cs-head"><h2>{}</h2>{}</div><form class="cs-line" data-form="code"><input name="code" class="dep-input cs-code" type="text" maxlength="5" autocomplete="off" aria-label="{code_label}" placeholder="{}" value="{}"><button type="submit" data-slot="button" data-variant="default" class="{}"{}>{}</button></form>"#,
        esc(title),
        dot(table),
        esc(t.s("join-code-placeholder", "Join code...")),
        esc(code),
        Variant::Default.class(Size::Default),
        if code.trim().is_empty() { " disabled" } else { "" },
        esc(t.s("join", "Join")),
    );
    if ui["creating"] == true {
        let (name_label, hint) = if holdem {
            (t.s("field-table-name", "Table name"), t.s("table-name-placeholder", "Table name (optional)"))
        } else {
            (t.s("field-room-name", "Room name"), t.s("room-name-placeholder", "Room name (optional)"))
        };
        let max = Some(text(ui, "max")).filter(|m| !m.is_empty()).unwrap_or("6");
        let seats: String = (2..=spec.max_seats).map(|n| option(&n.to_string(), &n.to_string(), max)).collect();
        let privacy = text(ui, "privacy");
        let (public, unlisted) = (t.s("privacy-public", "Public"), t.s("privacy-unlisted", "Unlisted"));
        let mut fields = field(
            t.s("max-players", "Max players"),
            &format!(r#"<select name="max" class="dep-input">{seats}</select>"#),
        );
        let mut short = String::new();
        let mut blocked = false;
        if holdem {
            let blind = Some(text(ui, "blind")).filter(|m| !m.is_empty()).unwrap_or("5");
            let blinds: String =
                [1, 5, 10, 25, 50].iter().map(|n| option(&n.to_string(), &format!("{n}/{}", n * 2), blind)).collect();
            fields += &field(
                t.s("small-blind", "Small blind"),
                &format!(r#"<select name="blind" class="dep-input">{blinds}</select>"#),
            );
            let buy: i64 = ui["buyin"].as_str().map_or(200, |b| b.parse().unwrap_or_default());
            fields += &field(
                t.s("buy-in", "Buy-in"),
                &format!(
                    r#"<input name="buyin" class="dep-input" type="number" inputmode="numeric" min="{}" value="{}">"#,
                    blind.parse::<i64>().unwrap_or(5) * 2,
                    esc(ui["buyin"].as_str().unwrap_or("200"))
                ),
            );
            blocked = coins() < buy;
            if blocked {
                let words = t.with("not-enough-coins", "Not enough coins (need {{buyIn}})", &[("buyIn", &buy)]);
                short = format!(r#"<p class="cs-said cs-bad">{}</p>"#, esc(&words));
            }
        }
        fields += &field(
            t.s("privacy", "Privacy"),
            &format!(
                r#"<select name="privacy" class="dep-input">{}{}</select>"#,
                option("public", public, privacy),
                option("unlisted", unlisted, privacy)
            ),
        );
        let make = if holdem { t.s("create-table", "Create Table") } else { t.s("create", "Create") };
        out += &format!(
            r#"<form class="cs-create" data-k="create" data-form="create"><input name="name" class="dep-input" type="text" maxlength="30" aria-label="{}" placeholder="{}" value="{}"><div class="cs-two">{fields}</div>{short}<div class="cs-two"><button type="submit" data-slot="button" data-variant="primary" class="{}"{}>{}</button>{}</div></form>"#,
            esc(name_label),
            esc(hint),
            esc(text(ui, "name")),
            Variant::Primary.class(Size::Default),
            if blocked { " disabled" } else { "" },
            esc(make),
            act("shut", t.s("cancel", "Cancel"), Variant::Default, false),
        );
    } else {
        let make = if holdem { t.s("create-table", "Create Table") } else { t.s("create-room", "Create Room") };
        let again = t.s("refresh-tables", "Refresh");
        out += &format!(
            r#"<div class="cs-line" data-k="open">{}{}</div>"#,
            button(Variant::Primary, "cs-grow", r#"data-cs="open""#, &(markup(Icon::Plus, "size-4") + &esc(make))),
            button(
                Variant::Default,
                "cs-square",
                &format!(r#"data-cs="refresh" aria-label="{}""#, esc(again)),
                &markup(Icon::RefreshCw, "size-4")
            ),
        );
    }
    out += &refused(&state);
    let rooms = list(&state, "rooms");
    if rooms.is_empty() {
        let none = if holdem {
            t.s("no-tables", "No tables yet. Create one to start playing!")
        } else {
            t.s("no-rooms", "No rooms yet. Create one to start playing!")
        };
        out += &format!(r#"<div class="cs-empty" data-k="none"><p>{}</p></div>"#, esc(none));
    } else {
        out += r#"<ul class="cs-rows" data-k="rooms">"#;
        for room in rooms {
            let (players, max) = (int(room, "playerCount"), int(room, "maxPlayers"));
            let under = if holdem {
                format!("{}: {}/{}", esc(t.s("blinds", "Blinds")), int(room, "smallBlind"), int(room, "bigBlind"))
            } else if spec.id == "baccarat" {
                esc(&t.with("hosted-by-baccarat-lobby", "hosted by {{name}}", &[("name", &text(room, "ownerName"))]))
            } else {
                esc(&t.with("hosted-by", "hosted by {{ownerName}}", &[("ownerName", &text(room, "ownerName"))]))
            };
            let playing = if room["inProgress"] == true {
                format!(" <em>{}</em>", esc(t.s("in-progress", "In progress")))
            } else {
                String::new()
            };
            let full = if players >= max { " disabled" } else { "" };
            let id = esc(text(room, "roomId"));
            out += &format!(
                r#"<li data-k="{id}"><button type="button" class="cs-row" data-cs="join" data-room="{id}"{full}><span><bdi class="cs-name">{}</bdi><span class="cs-dim">{under}{playing}</span></span><span class="cs-seats">{}<b dir="ltr">{players}/{max}</b></span></button></li>"#,
                esc(text(room, "name")),
                markup(Icon::Users, "size-4"),
            );
        }
        out += "</ul>";
    }
    out + "</div>"
}

fn room(table: &Table) -> String {
    let t = use_t("c-rmhcoins");
    let (felt, side) = (table.spec.room)(table);
    let state = table.state();
    let room = &state["room"];
    let code = text(room, "joinCode");
    let invite = if code.is_empty() {
        String::new()
    } else {
        let label = esc(t.s("copy-invite-link", "Copy invite link"));
        format!(
            r#"<span class="cs-invite"><span class="cs-dim">{}</span><b dir="ltr">{}</b>{}</span>"#,
            esc(t.s("code-label", "Code:")),
            esc(code),
            button(
                Variant::Ghost,
                "cs-square",
                &format!(r#"data-cs="copy" aria-label="{label}" title="{label}""#),
                &markup(Icon::Link2, "size-4")
            ),
        )
    };
    let blinds = if table.spec.id == "holdem" {
        format!(r#"<span class="cs-dim" dir="ltr">{}/{}</span>"#, int(room, "smallBlind"), int(room, "bigBlind"))
    } else {
        String::new()
    };
    format!(
        r#"<div class="cs-room" data-k="room"><div class="cs-head">{}<h2><bdi>{}</bdi></h2>{invite}{blinds}<span class="cs-dim" dir="ltr">{}/{}</span>{}</div><div class="cs-play"><div class="cs-felt">{felt}</div><div class="cs-side">{side}{}</div></div></div>"#,
        button(
            Variant::Ghost,
            "",
            r#"data-cs="leave""#,
            &format!(r#"<span aria-hidden="true" class="cs-back">←</span> {}"#, esc(t.s("leave", "Leave")))
        ),
        esc(text(room, "name")),
        list(&state["t"], "players").len(),
        int(room, "maxPlayers"),
        dot(table),
        refused(&state),
    )
}

/// The players in the order of their seats.
pub fn seated(t: &Value) -> Vec<&Value> {
    let mut players: Vec<&Value> = list(t, "players").iter().collect();
    players.sort_by_key(|p| int(p, "seatIndex"));
    players
}
