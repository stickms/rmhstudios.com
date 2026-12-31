//! What a page sees of a running game (`GameClient` and `HudCommand` of the TypeScript).

use source_sim::Vec3;
use std::cell::RefMut;

use source_sim::net::lobby::Arg;
use tf2_client::hud::State;
use tf2_client::input::{Action, Input};
use tf2_client::quality::Tier;
use tf2_client::settings::Settings;
use tf2_net::load::{ClientError, Phase, Progress};
use tf2_net::session::SeatInfo;

/// What the HUD and the menus ask of the game.
#[derive(Clone, Debug, PartialEq)]
pub enum HudCommand {
    /// `red`, `blue`, `auto` or `spectate`.
    Team(String),
    Class(String),
    Chat {
        text: String,
        team_only: bool,
    },
    Voice {
        menu: i32,
        item: i32,
    },
    /// `build <type> <mode>`, or `destroy`.
    Build {
        destroy: bool,
        kind: i32,
        mode: i32,
    },
    /// A team of -1 is the enemy.
    Disguise {
        class: i32,
        team: i32,
    },
    LastDisguise,
    /// Any other verb of the console.
    Extra {
        command: String,
        args: Vec<Arg>,
    },
    /// The pause menu opened or closed. One player's world stands still under it.
    Pause(bool),
    /// The page is to leave: [`ClientEvent::Exit`] comes of it.
    Disconnect,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Connected,
    Connecting,
    Reconnecting,
    Disconnected,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintLevel {
    Info,
    Warn,
    Error,
    Success,
}

/// What happened since the page last asked.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientEvent {
    /// Asked for once, by a key, a pad or a finger: the menu, the scores, a choice in a menu of the HUD.
    Asked(Action),
    /// The mouse is the game's now, or the page's again.
    Lock(bool),
    /// For the banner of a match over the network.
    Connection(Connection),
    /// The code of the room that was joined.
    Room(String),
    /// Another map is being loaded, or was.
    Map(String),
    /// A line for the developer's console.
    Print(String, PrintLevel),
    /// A console variable of the game's half has another value.
    Cvar(String, String),
    /// The game wants to be left.
    Exit,
}

#[derive(Clone, Debug)]
pub struct Stats {
    pub fps: f64,
    pub frame_ms: f64,
    pub resolution_scale: f64,
    pub tier: Tier,
    pub draws: u32,
    pub triangles: u32,
    pub entities: usize,
    /// To the server and back, in a match over the network.
    pub ping_ms: Option<f64>,
    /// Smoothed milliseconds of each part of a frame.
    pub phases: Vec<(&'static str, f64)>,
}

pub trait Client {
    /// Begins to load. A second call does nothing.
    fn start(&mut self);
    /// Once for each frame of the screen: files that came, input, whole ticks, sound, the HUD's state. `now` is the
    /// page's clock in milliseconds (`Cx::now`).
    fn frame(&mut self, now: f64);
    /// Draws the frame on the page's canvas. The first canvas is also where mouse and keyboard are listened to.
    #[cfg(target_arch = "wasm32")]
    fn draw(&mut self, on: &kit::browser::Canvas);
    /// How many pixels the canvas has for one of CSS, for the page's `Game::sharpness`: it follows the frame rate.
    fn sharpness(&self) -> f64;

    fn phase(&self) -> Phase;
    fn progress(&self) -> &Progress;
    /// Why the phase is [`Phase::Error`].
    fn error(&self) -> Option<&ClientError>;
    /// What the HUD shows, made anew 20 times a second.
    fn hud(&self) -> &State;
    fn events(&mut self) -> Vec<ClientEvent>;
    fn command(&mut self, command: HudCommand);

    /// Where the page's own controls (touch, a menu that takes the keys) write.
    fn input(&self) -> RefMut<'_, Input>;
    /// Takes the mouse, within a press; or gives it back.
    fn lock_pointer(&mut self, lock: bool);
    /// Volumes, keys, the field of view at once; the picture's quality from the next level on.
    fn settings_changed(&mut self, settings: Settings);
    fn stats(&self) -> Stats;
    /// The players in this page's own room, for its host; `None` for everybody else.
    fn seats(&self) -> Option<Vec<SeatInfo>> {
        None
    }
    /// The host sends a player away, for as long as the room lives.
    fn kick(&mut self, _player: i32) {}
    /// Whether the match runs in this page.
    fn is_authority(&self) -> bool {
        true
    }
    /// Where the player is, looks and goes.
    fn position(&self) -> Option<[Vec3; 3]> {
        None
    }
    /// Turns the player's view.
    fn look(&mut self, _angles: Vec3) {}
    fn third_person(&mut self, _on: bool) {}
    /// Moves this page's match to another map; false when it cannot.
    fn change_level(&mut self, _map: &str) -> bool {
        false
    }
    /// Ends the game and gives everything back.
    fn stop(&mut self);
}
