//! Playing with a HUD: keys and time change the match it shows, and its buttons lead to other screens.

mod commands;
mod events;
mod sim;

pub use commands::{Action, interpret};
pub use events::animations;
pub use sim::{KEYS, Pressed, Pulse, fresh, press, tick};

use crate::pages;
use crate::state::State;
use crate::tables::Patch;

/// Where somebody who plays is. The match itself is a [`State`].
#[derive(Clone, Debug, PartialEq)]
pub struct Tour {
    /// The page that is on the screen.
    pub page: String,
    /// The pages before it, for a button that goes back.
    pub back: Vec<String>,
    /// Events that are on for a moment, and until when.
    pulses: Vec<(&'static str, f64)>,
}

impl Tour {
    pub fn new(page: impl Into<String>) -> Self {
        Self { page: page.into(), back: Vec::new(), pulses: Vec::new() }
    }

    /// Shows a page. One that is about something in the match sets that too.
    fn show(&mut self, page: String, state: &mut State) {
        if let Some(patch) = pages::page(&page).and_then(|page| page.state.as_ref()) {
            *state = std::mem::take(state).with(patch);
        }
        self.page = page;
    }

    /// Opens a page and keeps the way back. False when there is no such page.
    pub fn open(&mut self, page: &str, state: &mut State) -> bool {
        let there = pages::shown(page).is_some();
        if there && page != self.page {
            self.back.push(self.page.clone());
            self.show(page.to_owned(), state);
        }
        there
    }

    /// The page before, or else the match.
    pub fn go_back(&mut self, state: &mut State) {
        if let Some(page) = self.back.pop().or_else(|| (self.page != pages::FIRST).then(|| pages::FIRST.to_owned())) {
            self.show(page, state);
        }
    }

    /// Does what a button asks for. Gives the command back when it is one that is not played here.
    pub fn run(&mut self, action: Action, state: &mut State) -> Option<String> {
        match action {
            Action::Back => self.go_back(state),
            Action::Page(page) => {
                if !self.open(page, state) {
                    return Some(page.to_owned());
                }
            }
            Action::Team(team) => {
                state.team = team.unwrap_or(state.team);
                self.open(commands::CLASS_PAGE, state);
            }
            Action::Class(class) => {
                let health = Some(class.stats().health);
                let patch = Patch { player_class: Some(class), health, max_health: health, ..fresh(class) };
                *state = std::mem::take(state).with(&patch);
                state.weapon = "auto".to_owned();
                // Whoever has chosen a class begins to play, and there is nothing to go back to.
                self.show(pages::FIRST.to_owned(), state);
                self.back.clear();
            }
            Action::Unknown(raw) => return Some(raw),
        }
        None
    }

    /// A key at the time `now`, in milliseconds. False when it does nothing.
    pub fn key(&mut self, state: &mut State, key: &str, now: f64) -> bool {
        let Some(pressed) = press(state, key) else { return false };
        *state = std::mem::take(state).with(&pressed.patch);
        if let Some(Pulse { event, ms }) = pressed.pulse {
            if !state.events.iter().any(|on| on == event) {
                state.events.push(event.to_owned());
            }
            self.pulses.retain(|(on, _)| *on != event);
            self.pulses.push((event, now + ms));
        }
        true
    }

    /// When [`Tour::settle`] is next needed.
    pub fn due(&self) -> Option<f64> {
        self.pulses.iter().map(|(_, until)| *until).reduce(f64::min)
    }

    /// Switches off what has been on for long enough. Whether that changed the match.
    pub fn settle(&mut self, state: &mut State, now: f64) -> bool {
        let had = state.events.len();
        self.pulses.retain(|(event, until)| {
            let on = *until > now;
            if !on {
                state.events.retain(|one| one != event);
            }
            on
        });
        state.events.len() != had
    }

    /// Leaves off counting down, when the play is over.
    pub fn forget(&mut self) {
        self.pulses.clear();
    }
}
