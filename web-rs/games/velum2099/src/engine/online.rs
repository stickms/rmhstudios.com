//! The shared cruise (`lib/velum2099/multiplayer.ts`, `multiplayer/RemotePlayers.ts`). The hub and its events are as
//! they were (`server/socket-server/handlers/velum.ts`): the city needs no syncing, only where each car is.

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

pub const NAME_KEY: &str = "velum.playerName";
/// Seconds between the states this car sends.
pub const SEND_EVERY: f64 = 1.0 / 15.0;
/// A car not heard from this long is gone.
const LOST_AFTER: f64 = 15.0;

pub const PLAYER_COLORS: [u32; 8] = [0x00ffff, 0xff00aa, 0x66ff33, 0xffaa00, 0xaa66ff, 0xff3344, 0x33aaff, 0xffff44];

pub fn color(index: i32) -> u32 {
    PLAYER_COLORS[index.rem_euclid(8) as usize]
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Player {
    pub id: String,
    pub name: String,
    pub ready: bool,
    pub is_host: bool,
    pub color_index: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Lobby {
    pub room_id: String,
    pub status: String,
    pub host_id: String,
    pub players: Vec<Player>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub id: String,
    pub name: String,
    pub color_index: i32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub ry: f64,
    pub speed: f64,
    pub drifting: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Chat {
    pub id: String,
    pub name: String,
    pub color_index: i32,
    pub text: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Trouble {
    pub code: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Room {
    pub room_id: String,
    pub id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named<'a> {
    pub player_name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Join<'a> {
    pub room_id: &'a str,
    pub player_name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InRoom<'a> {
    pub room_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Say<'a> {
    pub room_id: &'a str,
    pub text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sent<'a> {
    pub room_id: &'a str,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub ry: f64,
    pub speed: f64,
    pub drifting: bool,
}

/// What was typed in the code's field, as a code.
pub fn code(typed: &str) -> String {
    typed.trim().to_uppercase().chars().filter(char::is_ascii_alphanumeric).collect()
}

/// Another player's car, eased towards what was last heard of it.
#[derive(Clone, Debug)]
pub struct Ghost {
    pub id: String,
    pub name: String,
    pub color: u32,
    pub pos: [f64; 3],
    pub ry: f64,
    target: [f64; 3],
    target_ry: f64,
    pub drifting: bool,
    quiet: f64,
}

#[derive(Clone, Debug, Default)]
pub struct Ghosts(pub Vec<Ghost>);

impl Ghosts {
    pub fn hear(&mut self, s: State) {
        if s.id.is_empty() {
            return;
        }
        let i = match self.0.iter().position(|g| g.id == s.id) {
            Some(i) => i,
            None => {
                self.0.push(Ghost {
                    id: s.id.clone(),
                    name: "Driver".to_owned(),
                    color: color(s.color_index),
                    pos: [s.x, s.y, s.z],
                    ry: s.ry,
                    target: [0.0; 3],
                    target_ry: 0.0,
                    drifting: false,
                    quiet: 0.0,
                });
                self.0.len() - 1
            }
        };
        let g = &mut self.0[i];
        g.target = [s.x, s.y, s.z];
        g.target_ry = s.ry;
        g.drifting = s.drifting;
        g.quiet = 0.0;
        if !s.name.is_empty() {
            g.name = s.name.chars().take(16).collect();
        }
    }

    pub fn left(&mut self, id: &str) {
        self.0.retain(|g| g.id != id);
    }

    pub fn update(&mut self, dt: f64) {
        let pos = 1.0 - (-10.0 * dt).exp();
        let rot = 1.0 - (-9.0 * dt).exp();
        for g in &mut self.0 {
            for i in 0..3 {
                g.pos[i] += (g.target[i] - g.pos[i]) * pos;
            }
            let turn = (g.target_ry - g.ry + PI).rem_euclid(2.0 * PI) - PI;
            g.ry += turn * rot;
            g.quiet += dt;
        }
        self.0.retain(|g| g.quiet <= LOST_AFTER);
    }
}
