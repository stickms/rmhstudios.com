//! Where Counter-Strike meets what draws a level (`source-play`'s stage): what it hands over as one is opened, and what
//! each frame and each death says.

use crate::render::{self, CsViewModel};
use source_play::package::Package;
use source_play::stage::{self, Stage, StageOptions, ViewModel};
use source_render::entities::game::{GameData, WeaponLook};
use source_render::entities::player_renderer::DeathNotice;
use source_render::entities::viewmodel::ViewModelInput;
use source_sim::events::DeathEvent;
use tf2_client::quality::{Plan, Tier};

/// The stage of a map, with what Counter-Strike draws in its own way.
pub fn open(package: &Package, plan: Plan) -> Box<dyn Stage> {
    let mut options = StageOptions::new(plan);
    options.factory = Some(render::make);
    options.own_view = Some(Box::new(CsViewModel::default()));
    stage::open(package, options)
}

/// The models of the match, so that the loading screen waits for them.
pub fn preload(stage: &mut dyn Stage, plan: &Plan) {
    if let Some(entities) = stage.entities() {
        render::preload(&mut entities.models, plan.tier == Tier::Mobile);
    }
}

/// The weapon in hand.
pub fn in_hand(input: Option<&ViewModelInput>) -> ViewModel<'_> {
    input.map_or(ViewModel::None, ViewModel::Player)
}

/// A kill, for the body.
pub fn died(stage: &mut dyn Stage, death: &DeathEvent) {
    let notice = DeathNotice {
        victim: death.victim,
        attacker: death.attacker,
        victim_class: death.victim_class,
        custom_kill: death.custom_kill,
        damage_type: death.damage_type,
        death_flags: death.death_flags,
        gib: death.gib,
        crit: death.crit > 0,
        burning: death.burning,
    };
    if let Some(entities) = stage.entities() {
        entities.death(&notice, &Nothing);
    }
}

/// TF2's tables, which this game has not.
struct Nothing;

impl GameData for Nothing {
    fn class_model(&self, _: i32) -> Option<String> {
        None
    }
    fn hands_model(&self, _: i32) -> Option<String> {
        None
    }
    fn weapon_look(&self, _: i32, _: i32) -> Option<WeaponLook> {
        None
    }
    fn class_weapon(&self, _: i32, _: usize) -> Option<i32> {
        None
    }
    fn vm_activity_name(&self, _: i32) -> Option<String> {
        None
    }
}
