//! The casino's tables (`features/casino/`): what the hub has said (`store`), what the reader has in hand (`Ui`), what is
//! on screen and what a press sends. Nothing here decides an outcome: cards, turns, results and balances are only ever
//! what the hub said. `casino-traces.json` holds it to the React screens (`scripts/web-rs/__tests__`).

mod baccarat;
mod blackjack;
pub mod clock;
mod holdem;
pub mod lock;
pub mod outside;
pub mod plinko;
pub mod roulette;
pub mod store;
pub mod view;

#[cfg(test)]
mod tests;

use serde_json::{Value, json};

use self::store::Store;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Game {
    Blackjack,
    Holdem,
    Baccarat,
    Roulette,
}

impl Game {
    pub fn of(id: &str) -> Option<Self> {
        match id {
            "blackjack" => Some(Self::Blackjack),
            "holdem" => Some(Self::Holdem),
            "baccarat" => Some(Self::Baccarat),
            "roulette" => Some(Self::Roulette),
            _ => None,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Blackjack => "blackjack",
            Self::Holdem => "holdem",
            Self::Baccarat => "baccarat",
            Self::Roulette => "roulette",
        }
    }

    /// The start of its events' names (`engine/<game>/events.ts`).
    pub fn prefix(self) -> &'static str {
        match self {
            Self::Blackjack => "bj",
            Self::Holdem => "holdem",
            Self::Baccarat => "bacc",
            Self::Roulette => "rl",
        }
    }

    /// The hub holds a seat through a mid-round drop, and `JOIN_ROOM` hands it back. Hold'em's is cashed out the moment
    /// the socket goes, so asking again would be a new buy-in (`engine/table-client.ts`).
    pub fn rejoins(self) -> bool {
        self != Self::Holdem
    }
}

/// An event to send, without its game's prefix.
pub type Sent = (&'static str, Value);

/// The room-creating form (`useState` of each lobby).
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub name: String,
    pub max_players: i64,
    pub small_blind: i64,
    pub buy_in: i64,
    pub unlisted: bool,
}

impl Default for Form {
    fn default() -> Self {
        Self { name: String::new(), max_players: 6, small_blind: 5, buy_in: 200, unlisted: false }
    }
}

/// The components' own state.
#[derive(Clone, Debug, PartialEq)]
pub struct Ui {
    pub join_code: String,
    pub creating: bool,
    pub form: Form,
    /// Blackjack's bet field.
    pub bet: String,
    pub chip: i64,
    /// Baccarat's bets of this round, as pressed.
    pub local: [i64; 7],
    pub raise: String,
    pub showing: [bool; 2],
    pub stats: bool,
}

impl Default for Ui {
    fn default() -> Self {
        Self {
            join_code: String::new(),
            creating: false,
            form: Form::default(),
            bet: "5".into(),
            chip: 5,
            local: [0; 7],
            raise: String::new(),
            showing: [false; 2],
            stats: false,
        }
    }
}

/// What runs by the clock. All empty is a screen before its first effect, as a server render draws React's.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Time {
    /// Seconds of betting left.
    pub betting: Option<i64>,
    /// Seconds of the turn left.
    pub turn: Option<i64>,
    pub insurance: Option<i64>,
    /// Seconds to the next hand.
    pub results: Option<i64>,
    /// Cards flip and totals follow them.
    pub live: bool,
}

#[derive(Clone)]
pub struct Table {
    pub game: Game,
    pub store: Store,
    pub ui: Ui,
}

impl Table {
    pub fn new(game: Game) -> Self {
        Self { game, store: Store::new(game), ui: Ui::default() }
    }

    /// Whether the room is on screen and not the lobby.
    pub fn seated(&self) -> bool {
        self.store.text("viewMode") != "lobby" && self.store.get("roomInfo").is_object()
    }

    /// An event of the hub, without the prefix.
    pub fn heard(&mut self, name: &str, data: &Value) {
        let (seated, phase) = (self.seated(), self.phase().to_owned());
        self.store.heard(name, data);
        // The lobby and the room are each mounted anew.
        if seated != self.seated() {
            self.ui = Ui::default();
        }
        let now = self.phase().to_owned();
        if now != phase {
            if self.game == Game::Baccarat && now == "betting" {
                self.ui.local = [0; 7];
            }
            if self.game == Game::Holdem && now != "results" {
                self.ui.showing = [false; 2];
            }
        }
    }

    pub fn phase(&self) -> &str {
        self.store.text(if self.game == Game::Holdem { "phase" } else { "tablePhase" })
    }

    /// The signed-in player's seat, `null` when there is none.
    pub fn mine(&self) -> &Value {
        self.seat(self.store.get("myUserId").as_str())
    }

    pub fn seat(&self, user: Option<&str>) -> &Value {
        let found = user.and_then(|user| self.store.list("players").iter().find(|p| p["userId"] == user));
        found.unwrap_or(&Value::Null)
    }

    /// What the press of `act` sends, with what it changes here. Call it only for a button that is on screen and not
    /// disabled.
    pub fn press(&mut self, act: &str, coins: i64) -> Vec<Sent> {
        let (act, arg) = act.split_once(':').unwrap_or((act, ""));
        match act {
            "join" => vec![("join_room", json!({ "roomId": arg }))],
            "join-code" => {
                let code = self.ui.join_code.trim().to_uppercase();
                if code.is_empty() {
                    return Vec::new();
                }
                self.ui.join_code.clear();
                vec![("join_room", json!({ "joinCode": code }))]
            }
            "create-open" => {
                self.ui.creating = true;
                Vec::new()
            }
            "create-cancel" => {
                self.ui.creating = false;
                Vec::new()
            }
            "create" => self.create(coins),
            "refresh" => vec![("list_rooms", Value::Null)],
            "leave" => vec![("leave_room", Value::Null)],
            "stats" => {
                self.ui.stats = !self.ui.stats;
                Vec::new()
            }
            _ => match self.game {
                Game::Blackjack => blackjack::press(self, act, arg, coins),
                Game::Holdem => holdem::press(self, act, arg),
                Game::Baccarat => baccarat::press(self, act, arg, coins),
                Game::Roulette => roulette::press(self, act, arg, coins),
            },
        }
    }

    fn create(&mut self, coins: i64) -> Vec<Sent> {
        let form = &self.ui.form;
        let holdem = self.game == Game::Holdem;
        if holdem && coins < form.buy_in {
            return Vec::new();
        }
        let mut body = json!({
            "maxPlayers": form.max_players,
            "privacy": if form.unlisted { "unlisted" } else { "public" },
        });
        if holdem {
            body["smallBlind"] = form.small_blind.into();
            body["buyIn"] = form.buy_in.into();
        }
        let name = form.name.trim();
        if !name.is_empty() {
            body["name"] = name.into();
        }
        self.ui.creating = false;
        self.ui.form.name.clear();
        vec![("create_room", body)]
    }

    /// The whole table: connecting, lobby or room.
    pub fn view(&self, coins: i64, time: &Time) -> String {
        view::game(self, coins, time)
    }
}

/// `parseInt(text, 10)`: the whole number a text begins with. None where JavaScript says `NaN`.
pub fn js_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (negative, digits) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.strip_prefix('+').unwrap_or(text)),
    };
    let mut value: Option<i64> = None;
    for digit in digits.chars().map_while(|c| c.to_digit(10)) {
        value = Some(value.unwrap_or(0).saturating_mul(10).saturating_add(i64::from(digit)));
    }
    value.map(|v| if negative { -v } else { v })
}
