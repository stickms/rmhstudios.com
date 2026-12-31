//! What opens over a running match (`GameHud.tsx`, `HudBody`): the team and class menus, the voice menus, the chat and
//! the PDAs. [`Over`] knows what is open and what a press does; the page sends what it asks of the game.

mod comms;
mod page;
mod pda;
mod select;
#[cfg(test)]
mod tests;

use crate::{Msg as Page, t};
use kit::{Html, Key, act, html};
use serde::{Deserialize, Serialize};
use source_play::{Action, HudCommand};
use source_sim::constants::{CLASS_MENU_ORDER, CLASS_NAMES, TF_CLASS_ENGINEER, TF_CLASS_SPY, enemy_team};
use source_sim::net::lobby::CHAT_MAX_LENGTH;
use tf2_client::hud::State;
use tf2_client::hud::state::{Local, RoundState};

/// `CHudMenu` shuts itself after so many seconds without a pick. A finger has no such hurry.
const VOICE_TIME: f64 = 5.0;
const NOTICE_TIME: f64 = 5.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Menu {
    #[default]
    None,
    Team,
    Class,
    /// From 0.
    Voice(u8),
    Chat {
        team: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pda {
    Build,
    Destroy,
    Disguise,
}

#[derive(Debug, Serialize, Deserialize)]
pub enum Msg {
    /// The team menu or the class menu.
    Open {
        class: bool,
    },
    /// A number of whatever is open, from 1; 0 is the random class.
    Pick(usize),
    /// The class under the pointer, whose name the class menu shows.
    Look(usize),
    /// The disguise kit offers the other team.
    Swap,
    /// The 0 key.
    Zero,
    Close,
    Type(String),
    Send,
}

/// What a press asks of the page.
#[derive(Debug, Default, PartialEq)]
pub struct Out {
    pub commands: Vec<HudCommand>,
    /// The PDA goes away (`lastinv`).
    pub put_away: bool,
    /// The chat's field is to have the keyboard.
    pub focus: bool,
}

/// Who has the keys and the mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flags {
    pub menu_open: bool,
    pub pda_open: bool,
    pub typing: bool,
    pub cursor: bool,
}

#[derive(Default)]
pub struct Over {
    menu: Menu,
    /// The join menu was shut without a choice.
    dismissed: bool,
    friendly: bool,
    /// A team was taken: a class is asked for once the server has put the player on it.
    team_asked: bool,
    last_team: i32,
    voice_since: f64,
    draft: String,
    looked: Option<usize>,
    /// Why a menu stays shut, and since when.
    notice: Option<(&'static str, f64)>,
    /// A finger plays: no keys to hint at.
    pub touch: bool,
    /// The mouse was last taken for a menu.
    had_cursor: bool,
}

/// No team asks for the team menu, a team without a class for the class menu.
fn join_menu(local: &Local) -> Menu {
    match local.team {
        0 => Menu::Team,
        2.. if local.cls == 0 => Menu::Class,
        _ => Menu::None,
    }
}

/// The team and class menus stay shut for the losers of a won round and once the match is over.
fn locked(state: &State) -> bool {
    let winner = state.round.win.as_ref().map(|win| win.team);
    state.round.round_state == RoundState::GameOver
        || state.round.round_state == RoundState::TeamWin
            && state.local.as_ref().is_some_and(|local| local.team >= 2 && Some(local.team) != winner)
}

impl Over {
    /// The menu on the screen: the one asked for, or the join flow's.
    pub fn shown(&self, state: &State) -> Menu {
        match &state.local {
            Some(local) if self.menu == Menu::None && !self.dismissed => join_menu(local),
            _ => self.menu,
        }
    }

    /// Follows the weapon in hand.
    pub fn pda(&self, state: &State) -> Option<Pda> {
        let local = state.local.as_ref().filter(|local| local.alive && self.shown(state) == Menu::None)?;
        match (local.cls, local.active_slot) {
            (TF_CLASS_ENGINEER, 3) => Some(Pda::Build),
            (TF_CLASS_ENGINEER, 4) => Some(Pda::Destroy),
            (TF_CLASS_SPY, 3) => Some(Pda::Disguise),
            _ => None,
        }
    }

    pub fn flags(&self, state: &State) -> Flags {
        let (shown, pda) = (self.shown(state), self.pda(state).is_some());
        let choosing = !self.dismissed && state.local.as_ref().is_some_and(|local| join_menu(local) != Menu::None);
        let select = matches!(shown, Menu::Team | Menu::Class);
        Flags {
            menu_open: select || matches!(shown, Menu::Voice(_)) || pda,
            pda_open: pda,
            typing: matches!(shown, Menu::Chat { .. }),
            cursor: choosing || select,
        }
    }

    /// The menu's key shuts this and opens no pause menu.
    pub fn holds_menu(&self) -> bool {
        matches!(self.menu, Menu::Voice(_) | Menu::Chat { .. })
    }

    fn close(&mut self, state: &State) {
        if self.menu == Menu::None && self.shown(state) != Menu::None {
            self.dismissed = true;
        }
        self.menu = Menu::None;
        self.draft.clear();
    }

    fn select(&mut self, class: bool, state: &State) {
        self.looked = None;
        if !locked(state) {
            self.menu = if class { Menu::Class } else { Menu::Team };
            return;
        }
        let t = t();
        self.menu = Menu::None;
        let why = if class {
            t.s("hudtok_tf_cantchangeclassnow", "You can't change class at this time.")
        } else {
            t.s("hudtok_tf_cantchangeteamnow", "You can't change team at this time.")
        };
        self.notice = Some((why, state.now));
    }

    /// Once a frame.
    pub fn follow(&mut self, state: &State) {
        let team = state.local.as_ref().map_or(0, |local| local.team);
        if std::mem::replace(&mut self.last_team, team) != team && self.team_asked && team >= 2 {
            self.team_asked = false;
            self.select(true, state);
        }
        if matches!(self.menu, Menu::Voice(_)) && !self.touch && state.now - self.voice_since >= VOICE_TIME {
            self.menu = Menu::None;
        }
        if self.notice.is_some_and(|(_, since)| state.now - since >= NOTICE_TIME) {
            self.notice = None;
        }
    }

    /// A number of the open menu or PDA.
    fn pick(&mut self, n: usize, state: &State, out: &mut Out) {
        let Some(local) = &state.local else { return };
        match (self.shown(state), self.pda(state)) {
            (Menu::Voice(menu), _) => {
                if (1..=8).contains(&n) {
                    out.commands.push(HudCommand::Voice { menu: i32::from(menu), item: n as i32 - 1 });
                }
                self.menu = Menu::None;
            }
            (Menu::Team, _) => {
                let Some(&team) = n.checked_sub(1).and_then(|at| select::TEAMS.get(at)) else { return };
                let on = ["", "spectator", "red", "blue"].iter().position(|word| *word == team).unwrap_or(0) as i32;
                self.menu = Menu::None;
                // The team the player is on already.
                if on == local.team && on != 0 {
                    return;
                }
                out.commands.push(HudCommand::Team(team.to_owned()));
                self.team_asked = team != "spectator";
                self.dismissed = false;
            }
            (Menu::Class, _) => {
                let class = match n {
                    0 => "random",
                    n => match CLASS_MENU_ORDER.get(n - 1) {
                        Some(class) => CLASS_NAMES[*class],
                        None => return,
                    },
                };
                out.commands.push(HudCommand::Class(class.to_owned()));
                self.menu = Menu::None;
            }
            (_, Some(Pda::Build | Pda::Destroy)) => {
                let Some(slot) = n.checked_sub(1).and_then(|at| pda::SLOTS.get(at)) else { return };
                let destroy = self.pda(state) == Some(Pda::Destroy);
                out.commands.push(HudCommand::Build { destroy, kind: slot.kind, mode: slot.mode });
                // One building, and the PDA is away again.
                let building = local.engineer.as_ref().map(|engineer| (slot.of)(engineer));
                out.put_away = destroy && building.is_some_and(|b| b.exists && !b.sapped);
            }
            (_, Some(Pda::Disguise)) => {
                let Some(class) = n.checked_sub(1).and_then(|at| CLASS_MENU_ORDER.get(at)) else { return };
                let team = self.disguise_team(local);
                out.commands.push(HudCommand::Disguise { class: *class as i32, team });
            }
            _ => {}
        }
    }

    fn disguise_team(&self, local: &Local) -> i32 {
        if self.friendly { local.team } else { enemy_team(local.team) }
    }

    /// Something asked for once, by a key, a pad or a finger.
    pub fn impulse(&mut self, action: Action, state: &State) -> Out {
        let mut out = Out::default();
        let shown = self.shown(state);
        let voice = |menu, item| HudCommand::Voice { menu, item };
        let extra = |word: &str| HudCommand::Extra { command: word.to_owned(), args: Vec::new() };
        if matches!(action, Action::Menu) {
            if self.holds_menu() {
                self.close(state);
            }
            return out;
        }
        if matches!(shown, Menu::Chat { .. }) {
            return out;
        }
        if action.slot() > 0 && (shown != Menu::None || self.pda(state).is_some()) {
            self.pick(action.slot() as usize, state, &mut out);
            return out;
        }
        let team = state.local.as_ref().map_or(0, |local| local.team);
        let has_class = state.local.as_ref().is_some_and(|local| local.desired_cls.unwrap_or(local.cls) > 0);
        match action {
            Action::MenuBack if shown != Menu::None => self.close(state),
            Action::Say | Action::SayTeam => {
                self.menu = Menu::Chat { team: action == Action::SayTeam };
                out.focus = true;
            }
            Action::VoiceMenu1 | Action::VoiceMenu2 | Action::VoiceMenu3 => {
                let menu = action as u8 - Action::VoiceMenu1 as u8;
                self.menu = if shown == Menu::Voice(menu) { Menu::None } else { Menu::Voice(menu) };
                self.voice_since = state.now;
            }
            Action::Medic => out.commands.push(voice(0, 0)),
            // The key that opened a menu shuts it, once there is a class or a team to go back to.
            Action::ChangeClass if shown != Menu::Class => self.select(true, state),
            Action::ChangeClass if has_class => self.close(state),
            Action::ChangeTeam if shown != Menu::Team => self.select(false, state),
            Action::ChangeTeam if team != 0 => self.close(state),
            Action::Taunt => out.commands.push(extra("taunt")),
            Action::DropItem => out.commands.push(extra("dropitem")),
            Action::LastDisguise => out.commands.push(HudCommand::LastDisguise),
            _ => {}
        }
        out
    }

    pub fn update(&mut self, msg: Msg, state: &State) -> Out {
        let mut out = Out::default();
        match msg {
            Msg::Open { class } => self.select(class, state),
            Msg::Pick(n) => self.pick(n, state, &mut out),
            Msg::Look(class) => self.looked = Some(class),
            Msg::Swap => self.friendly = !self.friendly,
            Msg::Zero => match self.shown(state) {
                Menu::Class => self.pick(0, state, &mut out),
                Menu::Voice(_) => self.menu = Menu::None,
                // `slot10` puts a PDA away.
                _ => out.put_away = self.pda(state).is_some(),
            },
            Msg::Close => self.close(state),
            Msg::Type(text) => self.draft = cut(&text).to_owned(),
            Msg::Send => {
                if let Menu::Chat { team } = self.menu {
                    let text = self.draft.trim();
                    if !text.is_empty() {
                        out.commands.push(HudCommand::Chat { text: text.to_owned(), team_only: team });
                    }
                    self.close(state);
                }
            }
        }
        out
    }

    /// Keys with no action of their own. `reload` are the keys that reload, which swap the disguise's team too.
    pub fn key(&self, key: &Key, state: &State, reload: &[String]) -> Option<Msg> {
        if key.repeat {
            return None;
        }
        let (shown, pda) = (self.shown(state), self.pda(state));
        match key.code.as_str() {
            // The field hands Escape on.
            "Escape" if matches!(shown, Menu::Chat { .. }) => Some(Msg::Close),
            "Digit0" if shown != Menu::None || pda.is_some() => Some(Msg::Zero),
            code if pda == Some(Pda::Disguise) && (code == "Minus" || reload.iter().any(|had| had == code)) => {
                Some(Msg::Swap)
            }
            _ => None,
        }
    }

    pub fn view(&self, state: &State) -> Html {
        html! {
            (self.chat(state))
            @match self.shown(state) {
                Menu::Team => { (self.team_menu(state)) }
                Menu::Class => { (self.class_menu(state)) }
                Menu::Voice(menu) => { (Self::voice_menu(menu)) }
                _ => {}
            }
            @match self.pda(state) {
                Some(Pda::Disguise) => { (self.disguise_menu(state)) }
                Some(pda) => { (self.build_menu(state, pda == Pda::Destroy)) }
                None => {}
            }
            @if let Some((why, _)) = self.notice {
                div class="pointer-events-none absolute inset-x-0 top-1/4 text-center font-bold text-white" role="status" { (why) }
            }
        }
    }
}

/// The TypeScript's limit, in its units (UTF-16).
fn cut(text: &str) -> &str {
    let mut units = 0;
    let end = text.char_indices().find(|(_, one)| {
        units += one.len_utf16();
        units > CHAT_MAX_LENGTH
    });
    end.map_or(text, |(at, _)| &text[..at])
}

fn press(msg: Msg) -> String {
    act(&Page::Over(msg))
}
