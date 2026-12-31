//! `sim/entities/brushes.ts`: brushes that are switched on and off.

use crate::game::entity::*;
use crate::game::rules::GameRules;
use crate::game::text::atoi;
use crate::game::world::{Factory, World};
use crate::net::snapshot::NetValue;
use std::any::Any;

const BRUSHSOLID_NEVER: f64 = 1.0;
const BRUSHSOLID_ALWAYS: f64 = 2.0;
const SF_WALL_START_OFF: u32 = 0x0001;
/// `entities/net.ts`.
const NET_AREAPORTAL: u32 = 200;

macro_rules! any {
    () => {
        fn as_any(&self) -> &dyn Any {
            self
        }
        fn as_any_mut(&mut self) -> &mut dyn Any {
            self
        }
    };
}

fn set_solid(world: &mut World, id: i32, solid: bool) {
    if let Some(e) = world.entity_mut(id) {
        if solid {
            e.solid_flags &= !FSOLID_NOT_SOLID;
        } else {
            e.solid_flags |= FSOLID_NOT_SOLID;
        }
    }
    world.set_brush_solid(id, solid);
}

fn set_hidden(world: &mut World, id: i32, hidden: bool) {
    if let Some(e) = world.entity_mut(id) {
        if hidden {
            e.effects |= EF_NODRAW;
        } else {
            e.effects &= !EF_NODRAW;
        }
    }
}

fn shown(world: &World, id: i32) -> bool {
    world.entity(id).is_some_and(|e| e.effects & EF_NODRAW == 0)
}

/// func_brush and func_wall.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct FuncBrush {
    solidity: f64,
    start_disabled: bool,
}

impl FuncBrush {
    fn turn(&self, world: &mut World, id: i32, on: bool) {
        if shown(world, id) == on {
            return;
        }
        let keep = if on { BRUSHSOLID_NEVER } else { BRUSHSOLID_ALWAYS };
        if self.solidity != keep {
            set_solid(world, id, on);
        }
        set_hidden(world, id, !on);
    }
}

impl Class for FuncBrush {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "solidity" => self.solidity = atoi(value),
            "startdisabled" => self.start_disabled = atoi(value) != 0.0,
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        if let Some(e) = world.entity_mut(id) {
            e.move_type = MOVETYPE_PUSH;
            e.solid = SOLID_BSP;
        }
        set_solid(world, id, self.solidity != BRUSHSOLID_NEVER);
        if self.start_disabled {
            self.turn(world, id, false);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "turnon" | "enable" => self.turn(world, id, true),
            "turnoff" | "disable" => self.turn(world, id, false),
            "toggle" => {
                let on = !shown(world, id);
                self.turn(world, id, on);
            }
            "setexcluded" | "setinvert" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

/// func_wall_toggle.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct FuncWallToggle;

impl FuncWallToggle {
    fn turn(world: &mut World, id: i32, on: bool) {
        set_hidden(world, id, !on);
        set_solid(world, id, on);
    }
}

impl Class for FuncWallToggle {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        let off = world.entity(id).is_some_and(|e| e.has_spawn_flags(SF_WALL_START_OFF));
        if let Some(e) = world.entity_mut(id) {
            e.move_type = MOVETYPE_PUSH;
            e.solid = SOLID_BSP;
        }
        Self::turn(world, id, !off);
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        if input.name == "toggle" {
            let on = world.entity(id).is_some_and(|e| e.solid_flags & FSOLID_NOT_SOLID == 0);
            Self::turn(world, id, !on);
            return true;
        }
        world.base_accept_input(rules, id, input)
    }
}

/// func_illusionary and func_lod.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct FuncIllusionary;

impl Class for FuncIllusionary {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        set_solid(world, id, false);
    }
}

/// func_areaportal and func_areaportalwindow.
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct AreaPortal {
    pub open: bool,
    pub portal_number: f64,
    /// Lower-case.
    pub target: String,
}

impl Class for AreaPortal {
    any!();

    fn key_value(&mut self, core: &mut EntityCore, key: &str, value: &str) -> bool {
        match key {
            "startopen" => self.open = atoi(value) != 0.0,
            "portalnumber" => self.portal_number = atoi(value),
            "target" => self.target = value.to_lowercase(),
            _ => return base_key_value(core, key, value),
        }
        true
    }

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        // A portal window is always open for visibility; it only fades.
        if world.entity(id).is_some_and(|e| e.classname == "func_areaportalwindow") {
            self.open = true;
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "open" => self.open = true,
            "close" => self.open = false,
            "toggle" => self.open = !self.open,
            "setfadestartdistance" | "setfadeenddistance" => {}
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }

    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_AREAPORTAL)
    }

    fn net_field(&self, _: &EntityCore, name: &str) -> NetValue {
        match name {
            "portalNumber" => NetValue::Num(self.portal_number),
            "open" => NetValue::Bool(self.open),
            _ => NetValue::Num(0.0),
        }
    }
}

/// func_occluder, func_dustmotes, func_smokevolume.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct FuncRenderVolume;

impl Class for FuncRenderVolume {
    any!();

    fn spawn(&mut self, world: &mut World, rules: &mut GameRules, id: i32) {
        world.base_spawn(rules, id);
        set_solid(world, id, false);
        let on = world.entity(id).is_some_and(|e| {
            if e.classname == "func_occluder" {
                e.kv_bool("StartActive", true)
            } else {
                !e.kv_bool("StartDisabled", false)
            }
        });
        if !on {
            set_hidden(world, id, true);
        }
    }

    fn accept_input(&mut self, world: &mut World, rules: &mut GameRules, id: i32, input: Input) -> bool {
        match input.name {
            "activate" | "turnon" | "enable" => set_hidden(world, id, false),
            "deactivate" | "turnoff" | "disable" => set_hidden(world, id, true),
            _ => return world.base_accept_input(rules, id, input),
        }
        true
    }
}

pub const FACTORIES: [(&str, Factory); 10] = [
    ("func_brush", || Box::<FuncBrush>::default()),
    ("func_wall", || Box::<FuncBrush>::default()),
    ("func_wall_toggle", || Box::new(FuncWallToggle)),
    ("func_illusionary", || Box::new(FuncIllusionary)),
    ("func_lod", || Box::new(FuncIllusionary)),
    ("func_areaportal", || Box::<AreaPortal>::default()),
    ("func_areaportalwindow", || Box::<AreaPortal>::default()),
    ("func_occluder", || Box::new(FuncRenderVolume)),
    ("func_dustmotes", || Box::new(FuncRenderVolume)),
    ("func_smokevolume", || Box::new(FuncRenderVolume)),
];
