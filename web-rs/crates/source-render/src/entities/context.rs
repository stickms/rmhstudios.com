//! What a renderable is given each frame (common.ts `RenderContext`), and what it asks of the effects. Effects are
//! asked for by command and run after the entities have moved, so that they can follow any of them.

use super::common::World;
use super::game::GameData;
use super::loadout_models::LoadoutLibrary;
use super::math::{Mat4, V3};
use super::model_asset::ModelLibrary;
use crate::particles::FxPlacement;
use source_formats::math::Vec3;

#[derive(Clone, Debug)]
pub enum FxCommand {
    OneShot { system: String, place: FxPlacement, viewmodel: bool },
    Loop { key: String, system: String, place: FxPlacement, viewmodel: bool },
    Stop(String),
    Gibs { class: String, origin: Vec3, crit: bool },
}

#[derive(Default)]
pub struct FxQueue(pub Vec<FxCommand>);

impl FxQueue {
    pub fn one_shot(&mut self, system: &str, place: FxPlacement) {
        self.0.push(FxCommand::OneShot { system: system.to_owned(), place, viewmodel: false });
    }
    pub fn loop_(&mut self, key: &str, system: &str, place: FxPlacement) {
        self.0.push(FxCommand::Loop { key: key.to_owned(), system: system.to_owned(), place, viewmodel: false });
    }
    pub fn stop(&mut self, key: &str) {
        self.0.push(FxCommand::Stop(key.to_owned()));
    }
}

pub struct Context<'a> {
    pub models: &'a mut ModelLibrary,
    pub loadout: &'a mut LoadoutLibrary,
    pub data: &'a dyn GameData,
    pub world: Option<&'a dyn World>,
    /// Render (server) time and the frame's length, seconds.
    pub time: f64,
    pub dt: f64,
    /// −1 when spectating.
    pub local_player: i32,
    pub local_team: i32,
    pub first_person: bool,
    /// The world camera, in the renderer's space.
    pub camera: Option<V3>,
    /// Whether a sphere of a radius (Source units) is in the picture.
    pub visible: Option<&'a dyn Fn(Vec3, f64) -> bool>,
    /// An attachment of an entity already updated this frame.
    pub attachment: &'a dyn Fn(i32, &str) -> Option<Mat4>,
    /// sv_gravity as replicated; without it a player's body falls by 800 and an NPC's by 600.
    pub gravity: Option<f64>,
    /// The local client's count of each player's kills since their last death.
    pub kill_streak: &'a dyn Fn(i32) -> u32,
    /// What is left this frame of the cosmetics' draw budget.
    pub draw_budget: u32,
    pub fx: FxQueue,
}
