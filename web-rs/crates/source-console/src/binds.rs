//! Keys the console way (`bind <key> <command>`): Source's names for `KeyboardEvent.code`, the commands that are game
//! actions (those live in the settings), and the console's own table for all else.

use std::collections::BTreeMap;

use tf2_client::input::Action;

const NAMED: [(&str, &str); 59] = [
    ("space", "Space"),
    ("tab", "Tab"),
    ("enter", "Enter"),
    ("escape", "Escape"),
    ("backspace", "Backspace"),
    ("capslock", "CapsLock"),
    ("shift", "ShiftLeft"),
    ("rshift", "ShiftRight"),
    ("ctrl", "ControlLeft"),
    ("rctrl", "ControlRight"),
    ("alt", "AltLeft"),
    ("ralt", "AltRight"),
    ("lwin", "MetaLeft"),
    ("rwin", "MetaRight"),
    ("uparrow", "ArrowUp"),
    ("downarrow", "ArrowDown"),
    ("leftarrow", "ArrowLeft"),
    ("rightarrow", "ArrowRight"),
    ("ins", "Insert"),
    ("del", "Delete"),
    ("home", "Home"),
    ("end", "End"),
    ("pgup", "PageUp"),
    ("pgdn", "PageDown"),
    ("pause", "Pause"),
    ("semicolon", "Semicolon"),
    ("'", "Quote"),
    (",", "Comma"),
    (".", "Period"),
    ("/", "Slash"),
    ("\\", "Backslash"),
    ("-", "Minus"),
    ("=", "Equal"),
    ("[", "BracketLeft"),
    ("]", "BracketRight"),
    ("`", "Backquote"),
    ("kp_slash", "NumpadDivide"),
    ("kp_multiply", "NumpadMultiply"),
    ("kp_minus", "NumpadSubtract"),
    ("kp_plus", "NumpadAdd"),
    ("kp_enter", "NumpadEnter"),
    ("kp_del", "NumpadDecimal"),
    ("kp_ins", "Numpad0"),
    ("kp_end", "Numpad1"),
    ("kp_downarrow", "Numpad2"),
    ("kp_pgdn", "Numpad3"),
    ("kp_leftarrow", "Numpad4"),
    ("kp_5", "Numpad5"),
    ("kp_rightarrow", "Numpad6"),
    ("kp_home", "Numpad7"),
    ("kp_uparrow", "Numpad8"),
    ("kp_pgup", "Numpad9"),
    ("mouse1", "Mouse1"),
    ("mouse2", "Mouse2"),
    ("mouse3", "Mouse3"),
    ("mouse4", "Mouse4"),
    ("mouse5", "Mouse5"),
    ("mwheelup", "MWheelUp"),
    ("mwheeldown", "MWheelDown"),
];
fn f_key(digits: &str) -> bool {
    (1..=12).any(|n: u8| digits == n.to_string())
}

pub fn key_code(raw: &str) -> Option<String> {
    let name = raw.to_lowercase();
    if let [c] = name.as_bytes() {
        if c.is_ascii_lowercase() {
            return Some(format!("Key{}", name.to_uppercase()));
        }
        if c.is_ascii_digit() {
            return Some(format!("Digit{name}"));
        }
    }
    if name.strip_prefix('f').is_some_and(f_key) {
        return Some(name.to_uppercase());
    }
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, code)| (*code).to_owned())
}

/// Source's name of a code; None for one the console cannot name.
pub fn key_name(code: &str) -> Option<String> {
    let one = |prefix: &str, ok: fn(&u8) -> bool| {
        code.strip_prefix(prefix).filter(|rest| rest.len() == 1 && rest.bytes().all(|b| ok(&b)))
    };
    if let Some(k) = one("Key", u8::is_ascii_uppercase) {
        return Some(k.to_lowercase());
    }
    if let Some(d) = one("Digit", u8::is_ascii_digit) {
        return Some(d.to_owned());
    }
    if code.strip_prefix('F').is_some_and(f_key) {
        return Some(code.to_lowercase());
    }
    NAMED.iter().find(|(_, c)| *c == code).map(|(name, _)| (*name).to_owned())
}

pub fn key_names() -> Vec<String> {
    let letters = ('a'..='z').map(String::from);
    let digits = (0..10).map(|d| d.to_string());
    let f = (1..=12).map(|f| format!("f{f}"));
    letters.chain(digits).chain(f).chain(NAMED.iter().map(|n| n.0.to_owned())).collect()
}

/// Commands that are game actions, the first of each action its own.
pub const ACTIONS: [(&str, &str); 43] = [
    ("+forward", "forward"),
    ("+back", "back"),
    ("+moveleft", "moveleft"),
    ("+moveright", "moveright"),
    ("+jump", "jump"),
    ("+duck", "duck"),
    ("+attack", "attack"),
    ("+attack2", "attack2"),
    ("+attack3", "attack3"),
    ("+reload", "reload"),
    ("+use", "use"),
    ("+speed", "speed"),
    ("+walk", "walk"),
    ("+zoom", "zoom"),
    ("+showscores", "showscores"),
    ("+score", "showscores"),
    ("+inspect", "inspect"),
    ("slot1", "slot1"),
    ("slot2", "slot2"),
    ("slot3", "slot3"),
    ("slot4", "slot4"),
    ("slot5", "slot5"),
    ("slot6", "slot6"),
    ("slot7", "slot7"),
    ("slot8", "slot8"),
    ("slot9", "slot9"),
    ("lastinv", "lastinv"),
    ("invnext", "invnext"),
    ("invprev", "invprev"),
    ("say", "say"),
    ("messagemode", "say"),
    ("say_team", "say_team"),
    ("messagemode2", "say_team"),
    ("voice_menu_1", "voice_menu_1"),
    ("voice_menu_2", "voice_menu_2"),
    ("voice_menu_3", "voice_menu_3"),
    ("voicemenu 0 0", "medic"),
    ("changeclass", "changeclass"),
    ("changeteam", "changeteam"),
    ("taunt", "taunt"),
    ("dropitem", "dropitem"),
    ("lastdisguise", "lastdisguise"),
    ("impulse 100", "flashlight"),
];

/// The command a bound action shows as.
pub fn action_command(action: Action) -> &'static str {
    ACTIONS.iter().find(|(_, a)| *a == action.word()).map_or_else(|| action.word(), |(command, _)| command)
}

/// The action a command names, its case and spacing as the engine compares them.
pub fn command_action(command: &str) -> Option<Action> {
    let c = command.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    ACTIONS.iter().find(|(name, _)| *name == c).and_then(|(_, a)| Action::read(a))
}

/// The console's own binds: key code to command text.
#[derive(Default)]
pub struct Binds(BTreeMap<String, String>);

impl Binds {
    pub fn get(&self, code: &str) -> Option<&str> {
        self.0.get(code).map(String::as_str)
    }
    pub fn set(&mut self, code: &str, command: &str) {
        self.0.insert(code.to_owned(), command.chars().take(510).collect());
    }
    pub fn remove(&mut self, code: &str) {
        self.0.remove(code);
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// (code, command), by the key's name.
    pub fn entries(&self) -> Vec<(&str, &str)> {
        let mut out: Vec<_> = self.0.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
        out.sort_by_key(|(code, _)| key_name(code).unwrap_or_else(|| (*code).to_owned()));
        out
    }

    /// Lines of config.cfg.
    pub fn config_lines(&self) -> Vec<String> {
        let line = |(code, command): (&str, &str)| {
            key_name(code).map(|name| format!("bind \"{name}\" \"{}\"", command.replace('"', "'")))
        };
        self.entries().into_iter().filter_map(line).collect()
    }
}
