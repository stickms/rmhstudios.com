//! The list of keys in the options, as the game's `scripts/kb_act.lst` has it: a command and its label on each line,
//! and `"blank"` for a title or a rule. A line whose command the game does not have is left out, and a title with
//! nothing under it.

use serde::Serialize;
use tf2_hud::js::{trim, words};
use tf2_hud::kv::Doc;

use crate::Game;
use crate::input::{Action, Keybinds, bindable};

/// Portal has the list of Half-Life 2.
pub fn file(game: Game) -> &'static str {
    match game {
        Game::Tf2 => "scripts/kb_act.lst",
        Game::Csgo => "csgo/scripts/kb_act.lst",
        _ => "hl2/scripts/kb_act.lst",
    }
}

const MOST_LINES: usize = 512;

/// A line of the file: a command, which is None for a title, and the label.
pub type Line = (Option<String>, String);

pub fn read(text: &str) -> Vec<Line> {
    let doc = Doc::read(text);
    let lines = doc.roots().filter(|node| !node.is_block()).filter_map(|node| {
        let (key, label) = (trim(node.key()), trim(node.value()?));
        let is_title = key.eq_ignore_ascii_case("blank");
        let is_rule = is_title && label.bytes().all(|b| b == b'=');
        let line = || ((!is_title).then(|| key.to_owned()), label.to_owned());
        (!key.is_empty() && !label.is_empty() && !is_rule).then(line)
    });
    lines.take(MOST_LINES).collect()
}

/// A command of the console as it is compared: small, with one space at a time.
fn plain(command: &str) -> String {
    words(trim(command)).join(" ").to_lowercase()
}

/// The action that a command of the console is (`config_default.cfg`): to bind it is to set that action's key.
pub fn command_action(command: &str) -> Option<Action> {
    let command = plain(command);
    match command.as_str() {
        "+score" => Some(Action::ShowScores),
        "messagemode" => Some(Action::Say),
        "messagemode2" => Some(Action::SayTeam),
        "voicemenu 0 0" => Some(Action::Medic),
        "impulse 100" => Some(Action::Flashlight),
        // The console has no such commands: a call is a voice menu, and the light is an impulse.
        "medic" | "flashlight" => None,
        _ => match command.strip_prefix('+') {
            Some(held) => Action::read(held).filter(|action| action.is_held()),
            None => Action::read(&command).filter(|action| !action.is_held() && !action.is_fixed()),
        },
    }
}

/// And the action a line of the list is, if a player of the game can give it a key.
pub fn line_action(command: &str, game: Game) -> Option<Action> {
    let action = command_action(command).or_else(|| match plain(command).as_str() {
        "+taunt" => Some(Action::Taunt),
        "+helpme" => Some(Action::Medic),
        "phys_swap" => Some(Action::Attack2),
        _ => None,
    })?;
    bindable(game).contains(&action).then_some(action)
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Row {
    Title {
        id: String,
        label: String,
    },
    Bind {
        id: String,
        action: Action,
        command: String,
        /// None is for our own words.
        label: Option<String>,
    },
}

/// What the list shows. Without the game's it is every action, in the order it has them here.
pub fn rows(game: Game, lines: &[Line]) -> Vec<Row> {
    if !lines.iter().any(|(command, _)| command.is_some()) {
        let own = |action: Action| Row::Bind {
            id: ["a:", action.word()].concat(),
            action,
            command: action.word().to_owned(),
            label: None,
        };
        return bindable(game).into_iter().map(own).collect();
    }
    let mut out = Vec::new();
    let mut title = None;
    for (at, (command, label)) in lines.iter().enumerate() {
        let label = label.clone();
        let Some(command) = command else {
            title = Some(Row::Title { id: ["t:", &at.to_string()].concat(), label });
            continue;
        };
        let Some(action) = line_action(command, game) else { continue };
        out.extend(title.take());
        let id = ["b:", &at.to_string()].concat();
        out.push(Row::Bind { id, action, command: command.clone(), label: Some(label) });
    }
    out
}

/// Escape opens the menu, and the key left of the 1 the console.
pub fn is_reserved(code: &str) -> bool {
    matches!(code, "Escape" | "Backquote")
}

/// Gives `action` the key, and says which actions lost it. None for a key that nothing can have.
pub fn bind(binds: &mut Keybinds, action: Action, code: &str) -> Option<Vec<Action>> {
    if is_reserved(code) {
        return None;
    }
    let had = |(other, keys): &(Action, Vec<String>)| *other != action && keys.iter().any(|key| key == code);
    let lost = binds.0.iter().filter(|bind| had(bind)).map(|(other, _)| *other).collect();
    binds.bind(action, code);
    Some(lost)
}
