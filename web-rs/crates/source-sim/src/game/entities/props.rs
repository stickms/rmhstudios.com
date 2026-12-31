//! `PropEntity` of `sim/entities/effects.ts`: the map's props, a model and its animation for the renderer. None collides,
//! as in the TypeScript, where nobody installs the resolver of their boxes (`setPropBoundsResolver`) or adds the
//! `prop_physics` to the map's static props (`addMapPropCollision`).

use crate::game::entity::*;
use crate::game::rules::GameRules;
use crate::game::text::{atof, atoi};
use crate::game::world::{Factory, World};
use crate::net::snapshot::NetValue;
use std::any::Any;

/// `entities/net.ts`.
const NET_PROP: u32 = 197;

pub const FACTORIES: [(&str, Factory); 6] = [
    ("prop_dynamic", || Box::<Prop>::default()),
    ("prop_dynamic_override", || Box::<Prop>::default()),
    ("prop_dynamic_ornament", || Box::<Prop>::default()),
    ("prop_physics", || Box::<Prop>::default()),
    ("prop_physics_multiplayer", || Box::<Prop>::default()),
    ("prop_physics_override", || Box::<Prop>::default()),
];

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Prop {
    pub sequence: String,
    default_anim: String,
    pub anim_start: f64,
    pub playback_rate: f64,
    start_disabled: bool,
}

impl Default for Prop {
    fn default() -> Self {
        Self {
            sequence: String::new(),
            default_anim: String::new(),
            anim_start: 0.0,
            playback_rate: 1.0,
            start_disabled: false,
        }
    }
}

impl Class for Prop {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "defaultanim" => value.clone_into(&mut self.default_anim),
            "solid" => {}
            "startdisabled" => self.start_disabled = atoi(value) != 0.0,
            "setbodygroup" => core.body = atoi(value),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, w: &mut World, rules: &mut GameRules, id: i32) {
        w.base_spawn(rules, id);
        self.sequence = if self.default_anim.is_empty() { "idle".into() } else { self.default_anim.clone() };
        self.anim_start = w.curtime;
        let Some(e) = w.entity_mut(id) else { return };
        if self.start_disabled {
            e.effects |= EF_NODRAW;
        }
        e.solid = SOLID_NONE;
    }

    fn accept_input(&mut self, w: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        let Some(e) = w.entity_mut(id) else { return false };
        match input.name {
            "setanimation" => {
                let me = e.handle();
                input.value.clone_into(&mut self.sequence);
                self.anim_start = w.curtime;
                w.fire_output(id, "OnAnimationBegun", Some(me), "", 0.0);
            }
            "setdefaultanimation" => input.value.clone_into(&mut self.default_anim),
            "setplaybackrate" => self.playback_rate = atof(input.value),
            "turnon" | "enable" => e.effects &= !EF_NODRAW,
            "turnoff" | "disable" => e.effects |= EF_NODRAW,
            "enablecollision" => e.solid_flags &= !FSOLID_NOT_SOLID,
            "disablecollision" => e.solid_flags |= FSOLID_NOT_SOLID,
            "setbodygroup" => e.body = atoi(input.value),
            "break" => {
                w.fire_output(id, "OnBreak", input.activator, "", 0.0);
                w.remove(id);
            }
            "enablemotion" | "disablemotion" | "wake" | "sleep" | "disablefloating" | "setanimationnoreset" => {}
            _ => return w.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, core: &EntityCore) -> Option<u32> {
        (!core.model.is_empty()).then_some(NET_PROP)
    }

    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        match name {
            "sequence" => NetValue::Str(self.sequence.as_str().into()),
            "animStart" => NetValue::Num(self.anim_start),
            "playbackRate" => NetValue::Num(self.playback_rate),
            "modelScale" => NetValue::Num(core.model_scale),
            _ => base_net_field(core, name),
        }
    }
}
