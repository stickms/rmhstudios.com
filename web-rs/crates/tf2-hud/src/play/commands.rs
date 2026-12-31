//! What a click on a button of the HUD does. Its `command` is one of the game's console. Most of the ones in the game's
//! own HUD close a window or open another screen; any other is told, not guessed at.

use crate::js::{number, trim, words};
use crate::state::{Class, Team};

/// Where a team that has been chosen leads.
pub const CLASS_PAGE: &str = "classselect";

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Back,
    /// A page's id.
    Page(&'static str),
    /// Then a class is chosen. None leaves the team as it is.
    Team(Option<Team>),
    Class(Class),
    /// As the file says it.
    Unknown(String),
}

/// `select N` of the class screen, from 1.
const BY_NUMBER: [Class; 9] = [
    Class::Scout,
    Class::Sniper,
    Class::Soldier,
    Class::Demoman,
    Class::Medic,
    Class::Heavy,
    Class::Pyro,
    Class::Spy,
    Class::Engineer,
];

pub fn interpret(command: Option<&str>) -> Action {
    let raw = command.unwrap_or_default();
    let text = trim(raw).to_lowercase();
    let mut words = words(&text);
    // `engine foo` runs `foo` in the console.
    if words.len() > 1 && words[0] == "engine" {
        words.remove(0);
    }
    let argument = words.get(1).copied();
    let page = match words.first().copied().unwrap_or_default() {
        "close"
        | "cancel"
        | "vguicancel"
        | "cancelmenu"
        | "back"
        | "done"
        | "okay"
        | "ok"
        | "continue"
        | "accept"
        | "confirm"
        | "user_close"
        | "dismiss_joining_result"
        | "doneselectingitems" => return Action::Back,
        "jointeam" => match argument {
            Some("spectate") => "spectator",
            Some("red") => return Action::Team(Some(Team::Red)),
            Some("blue") => return Action::Team(Some(Team::Blue)),
            _ => return Action::Team(None),
        },
        "select" => {
            let wanted = argument.and_then(number);
            let class = (1_u8..).zip(BY_NUMBER).find(|(number, _)| Some(f64::from(*number)) == wanted);
            return class.map_or_else(|| Action::Unknown(raw.to_owned()), |(_, class)| Action::Class(class));
        }
        "openloadout" | "open_charinfo" | "characterloadout" | "tauntloadout" => "loadout",
        "openachievementsdialog" => "achievements",
        "open_store" => "store",
        "intro" => "intro",
        "showteammenu" | "changeteam" => "teammenu",
        "changeclass" => CLASS_PAGE,
        "open_backpack" => "backpack",
        "show_preview" | "preview_item" => "inspect",
        _ => return Action::Unknown(raw.to_owned()),
    };
    Action::Page(page)
}
