//! A game as a Discord Activity. The embedded SDK stays JavaScript (`js/discord.ts`); this is all a game sees of it.
//!
//! How to give a game a Discord mode (`games/rmhbox/src/activity.rs` is the example):
//!
//! 1. In `page.json` list the address in `pages` with `"discord": true`, `"members": false`, `"alone": true`, its
//!    `plain` head (title and description) and, until it was tried inside Discord, `"waits"`. Add `r-discord` to the
//!    namespaces. `play.ts` then gives that page the SDK's script and a head with nothing from another origin. A sheet
//!    that uses Tailwind adds `@source '../kit/src/discord.rs';`, for the classes of the two screens below. The build
//!    needs `VITE_DISCORD_ACTIVITY_CLIENT_ID`, and the hubs' `VITE_..._SOCKET_URL`s for the proxy's mappings.
//! 2. Keep a [`Discord`] in the game and a `#[serde(skip)] Msg::Discord(discord::Event)`. In `new`, on such an address,
//!    call [`connect`]`(cx, Msg::Discord)`; in `update`, pass the event to [`Discord::hear`] and then do what follows
//!    from it (on [`Event::Ready`]: join the hub with [`join_hub`]).
//! 3. In `view`: [`State::Connecting`] shows [`connecting`], [`State::Failed`] shows [`failed`], and
//!    [`State::Ready`] is the game. [`Discord::layout`] is [`PIP`] while the Activity is a small window.
//! 4. Presence is [`set_activity`], when what it says has changed. Links out are [`open_external_link`]: a plain link
//!    does not leave Discord's frame, and a move to a page that is not under `/discord` is sent back to the gateway.
//!
//! There is no site cookie inside Discord, so `Start::user` is None and `cx.join` would be a guest's: who the player is
//! comes from the [`Session`]. A request the game makes to the site's API carries `access_token` where the React one
//! does (in a header or body, never in an address). Never log or store the token.
//!
//! `testing/e2e/discord-activity.mjs` stands in for Discord's frame: add the game's walk to it.
//!
//! In a test nothing reaches Discord: feed events with `Stage::send(Msg::Discord(..))`, and `Stage::commands` has what
//! was asked of it, as `discord:<name>` and its JSON.

use std::borrow::Cow;
use std::fmt;

use maud::{Html, html};
use serde::{Deserialize, Serialize};

#[cfg(not(target_arch = "wasm32"))]
use crate::cx::Effect;
use crate::cx::{Cx, Live};
use crate::json;
use crate::words::use_t;

/// `layout_mode` while the Activity is a small window over something else.
pub const PIP: u8 = 1;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub username: String,
    pub discriminator: String,
    pub avatar: Option<String>,
    pub global_name: Option<String>,
}

impl User {
    /// What Discord calls them: the global name, else the username.
    pub fn name(&self) -> &str {
        self.global_name.as_deref().filter(|name| !name.is_empty()).unwrap_or(&self.username)
    }

    /// Their picture on Discord's CDN (`discordAvatarUrl`): an address to show, never to fetch and keep.
    pub fn avatar_url(&self, size: u32) -> String {
        if let Some(avatar) = self.avatar.as_deref().filter(|a| !a.is_empty()) {
            return format!("https://cdn.discordapp.com/avatars/{}/{avatar}.png?size={size}", self.id);
        }
        // A migrated account (discriminator "0") has its default picture by the id, an old one by the discriminator.
        let old = self.discriminator.parse::<u64>().ok().filter(|_| self.discriminator != "0");
        let index = old.map_or_else(|| (self.id.parse::<u64>().unwrap_or(0) >> 22) % 6, |n| n % 5);
        format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
    }
}

/// What is known once the handshake is done.
#[derive(Clone, Default, Deserialize, PartialEq)]
#[serde(default)]
pub struct Session {
    pub user: User,
    pub access_token: String,
    pub channel_id: Option<String>,
    pub guild_id: Option<String>,
    pub instance_id: String,
    /// The rmhstudios.com account linked to this Discord one.
    pub linked_user_id: Option<String>,
    /// Everyone in this Activity, the player included: only the player until Discord has said.
    pub participants: Vec<User>,
}

/// The token is not written.
impl fmt::Debug for Session {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.debug_struct("Session").field("user", &self.user).field("instance_id", &self.instance_id).finish()
    }
}

impl Session {
    /// The first of the roster is taken for whoever opened the Activity.
    pub fn launcher(&self) -> Option<&User> {
        self.participants.first()
    }

    pub fn is_launcher(&self) -> bool {
        self.launcher().is_none_or(|first| first.id == self.user.id)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    #[default]
    Connecting,
    /// The error's words, in English, as the React page shows them.
    Failed(String),
    Ready(Box<Session>),
}

#[derive(Clone, Debug)]
pub enum Event {
    Ready(Box<Session>),
    Failed(String),
    Participants(Vec<User>),
    Layout(u8),
}

/// The Activity's state: what a game keeps and hands every [`Event`] to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Discord {
    pub state: State,
    pub layout: u8,
}

impl Discord {
    pub fn hear(&mut self, event: Event) {
        match event {
            Event::Ready(session) => self.state = State::Ready(session),
            Event::Failed(error) => self.state = State::Failed(error),
            Event::Participants(all) => {
                if let State::Ready(session) = &mut self.state {
                    session.participants = all;
                }
            }
            Event::Layout(mode) => self.layout = mode,
        }
    }

    pub fn session(&self) -> Option<&Session> {
        match &self.state {
            State::Ready(session) => Some(session),
            _ => None,
        }
    }
}

/// What `js/discord.ts` says, as an event.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn read(name: &str, data: &str) -> Option<Event> {
    Some(match name {
        "ready" => Event::Ready(Box::new(json::read(data)?)),
        "failed" => Event::Failed(data.to_owned()),
        "participants" => Event::Participants(json::read(data)?),
        "layout" => Event::Layout(data.parse().ok()?),
        _ => return None,
    })
}

/// Begins the handshake: ready, the URL mappings, authorize, the token through `/api/discord/token`, authenticate,
/// then the roster and the layout. Once for a page; every event comes to `hear`.
pub fn connect<M: 'static>(cx: &mut Cx<M>, hear: impl Fn(Event) -> M + 'static) {
    #[cfg(target_arch = "wasm32")]
    cx.run(move |send| {
        let heard = std::rc::Rc::new(move |name: &str, data: &str| {
            if let Some(event) = read(name, data) {
                send(hear(event));
            }
        });
        let also = heard.clone();
        if !script::start(Box::new(move |name, data| also(&name, &data))) {
            heard("failed", "The Discord script did not load");
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = hear;
        cx.effects.push(Effect::Command("discord:start".to_owned(), String::new()));
    }
}

fn tell<M: 'static>(cx: &mut Cx<M>, name: &'static str, data: &impl Serialize) {
    let Some(data) = json::write(data) else { return };
    #[cfg(target_arch = "wasm32")]
    cx.run(move |_| script::command(name, &data));
    #[cfg(not(target_arch = "wasm32"))]
    cx.effects.push(Effect::Command(["discord:", name].concat(), data));
}

/// The rich presence (`setActivityStatus`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Presence {
    pub state: Cow<'static, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// How many are in the party and how many it holds.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub party_size: Option<(u32, u32)>,
    /// A whole `https` address.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_label: Option<String>,
}

pub fn set_activity<M: 'static>(cx: &mut Cx<M>, presence: &Presence) {
    tell(cx, "setActivity", presence);
}

/// Asks Discord to open an address outside (it asks the player first).
pub fn open_external_link<M: 'static>(cx: &mut Cx<M>, url: &str) {
    tell(cx, "openExternalLink", &url);
}

pub fn open_invite_dialog<M: 'static>(cx: &mut Cx<M>) {
    tell(cx, "openInviteDialog", &());
}

/// [`Cx::join`] as this Discord player: the hub is given `discordToken`, `channelId`, `guildId` and `instanceId` in the
/// connection's `auth`, which is in no address. The hub verifies the token with Discord.
pub fn join_hub<M: 'static>(cx: &mut Cx<M>, path: &str, session: &Session, hear: impl Fn(Live) -> M + 'static) {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Auth<'a> {
        discord_token: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        channel_id: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        guild_id: Option<&'a str>,
        instance_id: &'a str,
    }
    let auth = Auth {
        discord_token: &session.access_token,
        channel_id: session.channel_id.as_deref(),
        guild_id: session.guild_id.as_deref(),
        instance_id: &session.instance_id,
    };
    if let Some(auth) = json::write(&auth) {
        cx.join_as(path, auth, hear);
    }
}

#[cfg(target_arch = "wasm32")]
mod script {
    use js_sys::{Function, Reflect};
    use wasm_bindgen::prelude::Closure;
    use wasm_bindgen::{JsCast, JsValue};

    fn part(name: &str) -> Option<(JsValue, Function)> {
        let window: JsValue = web_sys::window()?.into();
        let script = Reflect::get(&window, &"__rmhDiscord".into()).ok()?;
        let function = Reflect::get(&script, &name.into()).ok()?.dyn_into().ok()?;
        Some((script, function))
    }

    /// False when the script is not there.
    pub fn start(hear: Box<dyn Fn(String, String)>) -> bool {
        let Some((script, start)) = part("start") else { return false };
        // It is heard of for as long as the page stands.
        let hear = Closure::<dyn Fn(String, String)>::new(hear);
        start.call1(&script, &hear.into_js_value()).is_ok()
    }

    pub fn command(name: &str, data: &str) {
        if let Some((script, command)) = part("command") {
            let _ = command.call2(&script, &name.into(), &data.into());
        }
    }
}

const SCREEN: &str = "min-h-dvh bg-[#1a1a2e] flex items-center justify-center";

/// The screen while Discord is being reached. `announced` gives its words `role="status"`.
pub fn connecting(announced: bool) -> Html {
    let t = use_t("r-discord");
    html! {
        div class=(SCREEN) {
            div class="text-center" {
                div aria-hidden="true" class="w-8 h-8 border-2 border-[#5865f2] border-t-transparent rounded-full animate-spin mx-auto mb-3" {}
                p role=[announced.then_some("status")] class="text-[#b5bac1] text-sm" { (t.s("connecting-to-discord", "Connecting to Discord...")) }
            }
        }
    }
}

/// The screen of a handshake that failed.
pub fn failed(error: &str) -> Html {
    let t = use_t("r-discord");
    html! {
        div class={ "p-4 arrive " (SCREEN) } {
            div class="text-center max-w-sm" {
                svg class="mx-auto mb-3 h-10 w-10 text-[#f23f43]" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                    stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" {
                    path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3" {}
                    path d="M12 9v4" {}
                    path d="M12 17h.01" {}
                }
                h2 class="text-white text-lg font-semibold mb-2" { (t.s("connection-failed", "Connection Failed")) }
                p class="text-[#b5bac1] text-sm mb-4" { (error) }
                p class="text-[#949ba4] text-xs" { (t.s("run-inside-discord-activity", "Make sure you're running this inside a Discord Activity.")) }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_script_says_is_read_and_the_token_is_not_written() {
        let ready = r#"{"user":{"id":"80351110224678912","username":"nelly","discriminator":"0","avatar":null,"global_name":"Nelly"},
            "access_token":"SECRET","channel_id":"1","guild_id":null,"instance_id":"i","linked_user_id":null,"participants":[]}"#;
        let mut discord = Discord::default();
        discord.hear(read("ready", ready).unwrap());
        let session = discord.session().unwrap();
        assert!(session.access_token == "SECRET" && session.is_launcher() && session.user.name() == "Nelly");
        assert!(!format!("{discord:?}").contains("SECRET"));
        // Number(80351110224678912n >> 22n) % 6, as JavaScript says it.
        assert_eq!(session.user.avatar_url(128), "https://cdn.discordapp.com/embed/avatars/5.png");
        discord.hear(read("participants", r#"[{"id":"2"},{"id":"80351110224678912"}]"#).unwrap());
        discord.hear(read("layout", "1").unwrap());
        assert!(!discord.session().unwrap().is_launcher() && discord.layout == PIP);
        assert!(read("layout", "x").is_none() && read("other", "").is_none());
    }
}
