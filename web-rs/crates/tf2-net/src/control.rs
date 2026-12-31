//! The JSON messages between a host and its members. Each side checks all it is sent before it acts on it, and a
//! member's commands go through the checks the hub has for the same commands.

use serde_json::Value;
use source_sim::net::lobby::{self, Arg, ExtraCommand};
use tf2_loadout::loadout::{EffectPlacement, LoadoutEntry, LoadoutSlots, MAX_SEED};

use crate::json::{self, digits, flag, int, list, maybe, number, object, one_of, quoted, text, whole, within};
use crate::wire::{TAG_CONTROL, control};
use crate::words::{
    CHAT_MAX, Goodbye, MAX_PLAYERS, MIN_PLAYERS, NAME_MAX, Path, ROOM_MODES, ROOM_NAME_MAX, USER_ID_MAX,
};

// ── Commands ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// What a player asks of the match besides moving.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// `red`, `blue`, `spectator` or `auto`.
    Team(&'static str),
    /// A class's name, or `random`.
    Class(&'static str),
    Chat {
        text: String,
        team_only: bool,
    },
    /// A line of the voice menus.
    Voice {
        menu: i32,
        item: i32,
    },
    /// A console verb of the game, `build 2 0`.
    Extra(ExtraCommand),
    /// To be checked against the item catalog by the match.
    Loadout {
        class: &'static str,
        slots: LoadoutSlots,
    },
}

const CLASSES: [&str; 9] = ["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"];
const MOST_SLOTS: usize = 60;
const MOST_ITEM: i32 = 1_000_000;

impl Command {
    pub fn read(of: &Value) -> Option<Command> {
        let whole = |n: i64| i32::try_from(n).ok();
        Some(match of.get("kind")?.as_str()? {
            "team" => Command::Team(one_of(of.get("team")?, &lobby::TEAM_CHOICES)?),
            "class" => Command::Class(one_of(of.get("cls")?, &lobby::CLASS_CHOICES)?),
            "voice" => {
                let (menu, item) = lobby::voice(of)?;
                Command::Voice { menu: whole(menu)?, item: whole(item)? }
            }
            "extra" => Command::Extra(lobby::extra_command(of)?),
            "chat" => {
                let line = text(of, "text", CHAT_MAX * 2).filter(|line| !line.is_empty())?;
                Command::Chat { text: line.into(), team_only: maybe(of, "teamOnly", Value::as_bool)? == Some(true) }
            }
            "loadout" => Command::Loadout { class: one_of(of.get("cls")?, &CLASSES)?, slots: slots(of.get("slots")?)? },
            _ => return None,
        })
    }

    pub fn json(&self) -> String {
        match self {
            Command::Team(team) => object().text("kind", "team").text("team", team),
            Command::Class(class) => object().text("kind", "class").text("cls", class),
            Command::Chat { text, team_only } => {
                object().text("kind", "chat").text("text", text).flag("teamOnly", *team_only)
            }
            Command::Voice { menu, item } => object().text("kind", "voice").number("menu", *menu).number("item", *item),
            Command::Extra(extra) => {
                let args = extra.args.iter().map(|arg| match arg {
                    Arg::Num(n) => digits(*n),
                    Arg::Str(s) => quoted(s),
                    Arg::Bool(b) => b.to_string(),
                });
                object().text("kind", "extra").text("command", &extra.command).raw("args", &list(args))
            }
            Command::Loadout { class, slots } => {
                let all = slots.iter().fold(object(), |all, (slot, entry)| all.raw(slot, &entry_json(entry)));
                object().text("kind", "loadout").text("cls", class).raw("slots", &all.done())
            }
        }
        .done()
    }
}

fn is_slot(key: &str) -> bool {
    // A number as it is written there: no zeros in front.
    let counted = |digits: &str, most: u8| {
        !digits.starts_with('0')
            && digits.bytes().all(|b| b.is_ascii_digit())
            && digits.parse::<u8>().is_ok_and(|n| n >= 1 && n <= most)
    };
    matches!(key, "primary" | "secondary" | "melee" | "building" | "pda" | "pda2" | "action" | "cosmetic")
        && key != "cosmetic"
        || key.strip_prefix("cosmetic").is_some_and(|n| counted(n, 24))
        || key.strip_prefix("taunt").is_some_and(|n| counted(n, 8))
}

fn slots(value: &Value) -> Option<LoadoutSlots> {
    let all = value.as_object()?;
    if all.len() > MOST_SLOTS {
        return None;
    }
    all.iter().map(|(key, value)| is_slot(key).then(|| Some((key.clone(), entry(value)?)))?).collect()
}

fn entry(of: &Value) -> Option<LoadoutEntry> {
    let some = |name, least, most| maybe(of, name, |v| whole(v, f64::from(least), f64::from(most)).map(|n| n as i32));
    let fx = |v: &Value| {
        let part = |name| maybe(v, name, |v| within(v, -2.0, 2.0));
        Some(EffectPlacement {
            x: part("x")?,
            y: part("y")?,
            z: part("z")?,
            s: maybe(v, "s", |v| within(v, 0.25, 4.0))?,
        })
    };
    Some(LoadoutEntry {
        item: int(of, "item", 0, MOST_ITEM)?,
        paint: some("paint", 0, MOST_ITEM)?,
        effect: some("effect", 0, MOST_ITEM)?,
        fx: maybe(of, "fx", fx)?,
        style: some("style", 0, 30)?,
        kit: some("kit", 0, MOST_ITEM)?,
        wear: some("wear", 1, 5)?,
        seed: some("seed", 0, MAX_SEED)?,
        festive: maybe(of, "festive", Value::as_bool)?,
        sheen: some("sheen", 1, 7)?,
        streaker: some("streaker", 2002, 2008)?,
    })
}

fn entry_json(entry: &LoadoutEntry) -> String {
    let part = |name: &'static str| move |of: json::Object, n: i32| of.number(name, n);
    let size = |name: &'static str| move |of: json::Object, n: f64| of.number(name, n);
    object()
        .number("item", entry.item)
        .when(entry.paint, part("paint"))
        .when(entry.effect, part("effect"))
        .when(entry.fx, |of, fx| {
            let fx = object().when(fx.x, size("x")).when(fx.y, size("y")).when(fx.z, size("z")).when(fx.s, size("s"));
            of.raw("fx", &fx.done())
        })
        .when(entry.style, part("style"))
        .when(entry.kit, part("kit"))
        .when(entry.wear, part("wear"))
        .when(entry.seed, part("seed"))
        .when(entry.festive, |of, festive| of.flag("festive", festive))
        .when(entry.sheen, part("sheen"))
        .when(entry.streaker, part("streaker"))
        .done()
}

/// A line of chat as it may be shown: without control characters, and no longer than the game's own.
pub fn clean_chat(raw: &str) -> String {
    let shown: String = raw.chars().filter(|c| !matches!(c, '\0'..='\u{1f}' | '\u{7f}')).collect();
    // Script's idea of a space has the byte order mark in it, Rust's has U+0085.
    let blank = |c: char| (c.is_whitespace() && c != '\u{85}') || c == '\u{feff}';
    json::cut(shown.trim_matches(blank), CHAT_MAX).to_owned()
}

// ── From the host ───────────────────────────────────────────────────────────────────────────────────────────────────

/// What a member needs to start: its seat, the map and the match's clock.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Joined {
    pub code: String,
    pub player_id: i32,
    pub map: String,
    pub mode: String,
    pub name: String,
    pub max_players: i32,
    /// The match's tick when this was said.
    pub server_tick: f64,
    /// Seconds.
    pub tick_interval: f64,
}

impl Joined {
    fn read(of: &Value) -> Option<Joined> {
        Some(Joined {
            code: json::code(of)?,
            player_id: int(of, "playerId", 1, MOST_PLAYER_ID)?,
            map: text(of, "map", 64)?.into(),
            mode: one_of(of.get("mode")?, &ROOM_MODES)?.into(),
            name: text(of, "name", ROOM_NAME_MAX * 2)?.into(),
            max_players: int(of, "maxPlayers", MIN_PLAYERS, MAX_PLAYERS as i32)?,
            server_tick: whole(of.get("serverTick")?, 0.0, json::MOST_WHOLE)?,
            tick_interval: number(of, "tickInterval").filter(|s| *s > 0.0 && *s <= 1.0)?,
        })
    }

    pub fn json(&self) -> String {
        object()
            .text("code", &self.code)
            .number("playerId", self.player_id)
            .text("map", &self.map)
            .text("mode", &self.mode)
            .text("name", &self.name)
            .number("maxPlayers", self.max_players)
            .number("serverTick", self.server_tick)
            .number("tickInterval", self.tick_interval)
            .done()
    }
}

pub const MOST_PLAYER_ID: i32 = 10_000;

/// A line of chat. `from` is 0 for the server itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chat {
    pub from: f64,
    pub name: String,
    pub text: String,
    pub team_only: bool,
    pub team: i32,
    /// Milliseconds of the wall clock.
    pub at: f64,
}

impl Chat {
    fn read(of: &Value) -> Option<Chat> {
        Some(Chat {
            from: whole(of.get("from")?, -json::MOST_WHOLE, json::MOST_WHOLE)?,
            name: text(of, "name", NAME_MAX)?.into(),
            text: text(of, "text", CHAT_MAX * 2)?.into(),
            team_only: flag(of, "teamOnly")?,
            team: int(of, "team", 0, 3)?,
            at: number(of, "at")?,
        })
    }

    pub fn json(&self) -> String {
        object()
            .number("from", self.from)
            .text("name", &self.name)
            .text("text", &self.text)
            .flag("teamOnly", self.team_only)
            .number("team", self.team)
            .number("at", self.at)
            .done()
    }
}

/// How one person is connected, by the entity the scoreboard has them under.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeerRow {
    pub entity: i32,
    pub path: Path,
    /// The host's round trip to them, 0 for the host.
    pub ping_ms: Option<f64>,
    /// The share of their input that is lost, 0 to 1.
    pub loss: Option<f64>,
}

impl PeerRow {
    fn read(of: &Value) -> Option<PeerRow> {
        Some(PeerRow {
            entity: int(of, "entity", 0, 4096)?,
            path: Path::read(of.get("link")?)?,
            ping_ms: maybe(of, "pingMs", |v| within(v, 0.0, 60_000.0))?,
            loss: maybe(of, "loss", |v| within(v, 0.0, 1.0))?,
        })
    }

    pub fn json(&self) -> String {
        object()
            .number("entity", self.entity)
            .text("link", self.path.word())
            .when(self.ping_ms, |of, ms| of.number("pingMs", ms))
            .when(self.loss, |of, loss| of.number("loss", loss))
            .done()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FromHost {
    Joined(Joined),
    Chat(Chat),
    Peers(Vec<PeerRow>),
    Closed(Goodbye),
}

fn body(message: &[u8]) -> Option<Value> {
    let (&TAG_CONTROL, json) = message.split_first()? else { return None };
    json::read(json)
}

impl FromHost {
    /// A control message, with its tag.
    pub fn read(message: &[u8]) -> Option<FromHost> {
        let of = body(message)?;
        Some(match of.get("t")?.as_str()? {
            "joined" => FromHost::Joined(Joined::read(of.get("info")?)?),
            "chat" => FromHost::Chat(Chat::read(of.get("message")?)?),
            "peers" => {
                let rows = of.get("peers")?.as_array().filter(|rows| rows.len() <= MAX_PLAYERS)?;
                FromHost::Peers(rows.iter().map(PeerRow::read).collect::<Option<_>>()?)
            }
            "closed" => FromHost::Closed(Goodbye::read(of.get("reason")?)?),
            _ => return None,
        })
    }

    pub fn write(&self) -> Vec<u8> {
        let json = match self {
            FromHost::Joined(info) => object().text("t", "joined").raw("info", &info.json()),
            FromHost::Chat(message) => object().text("t", "chat").raw("message", &message.json()),
            FromHost::Peers(rows) => object().text("t", "peers").raw("peers", &list(rows.iter().map(PeerRow::json))),
            FromHost::Closed(why) => object().text("t", "closed").text("reason", why.word()),
        };
        control(&json.done())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FromMember {
    Command(Command),
    /// The seat is free at once.
    Leave,
}

impl FromMember {
    pub fn read(message: &[u8]) -> Option<FromMember> {
        let of = body(message)?;
        match of.get("t")?.as_str()? {
            "cmd" => Command::read(of.get("cmd")?).map(FromMember::Command),
            "leave" => Some(FromMember::Leave),
            _ => None,
        }
    }

    pub fn write(&self) -> Vec<u8> {
        control(&match self {
            FromMember::Command(command) => object().text("t", "cmd").raw("cmd", &command.json()).done(),
            FromMember::Leave => object().text("t", "leave").done(),
        })
    }
}

// ── The match ───────────────────────────────────────────────────────────────────────────────────────────────────────

/// Who takes a seat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerInfo {
    pub name: String,
    pub user_id: Option<String>,
    /// Straight to the spectators, with no team menu.
    pub spectate: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerSummary {
    pub id: i32,
    pub entity: Option<i32>,
    pub name: String,
    pub team: i32,
    pub class: i32,
    pub score: f64,
    pub bot: bool,
}

/// The round as the server browser shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Round {
    pub state: String,
    /// Seconds on the clock the HUD shows.
    pub time_left: Option<f64>,
}

/// A match's digest.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Summary {
    pub map: String,
    pub mode: String,
    pub tick: f64,
    pub players: Vec<PlayerSummary>,
    /// RED, BLU.
    pub scores: [f64; 2],
    pub round: Option<Round>,
}

/// A seat that a match started from a checkpoint has for somebody. The checkpoint was made by a stranger.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HeldSeat {
    pub player_id: i32,
    pub user_id: Option<String>,
    pub name: String,
}

impl HeldSeat {
    /// Whether it says what a hub could have said.
    pub(crate) fn is_sound(&self) -> bool {
        (1..=MOST_PLAYER_ID).contains(&self.player_id)
            && self.user_id.as_ref().is_none_or(|id| id.chars().count() <= USER_ID_MAX)
            && self.name.chars().count() <= NAME_MAX
    }
}
