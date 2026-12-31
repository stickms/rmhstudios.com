//! What a player can ask for, and the keys for it. Keys are named by their place (`KeyboardEvent.code`); `Mouse1` to
//! `Mouse5` are the buttons, as Source counts them, and `MWheelUp` and `MWheelDown` the wheel.

use tf2_hud::json::Any;

use crate::{Game, words};

words!(Action {
    // Held: a `+command` of the engine's.
    Forward = "forward",
    Back = "back",
    MoveLeft = "moveleft",
    MoveRight = "moveright",
    Jump = "jump",
    Duck = "duck",
    Attack = "attack",
    Attack2 = "attack2",
    Attack3 = "attack3",
    Reload = "reload",
    Use = "use",
    Speed = "speed",
    Walk = "walk",
    Zoom = "zoom",
    ShowScores = "showscores",
    Inspect = "inspect",
    // Asked for once.
    Slot1 = "slot1",
    Slot2 = "slot2",
    Slot3 = "slot3",
    Slot4 = "slot4",
    Slot5 = "slot5",
    Slot6 = "slot6",
    Slot7 = "slot7",
    Slot8 = "slot8",
    Slot9 = "slot9",
    LastInv = "lastinv",
    InvNext = "invnext",
    InvPrev = "invprev",
    Say = "say",
    SayTeam = "say_team",
    VoiceMenu1 = "voice_menu_1",
    VoiceMenu2 = "voice_menu_2",
    VoiceMenu3 = "voice_menu_3",
    Medic = "medic",
    ChangeClass = "changeclass",
    ChangeTeam = "changeteam",
    Taunt = "taunt",
    DropItem = "dropitem",
    LastDisguise = "lastdisguise",
    Flashlight = "flashlight",
    Menu = "menu",
    // Through a menu, by a pad or a finger.
    MenuUp = "menu_up",
    MenuDown = "menu_down",
    MenuLeft = "menu_left",
    MenuRight = "menu_right",
    MenuAccept = "menu_accept",
    MenuBack = "menu_back",
});

use Action::*;

impl Action {
    pub fn is_held(self) -> bool {
        self <= Inspect
    }
    /// Escape opens the menu whatever the keys are, and in a menu they are always the same.
    pub fn is_fixed(self) -> bool {
        self >= Menu
    }
    /// The number of a weapon's slot. 0 is none.
    pub fn slot(self) -> i32 {
        if (Slot1..=Slot9).contains(&self) { self as i32 - Slot1 as i32 + 1 } else { 0 }
    }
}

/// The keys of actions, each with two at most, in the order they are kept: a key of several does them in that order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Keybinds(pub Vec<(Action, Vec<String>)>);

pub const MOST_KEYS: usize = 2;

type Keys = &'static [(Action, &'static str)];

const COMMON: Keys = &[
    (Forward, "KeyW"),
    (Back, "KeyS"),
    (MoveLeft, "KeyA"),
    (MoveRight, "KeyD"),
    (Jump, "Space"),
    (Duck, "ControlLeft"),
    (Attack, "Mouse1"),
    (Attack2, "Mouse2"),
    (Menu, "Escape"),
];
// As each game's `config_default.cfg` has them.
const TF2: Keys = &[
    (Attack3, "Mouse3"),
    (Reload, "KeyR"),
    (Medic, "KeyE"),
    (Slot1, "Digit1"),
    (Slot2, "Digit2"),
    (Slot3, "Digit3"),
    (Slot4, "Digit4"),
    (Slot5, "Digit5"),
    (Slot6, "Digit6"),
    (Slot7, "Digit7"),
    (Slot8, "Digit8"),
    (Slot9, "Digit9"),
    (LastInv, "KeyQ"),
    (InvPrev, "MWheelUp"),
    (InvNext, "MWheelDown"),
    (ShowScores, "Tab"),
    (Say, "KeyY"),
    (SayTeam, "KeyU"),
    (VoiceMenu1, "KeyZ"),
    (VoiceMenu2, "KeyX"),
    (VoiceMenu3, "KeyC"),
    (ChangeClass, "Comma"),
    (ChangeTeam, "Period"),
    (Taunt, "KeyG"),
    (Inspect, "KeyF"),
    (DropItem, "KeyL"),
    (LastDisguise, "KeyB"),
];
const HL2: Keys = &[
    (Reload, "KeyR"),
    (Use, "KeyE"),
    (Speed, "ShiftLeft"),
    (Walk, "AltLeft"),
    (Zoom, "KeyZ"),
    (Flashlight, "KeyF"),
    (Slot1, "Digit1"),
    (Slot2, "Digit2"),
    (Slot3, "Digit3"),
    (Slot4, "Digit4"),
    (Slot5, "Digit5"),
    (Slot6, "Digit6"),
    (LastInv, "KeyQ"),
    (InvPrev, "MWheelUp"),
    (InvNext, "MWheelDown"),
];
const PORTAL: Keys = &[(Use, "KeyE"), (Walk, "AltLeft")];
const CSGO: Keys = &[
    (Reload, "KeyR"),
    (Use, "KeyE"),
    (Speed, "ShiftLeft"),
    (Slot1, "Digit1"),
    (Slot2, "Digit2"),
    (Slot3, "Digit3"),
    (Slot4, "Digit4"),
    (Slot5, "Digit5"),
    (LastInv, "KeyQ"),
    (InvPrev, "MWheelUp"),
    (InvNext, "MWheelDown"),
    (ShowScores, "Tab"),
    (Say, "KeyY"),
    (SayTeam, "KeyU"),
    (Inspect, "KeyF"),
    (DropItem, "KeyG"),
];

fn own_keys(game: Game) -> Keys {
    match game {
        Game::Tf2 => TF2,
        Game::Hl2 => HL2,
        Game::Portal => PORTAL,
        Game::Csgo => CSGO,
    }
}

/// The actions a player can give a key, in the order the list of keys has them.
pub fn bindable(game: Game) -> Vec<Action> {
    let first = COMMON.iter().map(|(action, _)| *action).filter(|action| !action.is_fixed());
    let mut all: Vec<_> = first.chain(own_keys(game).iter().map(|(action, _)| *action)).collect();
    // CS:GO's list begins with walking.
    if game == Game::Csgo {
        all.retain(|action| *action != Speed);
        all.insert(8, Speed);
    }
    all
}

/// As `KeyboardEvent.code` can be, so that nothing else is kept.
fn is_code(text: &str) -> bool {
    (1..=24).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Keybinds {
    pub fn usual(game: Game) -> Self {
        let all = COMMON.iter().chain(own_keys(game));
        Self(all.map(|(action, key)| (*action, vec![(*key).to_owned()])).collect())
    }

    /// What was kept, without what cannot be. Actions nobody can give a key keep those of `usual`.
    pub(crate) fn of(raw: &[(String, Any)], usual: &Self) -> Self {
        let mut out = Self::default();
        for (name, keys) in raw {
            let (Some(action), Some(keys)) = (Action::read(name), keys.list()) else { continue };
            let keys = keys.iter().filter_map(Any::text).filter(|key| is_code(key)).map(str::to_owned);
            let keys: Vec<_> = keys.take(MOST_KEYS).collect();
            if !keys.is_empty() {
                out.set(action, keys);
            }
        }
        out.set(Menu, usual.keys(Menu).to_vec());
        out
    }

    pub(crate) fn to_json(&self) -> Any {
        Any::Map(self.0.iter().map(|(action, keys)| (action.word().to_owned(), keys.as_slice().into())).collect())
    }

    pub fn keys(&self, action: Action) -> &[String] {
        self.0.iter().find(|(had, _)| *had == action).map_or(&[], |(_, keys)| keys)
    }
    pub fn set(&mut self, action: Action, keys: Vec<String>) {
        match self.0.iter_mut().find(|(had, _)| *had == action) {
            Some((_, had)) => *had = keys,
            None => self.0.push((action, keys)),
        }
    }

    /// What a key does.
    pub fn actions<'a>(&'a self, code: &'a str) -> impl Iterator<Item = Action> + 'a {
        self.0.iter().flat_map(move |(action, keys)| keys.iter().filter(move |key| *key == code).map(|_| *action))
    }

    /// Gives `action` the key as its first, and takes it from any other (Source's `bind`).
    pub fn bind(&mut self, action: Action, code: &str) {
        for (_, keys) in &mut self.0 {
            keys.retain(|key| key != code);
        }
        self.0.retain(|(_, keys)| !keys.is_empty());
        let had = self.keys(action).iter().take(MOST_KEYS - 1).cloned();
        let keys = std::iter::once(code.to_owned()).chain(had).collect();
        self.set(action, keys);
    }
    pub fn unbind(&mut self, action: Action) {
        self.0.retain(|(had, _)| *had != action);
    }
}

/// `MouseEvent.button` as a key.
pub fn mouse_code(button: u32) -> String {
    let number = match button {
        0 => 1,
        1 => 3,
        2 => 2,
        other => other + 1,
    };
    ["Mouse", &number.to_string()].concat()
}

/// A key as it is written on a keyboard, and as the game writes it.
pub fn key_label(code: &str) -> String {
    let short = |start: &str, is: fn(&u8) -> bool| {
        let rest = code.strip_prefix(start)?;
        (rest.len() == 1 && rest.as_bytes().iter().all(is)).then_some(rest)
    };
    if let Some(letter) = short("Key", u8::is_ascii_uppercase).or_else(|| short("Digit", u8::is_ascii_digit)) {
        return letter.to_owned();
    }
    if let Some(digit) = short("Numpad", u8::is_ascii_digit) {
        return ["KP_", digit].concat();
    }
    match code {
        "ControlLeft" => "CTRL",
        "ControlRight" => "RCTRL",
        "ShiftLeft" => "SHIFT",
        "ShiftRight" => "RSHIFT",
        "AltLeft" => "ALT",
        "AltRight" => "RALT",
        "Escape" => "ESC",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "Semicolon" => ";",
        "Quote" => "'",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backquote" => "`",
        "Minus" => "-",
        "Equal" => "=",
        "ArrowUp" => "UPARROW",
        "ArrowDown" => "DOWNARROW",
        "ArrowLeft" => "LEFTARROW",
        "ArrowRight" => "RIGHTARROW",
        other => return other.to_uppercase(),
    }
    .to_owned()
}
