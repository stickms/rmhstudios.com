//! `client/render.ts`: what Counter-Strike draws in its own way. Players are [`crate::player_model`]; weapons on the
//! ground, the planted bomb and thrown grenades are their published models; smoke and fire are the game's particle
//! systems for as long as the area lasts; the view model is the weapon's, with the team's gloves and sleeves on it.

use crate::player_model::{CsPlayer, model_of};
use source_cs::constants::{CS_TEAM_CT, CS_TEAM_T, VM_DRAW, VM_FIRE, VM_PULLPIN, VM_RELOAD, VM_SECONDARY, VM_THROW};
use source_cs::data::{GRENADE_KINDS, WeaponTable};
use source_render::entities::animator::{AnimSet, Seq, SequenceOptions};
use source_render::entities::common::{EntityState, LightProbe};
use source_render::entities::context::Context;
use source_render::entities::draw::DrawList;
use source_render::entities::math::Mat4;
use source_render::entities::model_asset::{ModelLibrary, Peek};
use source_render::entities::model_instance::ModelInstance;
use source_render::entities::renderer::{EntityRenderable, ViewModel};
use source_render::entities::viewmodel::ViewModelInput;
use source_render::particles::FxPlacement;
use source_sim::Vec3;
use std::cell::RefCell;
use std::sync::Arc;

const PLANTED_C4: &str = "models/weapons/w_c4_planted.mdl";

/// The arms that a view model wears, and what stands in for the gloves.
const ARM_MODELS: [&str; 4] = [
    "models/weapons/v_models/arms/glove_fingerless/v_glove_fingerless.mdl",
    "models/weapons/v_models/arms/glove_hardknuckle/v_glove_hardknuckle.mdl",
    "models/weapons/v_models/arms/sas/v_sleeve_sas.mdl",
    "models/weapons/v_models/arms/bare/v_bare_hands.mdl",
];

thread_local! {
    /// The weapons of the match, for what [`make`] makes: it is a plain function to the stage.
    static ITEMS: RefCell<Option<Arc<WeaponTable>>> = const { RefCell::new(None) };
}

pub fn set_items(items: Arc<WeaponTable>) {
    ITEMS.with_borrow_mut(|to| *to = Some(items));
}

fn items() -> Option<Arc<WeaponTable>> {
    ITEMS.with_borrow(Clone::clone)
}

/// Asks for every model that a match may show, so that the loading screen waits for them. A phone gets the weapons as
/// they are first drawn: they are 76 MB.
pub fn preload(models: &mut ModelLibrary, essential_only: bool) {
    let mut ask = |model: &str| {
        if model.to_lowercase().ends_with(".mdl") {
            models.peek(model);
        }
    };
    [CS_TEAM_T, CS_TEAM_CT].into_iter().filter_map(model_of).for_each(&mut ask);
    ARM_MODELS.into_iter().for_each(&mut ask);
    ask(PLANTED_C4);
    if let Some(items) = items().filter(|_| !essential_only) {
        for weapon in &items.weapons {
            ask(&weapon.view_model);
            ask(&weapon.world_model);
        }
    }
}

/// A published model at a place.
#[derive(Default)]
struct Placed {
    inst: Option<ModelInstance>,
    model: String,
}

impl Placed {
    /// The model, once it is there.
    fn ensure(&mut self, model: &str, ctx: &mut Context) -> Option<&mut ModelInstance> {
        if !model.is_empty() && (model != self.model || self.inst.is_none()) {
            if let Peek::Ready(asset) = ctx.models.peek(model) {
                self.inst = Some(ModelInstance::new(asset, true));
                model.clone_into(&mut self.model);
            } else {
                self.hide();
                return None;
            }
        }
        let inst = self.inst.as_mut()?;
        inst.visible = !model.is_empty();
        inst.visible.then_some(inst)
    }

    fn hide(&mut self) {
        if let Some(inst) = &mut self.inst {
            inst.visible = false;
        }
    }

    fn drawn(&self) -> Option<&ModelInstance> {
        self.inst.as_ref().filter(|inst| inst.visible)
    }
}

/// A weapon on the ground has a model of its own where one is published: the one for a hand hangs in the air.
fn dropped(world: &str, ctx: &Context) -> String {
    if !ctx.models.index_loaded() {
        return String::new();
    }
    let dropped = world.strip_suffix(".mdl").map(|name| [name, "_dropped.mdl"].concat());
    dropped.filter(|name| ctx.models.entry(name).is_some()).unwrap_or_else(|| world.to_owned())
}

#[derive(Clone, Copy, PartialEq)]
enum Lies {
    Weapon,
    Bomb,
    Grenade,
}

struct Thing {
    what: Lies,
    items: Option<Arc<WeaponTable>>,
    model: Placed,
    /// The key of the bomb's light while it runs.
    light: Option<String>,
}

impl Thing {
    fn model_of(&self, s: &EntityState, ctx: &Context) -> String {
        let Some(items) = &self.items else { return String::new() };
        match self.what {
            Lies::Weapon => {
                let info = items.by_defindex(s.num("defindex") as i32).or_else(|| items.get(s.str("weaponName")));
                info.map(|info| dropped(&info.world_model, ctx)).unwrap_or_default()
            }
            Lies::Bomb if s.flag("exploded") => String::new(),
            Lies::Bomb => PLANTED_C4.to_owned(),
            Lies::Grenade => {
                let kind = GRENADE_KINDS.get(s.num("kind") as usize);
                let info = kind.and_then(|kind| items.get(&["weapon_", kind.name()].concat()));
                info.map(|info| info.world_model.clone()).unwrap_or_default()
            }
        }
    }
}

impl EntityRenderable for Thing {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        let model = self.model_of(s, ctx);
        if let Some(inst) = self.model.ensure(&model, ctx) {
            inst.place(s.origin(), s.angles(), 1.0);
            inst.update_matrices();
        } else {
            self.model.hide();
        }
        let lit = self.what == Lies::Bomb && !s.flag("exploded") && !s.flag("defused");
        if lit && self.light.is_none() {
            let key = ["cs:", &s.id.to_string()].concat();
            ctx.fx.loop_(&key, "c4_timer_light", FxPlacement { pos: Some(s.origin()), ..FxPlacement::default() });
            self.light = Some(key);
        } else if !lit && let Some(key) = self.light.take() {
            ctx.fx.stop(&key);
        }
    }

    fn attachment(&self, name: &str) -> Option<Mat4> {
        let inst = self.model.drawn()?;
        let named = if name.is_empty() { None } else { inst.attachment_matrix(name) };
        Some(named.unwrap_or(inst.root))
    }

    fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.model.drawn() {
            inst.draw(list, false);
        }
    }

    fn dispose(&mut self, ctx: &mut Context) {
        if let Some(key) = self.light.take() {
            ctx.fx.stop(&key);
        }
    }
}

/// Smoke, and fire on the ground.
#[derive(Default)]
struct Area {
    key: Option<String>,
}

impl EntityRenderable for Area {
    fn update(&mut self, s: &EntityState, ctx: &mut Context) {
        if self.key.is_some() {
            return;
        }
        let system = if s.num("kind") as i32 == 1 { "molotov_groundfire" } else { "explosion_smokegrenade" };
        let key = ["csarea:", &s.id.to_string()].concat();
        ctx.fx.loop_(&key, system, FxPlacement { pos: Some(s.origin()), ..FxPlacement::default() });
        self.key = Some(key);
    }
    fn attachment(&self, _: &str) -> Option<Mat4> {
        None
    }
    fn draw(&self, _: &mut dyn DrawList) {}
    fn dispose(&mut self, ctx: &mut Context) {
        if let Some(key) = self.key.take() {
            ctx.fx.stop(&key);
        }
    }
}

/// What draws one of Counter-Strike's entities. None leaves it to the stage.
pub fn make(s: &EntityState) -> Option<Box<dyn EntityRenderable>> {
    let thing = |what| Some(Box::new(Thing { what, items: items(), model: Placed::default(), light: None }) as Box<_>);
    match s.kind.as_str() {
        "cs_player" => Some(Box::new(CsPlayer::new(items()))),
        "cs_dropped_weapon" => thing(Lies::Weapon),
        "cs_planted_c4" => thing(Lies::Bomb),
        "cs_grenade" => thing(Lies::Grenade),
        "cs_area" => Some(Box::new(Area::default())),
        _ => None,
    }
}

// ── The view model ───────────────────────────────────────────────────────────

/// What a view model plays for an activity: its own, for a knife the swing through the air, else the idle.
fn sequence(set: &AnimSet, act: i32, roll: f64) -> Option<&Seq> {
    let names: &[&str] = match act {
        VM_DRAW => &["ACT_VM_DRAW"],
        VM_FIRE => &["ACT_VM_PRIMARYATTACK", "ACT_VM_MISSCENTER", "ACT_VM_HITCENTER"],
        VM_RELOAD => &["ACT_VM_RELOAD"],
        VM_SECONDARY => &["ACT_VM_SECONDARYATTACK", "ACT_VM_MISSCENTER2", "ACT_VM_HITCENTER2"],
        VM_PULLPIN => &["ACT_VM_PULLPIN"],
        VM_THROW => &["ACT_VM_THROW"],
        _ => &[],
    };
    let found = names.iter().chain(&["ACT_VM_IDLE"]).find_map(|name| set.select_weighted_sequence(name, roll));
    found.or_else(|| set.sequences.first())
}

/// The gloves and sleeves of a team, of those published.
fn arms(team: i32, models: &ModelLibrary) -> Vec<String> {
    let all = models.paths_with_prefix("models/");
    let pick = |names: &[&str]| names.iter().find_map(|name| all.iter().find(|path| path.ends_with(name)).cloned());
    let parts: &[&[&str]] = if team == CS_TEAM_T {
        &[&["/v_glove_fingerless.mdl", "/v_bare_hands.mdl"]]
    } else {
        &[&["/v_glove_hardknuckle.mdl", "/v_bare_hands.mdl"], &["/v_sleeve_sas.mdl"]]
    };
    parts.iter().filter_map(|names| pick(names)).collect()
}

fn lerp_angle(a: f64, b: f64, t: f64) -> f64 {
    a + (((b - a) % 360.0 + 540.0) % 360.0 - 180.0) * t
}

/// How far the weapon bobs, in units, how fast, and how it follows a turn.
const BOB_AMOUNT: f64 = 0.6;
const BOB_RATE: f64 = 9.0;
const SWAY_LAG: f64 = 8.0;
const ARMS_TAG: u32 = 1;

/// The weapon before the eyes: it bobs with the step and lags a little behind a turn.
#[derive(Default)]
pub struct CsViewModel {
    model: Placed,
    /// The team whose arms are on it, and those.
    dressed: Option<(i32, Vec<String>)>,
    arms_on: bool,
    probe: LightProbe,
    last: Option<(i32, i32)>,
    bob: f64,
    sway_yaw: f64,
    sway_pitch: f64,
}

impl CsViewModel {
    fn undress(&mut self) {
        if let Some(inst) = &mut self.model.inst {
            while inst.detach(ARMS_TAG).is_some() {}
        }
        self.arms_on = false;
    }

    fn dress(&mut self, team: i32, ctx: &mut Context) {
        if self.dressed.as_ref().is_none_or(|(of, _)| *of != team) {
            if !ctx.models.index_loaded() {
                return;
            }
            self.undress();
            self.dressed = Some((team, arms(team, ctx.models)));
        }
        let Some((_, parts)) = self.dressed.as_ref().filter(|_| !self.arms_on) else { return };
        let all: Vec<Peek> = parts.iter().map(|part| ctx.models.peek(part)).collect();
        if all.iter().any(|one| matches!(one, Peek::Loading)) {
            return;
        }
        let Some(inst) = &mut self.model.inst else { return };
        for one in all {
            if let Peek::Ready(asset) = one {
                let mut part = ModelInstance::new(asset, false);
                (part.shares_look, part.tag) = (true, ARMS_TAG);
                inst.attach(part);
            }
        }
        self.arms_on = true;
    }
}

impl ViewModel for CsViewModel {
    fn update(&mut self, input: Option<&ViewModelInput>, ctx: &mut Context) {
        let info = input.filter(|input| input.visible).zip(items());
        let info = info.and_then(|(input, items)| Some((input, items.by_defindex(input.defindex)?.clone())));
        let Some((input, info)) = info else { return self.model.hide() };
        let fresh = self.model.model != info.view_model;
        // Without its animations it would stay across the view as it was built.
        let moves = |inst: &ModelInstance| inst.animator.as_ref().is_some_and(|a| !a.set().sequences.is_empty());
        if !self.model.ensure(&info.view_model, ctx).is_some_and(|inst| moves(inst)) {
            return self.model.hide();
        }
        if fresh {
            self.arms_on = false;
        }
        self.dress(input.team, ctx);
        let Some(inst) = &mut self.model.inst else { return };
        let now = (input.vm_activity, input.vm_activity_seq);
        if let Some(a) = inst.animator.as_mut().filter(|_| fresh || self.last != Some(now)) {
            let restart = fresh || self.last.is_none_or(|(_, seq)| seq != now.1);
            let (set, roll) = (a.set().clone(), a.random.next_f64());
            a.set_sequence(
                sequence(&set, now.0, roll),
                SequenceOptions { restart, fade: !fresh, ..SequenceOptions::default() },
            );
            self.last = Some(now);
        }
        let share = (input.velocity.x.hypot(input.velocity.y) / 250.0).min(1.0);
        self.bob += ctx.dt * BOB_RATE * share;
        let k = (ctx.dt * SWAY_LAG).min(1.0);
        self.sway_yaw = lerp_angle(self.sway_yaw, input.eye_angles.y, k);
        self.sway_pitch = lerp_angle(self.sway_pitch, input.eye_angles.x, k);
        let amount = BOB_AMOUNT * share;
        let mut at = input.eye_origin;
        at.z += (self.bob * 2.0).sin() * amount * 0.5;
        inst.place(at, Vec3::new(self.sway_pitch, self.sway_yaw, self.bob.sin() * amount), 1.0);
        self.probe.update(ctx.world, ctx.time, &mut inst.look, input.eye_origin, 0.0, false);
        inst.animate(ctx.dt);
        inst.update_matrices();
    }

    fn draw(&self, list: &mut dyn DrawList) {
        if let Some(inst) = self.model.drawn() {
            inst.draw(list, true);
        }
    }

    fn attachment(&self, name: &str) -> Option<Mat4> {
        let inst = self.model.drawn()?;
        let own = if name == "muzzle" { "1" } else { name };
        inst.attachment_matrix(own).or_else(|| inst.attachment_matrix("muzzle_flash"))
    }
}
