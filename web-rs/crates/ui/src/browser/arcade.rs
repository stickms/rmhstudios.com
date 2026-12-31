//! `/arcade` in the browser (`pages/arcade.rs`): the drawer of a narrow window, the time left, claiming a reward and
//! the party (`hooks/useParty.ts`, `components/party/PartyBar.tsx`, `components/groupcall/VoiceRoomBanner.tsx`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{Element, Event, HtmlElement, KeyboardEvent, MessageEvent};

use super::dom::{self, Listener, all, esc, find, on, set_attr};
use super::menu;
use super::socket::{Auth, Heard, Socket};
use super::{api, listen, session, tab_badge};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast::{self, Kind, Toast};
use crate::ui::button::{DEFAULT_SM, GHOST_ICON_SM};

/// The games a party can be queued for (`PartyBar.tsx`); the hub refuses one that cannot take a party yet.
const GAMES: [(&str, &str); 5] = [
    ("rmhbox", "RMH Box"),
    ("synapse-storm", "Synapse Storm"),
    ("holdem", "Hold'em"),
    ("kowloon-knockout", "Kowloon Knockout"),
    ("gabriels-horn", "Gabriel's Horn"),
];
/// The most people a voice room holds (`lib/groupcall/events.ts`).
const ROOM_MAX: usize = 8;

pub fn attach() {
    let Ok(Some(root)) = document().query_selector("[data-arcade]") else { return };
    drawer(&root);
    clock(&root);
    // The command palette, as on React's page: the frame that opens it elsewhere is the site's.
    listen(&window(), "keydown", false, |event| {
        let key = event.unchecked_ref::<KeyboardEvent>();
        if (key.ctrl_key() || key.meta_key()) && !key.alt_key() && key.key().eq_ignore_ascii_case("k") {
            event.prevent_default();
            super::palette();
        }
    });
    if let Some(member) = root.get_attribute("data-member") {
        session::keep(member);
        tab_badge::attach();
        claims(&root);
        party(&root);
    }
}

// ---- The drawer ------------------------------------------------------------------------------------------------------

fn drawer(root: &Element) {
    let (Some(drawer), Some(burger)) =
        (find::<Element>(root, "#stm-drawer"), find::<HtmlElement>(root, "[data-act=menu]"))
    else {
        return;
    };
    let set = {
        let (drawer, burger) = (drawer.clone(), burger.clone());
        move |open: bool| {
            set_attr(&drawer, "data-open", Some(if open { "true" } else { "false" }));
            set_attr(&drawer, "inert", (!open).then_some(""));
            set_attr(&burger, "aria-expanded", Some(if open { "true" } else { "false" }));
            let page = document().document_element().and_then(|at| at.dyn_into::<HtmlElement>().ok());
            if let Some(style) = page.map(|page| page.style()) {
                let _ = match open {
                    true => style.set_property("overflow", "hidden"),
                    false => style.remove_property("overflow").map(drop),
                };
            }
            if open && let Some(first) = find::<HtmlElement>(&drawer, ".stm-drawer-panel > a") {
                let _ = first.focus();
            }
        }
    };
    let is_open = {
        let drawer = drawer.clone();
        move || drawer.get_attribute("data-open").as_deref() == Some("true")
    };
    listen(root, "click", false, {
        let (set, is_open, burger) = (set.clone(), is_open.clone(), burger.clone());
        move |event| match dom::act(&event).as_deref() {
            Some("menu") => set(!is_open()),
            Some("shut") => set(false),
            Some("close") => {
                set(false);
                let _ = burger.focus();
            }
            _ => {}
        }
    });
    listen(&window(), "keydown", false, {
        let (set, is_open) = (set.clone(), is_open);
        move |event| {
            if is_open() && event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
                set(false);
                let _ = burger.focus();
            }
        }
    });
    // Back from another page, the drawer is as shut as that page's would be.
    listen(&window(), "pageshow", false, move |_| set(false));
}

// ---- The clock -------------------------------------------------------------------------------------------------------

fn two(n: u64) -> String {
    let n = n.to_string();
    if n.len() < 2 { ["0", &n].concat() } else { n }
}

/// The time to the next UTC midnight, when the challenges change, once a second.
fn clock(root: &Element) {
    let Some(at) = find::<Element>(root, "[data-clock]") else { return };
    let tick = move || {
        let day = 86_400_000.0;
        let left = ((day - js_sys::Date::now() % day) / 1000.0).max(0.0) as u64;
        let time = [two(left / 3600), two(left % 3600 / 60), two(left % 60)].join(":");
        at.set_text_content(Some(&time));
    };
    tick();
    let _ = set_interval_with_handle(tick, Duration::from_secs(1));
}

// ---- Claiming --------------------------------------------------------------------------------------------------------

#[derive(Deserialize)]
struct Reward {
    xp: Option<i64>,
    coins: Option<i64>,
}

fn claims(root: &Element) {
    let page = root.clone();
    listen(root, "click", false, move |event| {
        if dom::act(&event).as_deref() != Some("claim") {
            return;
        }
        let pressed = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("[data-act=claim]").ok()?);
        let Some(button) = pressed else { return };
        let Some(id) = button.get_attribute("data-id") else { return };
        set_attr(&button, "disabled", Some(""));
        set_attr(&button, "aria-busy", Some("true"));
        let page = page.clone();
        leptos::task::spawn_local(async move {
            let t = use_t("site");
            match api::send::<Reward>("POST", "/api/arcade/claim", &json!({ "challengeId": id })).await {
                Ok(won) => {
                    let coins = won.coins.unwrap_or(0);
                    let words = t
                        .count(
                            "arcade-claimed-v2",
                            "Reward claimed: {{xp}} XP and {{coins}} coin.",
                            "Reward claimed: {{xp}} XP and {{coins}} coins.",
                            usize::try_from(coins).unwrap_or_default(),
                        )
                        .replace("{{xp}}", &won.xp.unwrap_or(0).to_string())
                        .replace("{{coins}}", &coins.to_string());
                    toast::success(words);
                    redraw(&page).await;
                }
                Err(error) => {
                    let failed = || t.s("arcade-claim-failed", "Could not claim reward").to_owned();
                    toast::error(error.message.unwrap_or_else(failed));
                }
            }
            let _ = button.remove_attribute("disabled");
            let _ = button.remove_attribute("aria-busy");
        });
    });
}

/// Takes what the claim changed from the page as the server draws it now.
async fn redraw(page: &Element) {
    let Some(fresh) = dom::served("/arcade").await else {
        let _ = window().location().reload();
        return;
    };
    let swap = |selector: &str| {
        let new = fresh.query_selector(selector).ok().flatten();
        if let (Some(old), Some(new)) = (find::<Element>(page, selector), new) {
            old.set_inner_html(&new.inner_html());
        }
    };
    swap("[data-done]");
    swap("[data-streak]");
    for card in all::<Element>(page, "[data-challenge]") {
        let Some(id) = card.get_attribute("data-challenge") else { continue };
        // The progress and the action; the art stays, so that no picture loads again.
        let own = ["[data-challenge=\"", &id, "\"] "].concat();
        for part in [".stm-arc-act", ".stm-ach-progress"] {
            let new = fresh.query_selector(&[&own, part].concat()).ok().flatten();
            if let (Some(old), Some(new)) = (find::<Element>(&card, part), new) {
                old.set_inner_html(&new.inner_html());
            }
        }
        let claimed = fresh.query_selector(&[&own, "[data-claimed]"].concat()).ok().flatten().is_some();
        if let Some(article) = find::<Element>(&card, ".stm-arc-card") {
            set_attr(&article, "data-claimed", claimed.then_some("true"));
        }
    }
}

// ---- The party -------------------------------------------------------------------------------------------------------

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    name: Option<String>,
    image: Option<String>,
    #[serde(default)]
    is_leader: bool,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Party {
    id: String,
    members: Vec<Member>,
    max_size: usize,
}

struct Bar {
    place: Element,
    socket: Option<Socket>,
    connected: bool,
    /// What was asked for before the hub was there, sent when it is.
    waiting: Vec<(&'static str, Value)>,
    party: Option<Party>,
    /// The voice room of the party, once the hub has said (`gcall:active`).
    room: Option<Value>,
    menu: Option<(Element, menu::Open, Listener)>,
}

thread_local!(static BAR: RefCell<Option<Bar>> = const { RefCell::new(None) });

fn with<T>(run: impl FnOnce(&mut Bar) -> T) -> Option<T> {
    BAR.with_borrow_mut(|bar| bar.as_mut().map(run))
}

fn emit(name: &'static str, data: Value) {
    with(|bar| match &bar.socket {
        Some(socket) if bar.connected => drop(socket.emit(name, &data)),
        Some(_) => bar.waiting.push((name, data)),
        None => {}
    });
}

fn hub() -> Option<Socket> {
    let body = dom::body()?;
    let origin = body.get_attribute("data-hub")?;
    let protocol = body.get_attribute("data-hub-protocol")?;
    // The session's token, never a user id: the hub derives the user from it.
    let auth: Auth = Box::new(|| {
        Box::pin(async {
            let session = api::get::<Value>("/api/auth/get-session").await.unwrap_or_default();
            let token = session["session"]["token"].clone();
            Map::from_iter(token.is_string().then(|| ("token".into(), token)))
        })
    });
    Some(Socket::open(&origin, "/socket/?hub=party", protocol, auth, heard))
}

fn heard(socket: &Socket, what: Heard) {
    match what {
        Heard::Connected { .. } => {
            let waiting = with(|bar| {
                bar.connected = true;
                std::mem::take(&mut bar.waiting)
            });
            for (name, data) in waiting.unwrap_or_default() {
                socket.emit(name, &data);
            }
        }
        // The hub drops a member whose socket goes, so a party shown without one may be no more.
        Heard::Lost => {
            with(|bar| bar.connected = false);
            take(None);
        }
        Heard::Event(name, data) => match name.as_str() {
            "party:state" => take(Party::deserialize(&data).ok()),
            "party:disbanded" => take(None),
            "party:invited" => invited(&data),
            "party:ticket" => join_game(&data),
            "party:error" => {
                if let Some(message) = data["message"].as_str().filter(|m| !m.is_empty()) {
                    toast::error(message);
                }
            }
            _ => {}
        },
    }
}

fn invited(data: &Value) {
    let from = data["from"]["name"].as_str().unwrap_or("Someone");
    let party = data["partyId"].clone();
    // React says this one in English.
    Toast::new(Kind::Plain, [from, " invited you to a party"].concat())
        .action("Join", move || emit("party:accept", json!({ "partyId": party })))
        .show();
}

/// Goes to the queued game with its ticket in the history's state, as the router carries it: never in the address.
fn join_game(ticket: &Value) {
    let Some(game) = ticket["game"].as_str() else { return };
    if !GAMES.iter().any(|(id, _)| *id == game) {
        return;
    }
    toast::success(["Joining ", game, "…"].concat());
    let key = js_sys::Math::random().to_string();
    let state = json!({ "partyTicket": ticket, "__TSR_key": key, "key": key, "__TSR_index": 0 });
    let Ok(state) = js_sys::JSON::parse(&state.to_string()) else { return };
    let path = ["/", game].concat();
    let pushed = window().history().and_then(|h| h.push_state_with_url(&state, "", Some(&path)));
    if pushed.is_ok() {
        // The state outlives the load.
        let _ = window().location().reload();
    }
}

fn take(party: Option<Party>) {
    let asked = with(|bar| {
        let new = party.as_ref().map(|p| &p.id) != bar.party.as_ref().map(|p| &p.id);
        if new {
            bar.room = None;
        }
        bar.party = party;
        new && bar.party.is_some()
    });
    show();
    if asked == Some(true) {
        look_up(0);
    }
}

/// Asks the calls of this document (`browser/call`) about the party's voice room, as a framed page would. They connect
/// when the page is idle, so it is asked until there is an answer.
fn look_up(tries: u32) {
    let Some(Some(id)) = with(|bar| bar.room.is_none().then(|| bar.party.as_ref().map(|p| p.id.clone())).flatten())
    else {
        return;
    };
    tell(&json!({ "type": "rmh:room-lookup", "origin": "party", "originId": id }));
    if tries < 8 {
        set_timeout(move || look_up(tries + 1), Duration::from_millis(1500));
    }
}

/// A message to this window.
fn tell(message: &Value) {
    let Ok(message) = js_sys::JSON::parse(&message.to_string()) else { return };
    if let Ok(own) = window().location().origin() {
        let _ = window().post_message(&message, &own);
    }
}

fn face(member: &Member) -> String {
    let title = member.name.as_deref().map(|name| [r#" title=""#, &esc(name), "\""].concat()).unwrap_or_default();
    let picture = match member.image.as_deref().filter(|image| !image.is_empty()) {
        Some(src) => [
            r#"<img src=""#,
            &esc(src),
            r#"" alt="" class="rounded-full object-cover ring-2 ring-site-bg" style="width:30px;height:30px">"#,
        ]
        .concat(),
        None => {
            let initial = member.name.as_deref().and_then(|n| n.trim().chars().next()).unwrap_or('?');
            [
                r#"<span aria-hidden="true" class="grid place-items-center rounded-full bg-site-surface-hover text-xs font-semibold text-site-text-muted ring-2 ring-site-bg" style="width:30px;height:30px">"#,
                &esc(&initial.to_uppercase().to_string()),
                "</span>",
            ]
            .concat()
        }
    };
    let crown = if member.is_leader {
        markup(Icon::Crown, "absolute -right-1 -top-1 h-3.5 w-3.5 text-site-warning")
    } else {
        String::new()
    };
    [r#"<span class="relative inline-flex""#, &title, ">", &picture, &crown, "</span>"].concat()
}

fn button(act: &str, class: &str, size: &str, inside: &str, attrs: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="default" data-size=""#,
        size,
        r#"" class=""#,
        &esc(class),
        r#"" data-act=""#,
        act,
        "\"",
        attrs,
        ">",
        inside,
        "</button>",
    ]
    .concat()
}

fn voice(room: &Value) -> String {
    let t = use_t("c-groupcall");
    let title = esc(t.s("voice-room", "Voice room"));
    let id = room["callId"].as_str();
    let count = room["participantCount"].as_u64().and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
    let full = count >= ROOM_MAX;
    let line = match id {
        None => t.s("voice-room-empty", "No one is talking yet").to_owned(),
        Some(_) if full => t
            .count(
                "room-full",
                "This call is full — it holds up to {{max}} person.",
                "This call is full — it holds up to {{max}} people.",
                ROOM_MAX,
            )
            .replace("{{max}}", &ROOM_MAX.to_string()),
        Some(_) => t.count("participants", "{{count}} person", "{{count}} people", count).into_owned(),
    };
    let faces: String = room["participants"]
        .as_array()
        .into_iter()
        .flatten()
        .take(4)
        .map(|p| crate::avatar::html(p["image"].as_str(), "", 24, "ring-2 ring-site-bg"))
        .collect();
    let faces = if faces.is_empty() {
        faces
    } else {
        [r#"<div class="flex -space-x-2" aria-hidden="true">"#, &faces, "</div>"].concat()
    };
    let action = match id {
        Some(_) if full => button("voice-join", DEFAULT_SM, "sm", &esc(t.s("join-voice", "Join voice")), " disabled"),
        Some(_) => button("voice-join", DEFAULT_SM, "sm", &esc(t.s("join-voice", "Join voice")), ""),
        None => button("voice-start", DEFAULT_SM, "sm", &esc(t.s("start-voice", "Start voice")), ""),
    };
    [
        r#"<section class="flex flex-wrap items-center gap-3 min-w-0" aria-label=""#,
        &title,
        "\">",
        &markup(Icon::Volume2, "h-4 w-4 shrink-0 text-site-accent"),
        r#"<div class="min-w-0 flex-1"><p class="truncate text-sm font-semibold text-site-text">"#,
        &title,
        r#"</p><p class="truncate text-xs text-site-text-muted">"#,
        &esc(&line),
        "</p></div>",
        &faces,
        &action,
        "</section>",
    ]
    .concat()
}

fn show() {
    shut();
    with(|bar| {
        let t = use_t("site");
        let html = match &bar.party {
            None => button(
                "party-start",
                DEFAULT_SM,
                "sm",
                &(markup(Icon::UserPlus, "h-4 w-4") + &esc(t.s("party-start", "Start a party"))),
                "",
            ),
            Some(party) => {
                let faces: String = party.members.iter().map(face).collect();
                let choose = button(
                    "party-choose",
                    DEFAULT_SM,
                    "sm",
                    &(markup(Icon::Gamepad2, "h-4 w-4") + &esc(t.s("party-choose-game", "Choose game"))),
                    r#" aria-haspopup="menu" aria-expanded="false""#,
                );
                let leave = esc(t.s("party-leave", "Leave party"));
                let attrs = [r#" aria-label=""#, &leave, r#"" title=""#, &leave, "\""].concat();
                [
                    r#"<div class="flex -space-x-2">"#,
                    &faces,
                    r#"</div><span class="px-2 text-xs text-site-text-muted">"#,
                    &party.members.len().to_string(),
                    "/",
                    &party.max_size.to_string(),
                    "</span>",
                    &bar.room.as_ref().map(voice).unwrap_or_default(),
                    r#"<div class="relative">"#,
                    &choose,
                    "</div>",
                    &button("party-leave", GHOST_ICON_SM, "icon-sm", &markup(Icon::LogOut, ""), &attrs),
                ]
                .concat()
            }
        };
        // The keyboard stays on the control it was on, or on the first one.
        let active = document().active_element().filter(|at| bar.place.contains(Some(at)));
        let had = active.and_then(|at| at.get_attribute("data-act"));
        bar.place.set_inner_html(&html);
        if let Some(act) = had {
            let same = find::<HtmlElement>(&bar.place, &["[data-act=", &act, "]"].concat());
            if let Some(element) = same.or_else(|| find::<HtmlElement>(&bar.place, "button")) {
                let _ = element.focus();
            }
        }
    });
}

fn shut() {
    let Some(Some((panel, open, clicks))) = with(|bar| bar.menu.take()) else { return };
    panel.remove();
    drop(open);
    // It may be the listener that is running.
    set_timeout(move || drop(clicks), Duration::ZERO);
    if let Some(Ok(Some(trigger))) = with(|bar| bar.place.query_selector("[data-act=party-choose]")) {
        set_attr(&trigger, "aria-expanded", Some("false"));
    }
}

fn choose(trigger: &Element) {
    if with(|bar| bar.menu.is_some()) == Some(true) {
        return shut();
    }
    let t = use_t("site");
    let title = esc(t.s("party-games", "Party games"));
    let close = esc(t.s("close", "Close"));
    let rows: String = GAMES
        .iter()
        .map(|(id, name)| {
            [
                r#"<button type="button" data-menu-item="" data-slot="menu-item" data-tone="default" role="menuitem" tabindex="-1" data-act=""#,
                id,
                r#"" class="relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 rounded-none px-3 py-2 text-start text-sm outline-none transition-colors duration-(--m1) ease-[ease] hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle text-site-text">"#,
                &markup(Icon::Gamepad2, "h-4 w-4 shrink-0 text-site-text-muted"),
                r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#,
                &esc(name),
                "</span></button>",
            ]
            .concat()
        })
        .collect();
    let html = [
        r#"<div role="menu" aria-label=""#,
        &title,
        r#"" tabindex="-1" data-slot="anchored-menu" data-side="bottom" data-align="start" data-motion="pop" data-state="open" class="anchored-menu surface-overlay py-1.5 w-52" style="top:0;left:0;visibility:hidden">"#,
        r#"<div class="flex items-center justify-between gap-2 px-3 py-2"><span class="text-xs font-semibold text-site-text-muted">"#,
        &title,
        r#"</span><button type="button" data-slot="button" data-variant="ghost" data-size="icon-xs" data-act="x" aria-label=""#,
        &close,
        r#"" class="relative inline-flex shrink-0 items-center justify-center rounded-site text-site-text hover:bg-site-bg-subtle size-7 pointer-coarse:size-11">"#,
        &markup(Icon::X, "size-3"),
        "</button></div>",
        &rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html) else { return };
    let clicks = on(&panel, "click", |event: Event| {
        let Some(act) = dom::act(&event) else { return };
        if let Some((id, _)) = GAMES.iter().find(|(id, _)| *id == act) {
            emit("party:queue", json!({ "game": id }));
        }
        shut();
    });
    let options = menu::Options { side: Side::Bottom, align: Align::Start, over: None, focus: true };
    let held = menu::open(
        panel.clone().unchecked_into(),
        trigger.clone(),
        options,
        Rc::new(|| {
            // After the event that asked is over: this may drop the listener that heard it.
            set_timeout(shut, Duration::ZERO);
        }),
    );
    set_attr(trigger, "aria-expanded", Some("true"));
    with(|bar| bar.menu = Some((panel, held, clicks)));
}

fn party(root: &Element) {
    let Some(place) = find::<Element>(root, "[data-party]") else { return };
    BAR.set(Some(Bar {
        place: place.clone(),
        socket: None,
        connected: false,
        waiting: Vec::new(),
        party: None,
        room: None,
        menu: None,
    }));
    let socket = hub();
    with(|bar| bar.socket = socket);
    listen(&place, "click", false, |event| {
        let pressed = event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("[data-act]").ok()?);
        let Some(button) = pressed else { return };
        match button.get_attribute("data-act").as_deref() {
            Some("party-start") => emit("party:create", json!({})),
            Some("party-leave") => emit("party:leave", json!({})),
            Some("party-choose") => choose(&button),
            Some("voice-start") => {
                if let Some(Some(id)) = with(|bar| bar.party.as_ref().map(|p| p.id.clone())) {
                    tell(&json!({ "type": "rmh:group-start", "origin": "party", "originId": id }));
                }
            }
            Some("voice-join") => {
                if let Some(Some(id)) = with(|bar| bar.room.as_ref().map(|r| r["callId"].clone())) {
                    tell(&json!({ "type": "rmh:group-join", "callId": id }));
                }
            }
            _ => {}
        }
    });
    listen(&window(), "message", false, |event| {
        let event = event.unchecked_into::<MessageEvent>();
        if !window().location().origin().is_ok_and(|own| own == event.origin()) {
            return;
        }
        let data: JsValue = event.data();
        let text = js_sys::JSON::stringify(&data).ok().and_then(|text| text.as_string()).unwrap_or_default();
        let message: Value = serde_json::from_str(&text).unwrap_or_default();
        if message["type"] != "rmh:room" {
            return;
        }
        let room = message["payload"].clone();
        let ours = with(|bar| {
            let ours = bar.party.as_ref().is_some_and(|p| room["originId"].as_str() == Some(&p.id));
            if ours {
                bar.room = Some(room.clone());
            }
            ours
        });
        if ours == Some(true) {
            show();
        }
    });
}
