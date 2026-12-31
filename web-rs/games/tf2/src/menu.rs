//! The page's own menu: a class, how hard the bots are, what is carried, and the rooms. What was chosen is kept in the
//! browser.

use crate::rooms::ROOM_NAME;
use crate::{CLASSES, LEVELS, Msg, Tf2, t};
use kit::{Cx, Html, Start, act, html};
use serde::{Deserialize, Serialize};
use source_play::files::GameMap;
use std::collections::BTreeMap;
use tf2_play::Room;
use tf2_play::rooms::Session;

const KEPT: &str = "tf2:menu";
/// `Tf2Lobby.tsx`'s own key, a bare string.
const NAME_KEPT: &str = "rmh:tf2-game:name";
const NAME_MAX: usize = 32;
const PASSWORD_MAX: usize = 32;
/// `TF2_LIMITS`.
const MIN_PLAYERS: usize = 2;
const MAX_BOTS: usize = 23;
const P2P_MAX_PLAYERS: usize = 12;

#[derive(Clone, Serialize, Deserialize)]
pub struct Choice {
    pub class: String,
    pub level: usize,
    /// By class word, by slot: the item, where it is not the stock one.
    #[serde(default)]
    pub loadouts: BTreeMap<String, BTreeMap<String, i32>>,
    /// By class word, by slot: the paint of what is there.
    #[serde(default)]
    pub paints: BTreeMap<String, BTreeMap<String, i32>>,
    /// Bots of a match of this page's own.
    #[serde(default = "usual_bots")]
    pub bots: usize,
    #[serde(default)]
    pub hosting: Hosting,
    /// Who plays; empty for the account's name. Kept under its own key.
    #[serde(skip)]
    pub name: String,
}

fn usual_bots() -> usize {
    11
}

/// A hosted room (`HostGameCard.tsx`). The password is not kept.
#[derive(Clone, Serialize, Deserialize)]
pub struct Hosting {
    /// Empty for "<name>’s server".
    pub name: String,
    pub players: usize,
    pub bots: usize,
    pub private: bool,
    #[serde(skip)]
    pub password: String,
}

impl Default for Hosting {
    fn default() -> Self {
        Self { name: String::new(), players: P2P_MAX_PLAYERS, bots: 6, private: false, password: String::new() }
    }
}

#[derive(Serialize, Deserialize)]
pub enum Setting {
    Name(String),
    Bots(String),
    RoomName(String),
    Players(String),
    RoomBots(String),
    Private,
    Password(String),
}

impl Default for Choice {
    fn default() -> Self {
        Self {
            class: "soldier".to_owned(),
            level: 1,
            loadouts: BTreeMap::new(),
            paints: BTreeMap::new(),
            bots: usual_bots(),
            hosting: Hosting::default(),
            name: String::new(),
        }
    }
}

impl Choice {
    pub fn read(start: &Start) -> Self {
        let mut choice: Self = start.read(KEPT).and_then(|text| kit::json::read(&text)).unwrap_or_default();
        choice.level = choice.level.min(LEVELS.len() - 1);
        if !CLASSES.iter().any(|(word, _)| *word == choice.class) {
            choice.class = Self::default().class;
        }
        choice.name = start.read(NAME_KEPT).unwrap_or_default();
        choice
    }

    pub fn keep(&self, cx: &mut Cx<Msg>) {
        cx.store_json(KEPT, self);
    }
}

pub const BUTTON: &str = "min-h-11 rounded border px-4 py-2";
pub const ON: &str = "border-amber-400 bg-amber-900 font-bold";
pub const OFF: &str = "border-stone-500 bg-stone-800";

pub fn class_name(word: &str) -> &'static str {
    let (t, at) = (t(), CLASSES.iter().position(|(had, _)| *had == word).unwrap_or(0));
    let (key, name) = [
        ("class_scout", CLASSES[0].1),
        ("class_soldier", CLASSES[1].1),
        ("class_pyro", CLASSES[2].1),
        ("class_demoman", CLASSES[3].1),
        ("class_heavy", CLASSES[4].1),
        ("class_engineer", CLASSES[5].1),
        ("class_medic", CLASSES[6].1),
        ("class_sniper", CLASSES[7].1),
        ("class_spy", CLASSES[8].1),
    ][at];
    t.s(key, name)
}

/// The maps the menu offers: the published ones but the HUD editor's `itemtest`.
pub fn maps() -> impl Iterator<Item = &'static GameMap> {
    source_play::files::maps(source_play::Game::Tf2).iter().filter(|map| map.name != "itemtest")
}

fn level_name(at: usize) -> &'static str {
    let t = t();
    match at {
        0 => t.s("bots_easy", LEVELS[0]),
        1 => t.s("bots_normal", LEVELS[1]),
        2 => t.s("bots_hard", LEVELS[2]),
        _ => t.s("bots_expert", LEVELS[3]),
    }
}

pub fn choice_button(msg: &Msg, chosen: bool, label: &str) -> Html {
    html! {
        button type="button" aria-pressed=(if chosen { "true" } else { "false" })
            class={ (BUTTON) " " (if chosen { ON } else { OFF }) } data-do=(act(msg)) {
            @if chosen { "✓ " } (label)
        }
    }
}

/// A number as a field gives it, within its bounds.
fn count(text: &str, low: usize, high: usize, had: usize) -> usize {
    text.trim().parse().map_or(had, |n: usize| n.clamp(low, high))
}

fn number(label: &str, value: usize, low: usize, high: usize, msg: &Msg) -> Html {
    html! {
        label class="flex items-center gap-2" {
            span class="w-28" { (label) }
            input type="number" min=(low) max=(high) value=(value) class={ "min-h-11 w-24 rounded border px-2 " (OFF) }
                data-change=(act(msg));
        }
    }
}

impl Tf2 {
    pub(crate) fn set(&mut self, setting: Setting, cx: &mut Cx<Msg>) {
        let choice = &mut self.choice;
        match setting {
            Setting::Name(text) => {
                choice.name = text.chars().take(NAME_MAX).collect();
                cx.store(NAME_KEPT, choice.name.trim());
                return;
            }
            Setting::Bots(text) => choice.bots = count(&text, 0, MAX_BOTS, choice.bots),
            Setting::RoomName(text) => choice.hosting.name = text.chars().take(ROOM_NAME).collect(),
            Setting::Players(text) => {
                choice.hosting.players = count(&text, MIN_PLAYERS, P2P_MAX_PLAYERS, choice.hosting.players);
            }
            Setting::RoomBots(text) => choice.hosting.bots = count(&text, 0, MAX_BOTS, choice.hosting.bots),
            Setting::Private => choice.hosting.private = !choice.hosting.private,
            Setting::Password(text) => choice.hosting.password = text.chars().take(PASSWORD_MAX).collect(),
        }
        choice.keep(cx);
    }

    /// What the others call this player.
    pub(crate) fn player_name(&self) -> String {
        let typed = self.choice.name.trim();
        if typed.is_empty() { self.name.clone() } else { typed.to_owned() }
    }

    /// The room with what the menu says of it.
    pub(crate) fn settled(&self, mut room: Room) -> Room {
        room.player = self.player_name();
        if self.rooms.session == Session::Offline {
            room.bots = self.choice.bots.min(MAX_BOTS);
            room.players = (room.bots + 1).max(MIN_PLAYERS);
        } else {
            room.players = self.choice.hosting.players.clamp(MIN_PLAYERS, P2P_MAX_PLAYERS);
            room.bots = self.choice.hosting.bots.min(room.players - 1);
        }
        room
    }

    /// The form of a room of one's own.
    pub(crate) fn hosting_view(&self) -> Html {
        let (t, hosting) = (t(), &self.choice.hosting);
        let usual =
            t.with("play_room_default_name", "{{name}}’s server", &[("name", &self.player_name())]).into_owned();
        let field = "min-h-11 min-w-0 flex-1 rounded border border-stone-500 bg-stone-900 px-3";
        html! {
            label class="flex items-center gap-2" {
                span class="w-28" { (t.s("play_room_name", "Server name")) }
                input class=(field) value=(hosting.name) maxlength=(ROOM_NAME) placeholder=(usual)
                    data-input=(act(&Msg::Set(Setting::RoomName("$value".into()))));
            }
            (number(t.s("play_max_players", "Max players"), hosting.players, MIN_PLAYERS, P2P_MAX_PLAYERS,
                &Msg::Set(Setting::Players("$value".into()))))
            (number(t.s("play_bots", "Bots"), hosting.bots, 0, hosting.players.saturating_sub(1),
                &Msg::Set(Setting::RoomBots("$value".into()))))
            label class="flex items-center gap-2" {
                span class="w-28" { (t.s("browser_password", "Password")) }
                input type="password" autocomplete="off" class=(field) value=(hosting.password) maxlength=(PASSWORD_MAX)
                    data-input=(act(&Msg::Set(Setting::Password("$value".into()))));
            }
            (choice_button(&Msg::Set(Setting::Private), hosting.private, t.s("play_private", "Private (join by code only)")))
        }
    }

    pub(crate) fn menu_view(&self) -> Html {
        let t = t();
        html! {
            div class="mx-auto flex max-w-xl flex-col gap-4 p-6 text-stone-100" {
                a href="/tf2" class={ (BUTTON) " " (OFF) " self-start" } { (t.s("rs_back", "Back")) }
                h1 class="text-3xl font-bold" { "Team Fortress 2" }
                p { (t.s("rs_about", "A match against bots.")) }
                label class="flex items-center gap-2" {
                    span class="w-28" { (t.s("play_name", "Your name")) }
                    input class={ "min-h-11 min-w-0 flex-1 rounded border px-3 " (OFF) } value=(self.choice.name)
                        maxlength=(NAME_MAX) placeholder=(self.name)
                        data-input=(act(&Msg::Set(Setting::Name("$value".into()))));
                }
                h2 class="text-lg font-bold" { (t.s("rs_class", "Class")) }
                div class="flex flex-wrap gap-2" {
                    @for (word, _) in CLASSES {
                        (choice_button(&Msg::Class(word.to_owned()), self.choice.class == word, class_name(word)))
                    }
                }
                (self.loadout_view())
                label class="flex items-center gap-2" {
                    span class="w-28 text-lg font-bold" { (t.s("play_map", "Map")) }
                    select class={ "min-h-11 min-w-0 flex-1 rounded border px-2 " (OFF) }
                        data-change=(act(&Msg::Map("$value".into()))) {
                        @for map in maps() {
                            option value=(map.name) selected[self.map == map.name] { (map.title) }
                        }
                    }
                }
                h2 class="text-lg font-bold" { (t.s("rs_bots", "Bots")) }
                (number(t.s("play_bots", "Bots"), self.choice.bots, 0, MAX_BOTS, &Msg::Set(Setting::Bots("$value".into()))))
                div class="flex flex-wrap gap-2" {
                    @for at in 0..LEVELS.len() {
                        (choice_button(&Msg::Level(at), self.choice.level == at, level_name(at)))
                    }
                }
                button type="button" class={ (BUTTON) " " (ON) " text-xl" } data-go data-do=(act(&Msg::Go)) { (t.s("rs_play", "Play")) }
                (self.rooms_view())
            }
        }
    }
}
