//! The entity renderer (render/entities/index.ts): one renderable per networked entity, made, updated and dropped
//! from the states of each frame; the view model; and the effects the entities and the simulation's events ask for.

use super::common::{EntityState, World, num};
use super::context::{Context, FxCommand, FxQueue};
use super::draw::DrawList;
use super::game::GameData;
use super::loadout_models::{ITEM_DRAW_BUDGET, LoadoutLibrary, WEAPON_ATTACHMENT};
use super::math::{Mat4, QUAT_IDENTITY, V3, distance, mat_from, src_to_three};
use super::model_asset::ModelLibrary;
use super::objects::{FxEntityRenderable, ModelKind, ModelRenderable};
use super::player_renderer::{DeathNotice, PlayerRenderable};
use super::viewmodel::{VIEWMODEL_ENTITY, ViewModelInput, ViewModelRenderer};
use crate::particles::{EffectHost, EffectSystem, ParticleSource};
use source_formats::math::Vec3;
use source_sim::events::{EffectEvent, EffectKind};
use std::collections::HashMap;

/// What a renderable is to the entity renderer.
pub trait EntityRenderable {
    fn update(&mut self, s: &EntityState, ctx: &mut Context);
    fn attachment(&self, name: &str) -> Option<Mat4>;
    fn draw(&self, list: &mut dyn DrawList);
    fn dispose(&mut self, ctx: &mut Context);
    /// A player's death.
    fn on_death(&mut self, _death: &DeathNotice, _ctx: &mut Context) {}
    /// The push a body's ragdoll takes.
    fn on_ragdoll(&mut self, _ev: &EffectEvent) {}
    fn take_footsteps(&mut self) -> Vec<String> {
        Vec::new()
    }
}

/// Another game's view model, drawn in place of TF2's (CS:GO's). `Any`, so that its game can reach its own type to
/// tell it more than [`ViewModelInput`] says.
pub trait ViewModel: std::any::Any {
    /// Once a frame, after the entities; `None` when the host shows no view model.
    fn update(&mut self, input: Option<&ViewModelInput>, ctx: &mut Context);
    fn draw(&self, list: &mut dyn DrawList);
    fn attachment(&self, name: &str) -> Option<Mat4>;
}

/// Another game's renderables; `None` leaves a state to [`create`].
pub type Factory = fn(&EntityState) -> Option<Box<dyn EntityRenderable>>;

/// The frame the host is drawing.
#[derive(Clone, Copy, Default)]
pub struct FrameInfo<'a> {
    pub time: f64,
    pub dt: f64,
    /// −1 for none or a spectator.
    pub local_player: i32,
    pub local_team: i32,
    pub first_person: bool,
    /// The world camera, in the renderer's space.
    pub camera: V3,
    pub visible: Option<&'a dyn Fn(Vec3, f64) -> bool>,
}

fn is_building(kind: &str) -> bool {
    matches!(kind, "sentrygun" | "dispenser" | "teleporter" | "sapper" | "object")
}

fn order(kind: &str) -> u8 {
    match kind {
        "player" => 0,
        k if is_building(k) => 1,
        "flag" => 3,
        _ => 2,
    }
}

fn create(s: &EntityState) -> Option<Box<dyn EntityRenderable>> {
    let model = |kind| Some(Box::new(ModelRenderable::new(s.id, kind)) as Box<dyn EntityRenderable>);
    match s.kind.as_str() {
        "player" => Some(Box::new(PlayerRenderable::new(s.id))),
        "projectile" => model(ModelKind::Projectile),
        "pickup" => model(ModelKind::Pickup),
        "flag" => model(ModelKind::Flag),
        k if is_building(k) => model(ModelKind::Building(k.to_owned())),
        "fx" => Some(Box::new(FxEntityRenderable::new(s.id))),
        "prop" | "entity" | "control_point" => model(ModelKind::Plain),
        _ => None,
    }
}

type Renderables = HashMap<i32, (String, Box<dyn EntityRenderable>)>;

/// Where effects find the entities.
struct Host<'a> {
    renderables: &'a Renderables,
    states: &'a HashMap<i32, EntityState>,
    view_model: &'a ViewModelRenderer,
    own_view: Option<&'a dyn ViewModel>,
    local_player: i32,
    first_person: bool,
}

impl Host<'_> {
    fn find(&self, id: i32, name: &str) -> Option<Mat4> {
        if (id == VIEWMODEL_ENTITY || (id == self.local_player && self.first_person && name == "muzzle"))
            && let Some(m) = match self.own_view {
                Some(own) => own.attachment(name),
                None => self.view_model.attachment(name),
            }
        {
            return Some(m);
        }
        if !name.is_empty()
            && let Some(m) = self.renderables.get(&id).and_then(|r| r.1.attachment(name))
        {
            return Some(m);
        }
        // A held weapon's own attachment has no stand-in.
        if name.starts_with(WEAPON_ATTACHMENT) {
            return None;
        }
        let s = self.states.get(&id)?;
        let mut o = s.origin();
        if s.kind == "player" {
            o.z += if num(&s.fields, "ducked", 0.0) != 0.0 { 30.0 } else { 48.0 };
        }
        Some(mat_from(src_to_three(o), QUAT_IDENTITY))
    }
}

impl EffectHost for Host<'_> {
    fn attachment(&self, entity: i32, name: &str) -> Option<Mat4> {
        self.find(entity, name)
    }
    fn team(&self, entity: i32) -> i32 {
        self.states.get(&entity).map_or(0, |s| s.num("team") as i32)
    }
}

pub struct EntityRenderer<P: ParticleSource> {
    pub models: ModelLibrary,
    pub loadout: LoadoutLibrary,
    pub effects: EffectSystem<P>,
    pub view_model: ViewModelRenderer,
    /// Asked before [`create`] what to draw a new state with.
    pub factory: Option<Factory>,
    /// In place of [`EntityRenderer::view_model`] when set.
    pub own_view: Option<Box<dyn ViewModel>>,
    /// sv_gravity, when replicated.
    pub gravity: Option<f64>,
    renderables: Renderables,
    states: HashMap<i32, EntityState>,
    /// Kills since each player's last death.
    streaks: HashMap<i32, u32>,
    /// Commands asked for outside `sync`.
    queued: FxQueue,
    time: f64,
    dt: f64,
    local_player: i32,
    local_team: i32,
    first_person: bool,
    camera: V3,
    /// Footsteps since the host last took them: player and side.
    pub footsteps: Vec<(i32, String)>,
}

/// Borrows the renderer's parts into a `Context` for the renderables.
macro_rules! context {
    ($me:ident, $data:expr, $world:expr, $visible:expr, $attachment:expr, $streak:expr, $budget:expr) => {
        Context {
            models: &mut $me.models,
            loadout: &mut $me.loadout,
            data: $data,
            world: $world,
            time: $me.time,
            dt: $me.dt,
            local_player: $me.local_player,
            local_team: $me.local_team,
            first_person: $me.first_person,
            camera: Some($me.camera),
            visible: $visible,
            attachment: $attachment,
            gravity: $me.gravity,
            kill_streak: $streak,
            draw_budget: $budget,
            fx: FxQueue::default(),
        }
    };
}

impl<P: ParticleSource> EntityRenderer<P> {
    pub fn new(particles: Option<P>) -> Self {
        EntityRenderer {
            models: ModelLibrary::default(),
            loadout: LoadoutLibrary::default(),
            effects: EffectSystem::new(particles),
            view_model: ViewModelRenderer::default(),
            factory: None,
            own_view: None,
            gravity: None,
            renderables: HashMap::new(),
            states: HashMap::new(),
            streaks: HashMap::new(),
            queued: FxQueue::default(),
            time: 0.0,
            dt: 0.0,
            local_player: -1,
            local_team: 0,
            first_person: true,
            camera: [0.0; 3],
            footsteps: Vec::new(),
        }
    }

    pub fn count(&self) -> usize {
        self.renderables.len()
    }

    /// Updates the entities from this frame's states, then the view model; runs the effects they asked for.
    pub fn frame(
        &mut self,
        f: FrameInfo,
        states: impl IntoIterator<Item = EntityState>,
        view_model: Option<&ViewModelInput>,
        data: &dyn GameData,
        world: Option<&dyn World>,
    ) {
        self.time = f.time;
        self.dt = f.dt.clamp(0.0, 0.1);
        self.local_player = f.local_player;
        self.local_team = f.local_team;
        self.first_person = f.first_person;
        self.camera = f.camera;
        self.states.clear();
        let mut list: Vec<EntityState> = states.into_iter().collect();
        for s in &list {
            self.states.insert(s.id, s.clone());
        }
        // Players nearest the camera first: they get the item draw budget before distant ones.
        let camera = f.camera;
        let far = |s: &EntityState| {
            if s.kind == "player" { distance(src_to_three(s.origin()), camera) } else { 0.0 }
        };
        list.sort_by(|a, b| order(&a.kind).cmp(&order(&b.kind)).then(far(a).total_cmp(&far(b))));
        let mut fx = std::mem::take(&mut self.queued);
        let mut budget = ITEM_DRAW_BUDGET;
        for s in &list {
            let mut entry = self.renderables.remove(&s.id);
            if entry.as_ref().is_some_and(|e| e.0 != s.kind)
                && let Some((_, mut old)) = entry.take()
            {
                self.dispose_one(&mut *old, data, &mut fx);
            }
            let Some((kind, mut r)) = entry
                .or_else(|| self.factory.and_then(|make| make(s)).or_else(|| create(s)).map(|r| (s.kind.clone(), r)))
            else {
                continue;
            };
            {
                let renderables = &self.renderables;
                let states = &self.states;
                let attachment = |id: i32, name: &str| {
                    renderables
                        .get(&id)
                        .and_then(|r| r.1.attachment(name))
                        .or_else(|| states.get(&id).map(|s| mat_from(src_to_three(s.origin()), QUAT_IDENTITY)))
                };
                let streaks = &self.streaks;
                let streak = |id: i32| streaks.get(&id).copied().unwrap_or(0);
                let mut ctx = context!(self, data, world, f.visible, &attachment, &streak, budget);
                r.update(s, &mut ctx);
                budget = ctx.draw_budget;
                fx.0.append(&mut ctx.fx.0);
            }
            self.footsteps.extend(r.take_footsteps().into_iter().map(|side| (s.id, side)));
            self.renderables.insert(s.id, (kind, r));
        }
        let gone: Vec<i32> = self.renderables.keys().copied().filter(|id| !self.states.contains_key(id)).collect();
        for id in gone {
            self.streaks.remove(&id);
            if let Some((_, mut r)) = self.renderables.remove(&id) {
                self.dispose_one(&mut *r, data, &mut fx);
            }
            self.effects.stop_entity(id);
        }
        if let Some(mut own) = self.own_view.take() {
            let attachment = |_: i32, _: &str| None;
            let streak = |_: i32| 0;
            let mut ctx = context!(self, data, world, f.visible, &attachment, &streak, 0);
            own.update(view_model, &mut ctx);
            fx.0.append(&mut ctx.fx.0);
            self.own_view = Some(own);
        } else {
            let hidden = ViewModelInput { defindex: -1, ..Default::default() };
            let attachment = |_: i32, _: &str| None;
            let streak = |_: i32| 0;
            let mut view = std::mem::take(&mut self.view_model);
            let mut ctx = context!(self, data, world, f.visible, &attachment, &streak, 0);
            view.update(view_model.unwrap_or(&hidden), &mut ctx);
            fx.0.append(&mut ctx.fx.0);
            self.view_model = view;
        }
        self.run(fx, world);
    }

    fn dispose_one(&mut self, r: &mut dyn EntityRenderable, data: &dyn GameData, out: &mut FxQueue) {
        let attachment = |_: i32, _: &str| None;
        let streak = |_: i32| 0;
        let mut ctx = context!(self, data, None, None, &attachment, &streak, 0);
        r.dispose(&mut ctx);
        out.0.append(&mut ctx.fx.0);
    }

    fn run(&mut self, fx: FxQueue, world: Option<&dyn World>) {
        let host = Host {
            renderables: &self.renderables,
            states: &self.states,
            view_model: &self.view_model,
            own_view: self.own_view.as_deref(),
            local_player: self.local_player,
            first_person: self.first_person,
        };
        for command in fx.0 {
            match command {
                FxCommand::OneShot { system, place, viewmodel } => {
                    self.effects.one_shot(&system, place, viewmodel, &host);
                }
                FxCommand::Loop { key, system, place, viewmodel } => {
                    self.effects.loop_(&key, &system, place, viewmodel, &host);
                }
                FxCommand::Stop(key) => self.effects.stop(&key),
                FxCommand::Gibs { class, origin, crit } => self.effects.gibs(&class, origin, crit, &host),
            }
        }
        self.effects.update(self.dt, self.time, self.camera, &host, world, &mut self.models);
    }

    /// One effect event of the simulation.
    pub fn effect(&mut self, ev: &EffectEvent) {
        let to = ev.recipients;
        if to.to.is_some_and(|t| t != self.local_player) || to.not_to == Some(self.local_player) {
            return;
        }
        // A body's ragdoll push goes to its renderable.
        if ev.kind == EffectKind::Ragdoll
            && let Some(r) = ev.entity.and_then(|e| self.renderables.get_mut(&e))
        {
            r.1.on_ragdoll(ev);
        }
        let host = Host {
            renderables: &self.renderables,
            states: &self.states,
            view_model: &self.view_model,
            own_view: self.own_view.as_deref(),
            local_player: self.local_player,
            first_person: self.first_person,
        };
        self.effects.handle(ev, &host);
    }

    /// A kill notice.
    pub fn death(&mut self, death: &DeathNotice, data: &dyn GameData) {
        // A streak counts a player's kills since they last died.
        self.streaks.remove(&death.victim);
        if death.attacker > 0 && death.attacker != death.victim {
            *self.streaks.entry(death.attacker).or_default() += 1;
        }
        let Some((kind, mut r)) = self.renderables.remove(&death.victim) else { return };
        {
            let attachment = |_: i32, _: &str| None;
            let streak = |_: i32| 0;
            let mut ctx = context!(self, data, None, None, &attachment, &streak, 0);
            r.on_death(death, &mut ctx);
            let mut asked = ctx.fx.0;
            self.queued.0.append(&mut asked);
        }
        self.renderables.insert(death.victim, (kind, r));
    }

    pub fn attachment(&self, id: i32, name: &str) -> Option<Mat4> {
        Host {
            renderables: &self.renderables,
            states: &self.states,
            view_model: &self.view_model,
            own_view: self.own_view.as_deref(),
            local_player: self.local_player,
            first_person: self.first_person,
        }
        .find(id, name)
    }

    /// Everything alive, handed to the drawing.
    pub fn draw(&self, list: &mut dyn DrawList) {
        let mut ids: Vec<&i32> = self.renderables.keys().collect();
        ids.sort();
        for id in ids {
            self.renderables[id].1.draw(list);
        }
        self.effects.draw(list);
        match &self.own_view {
            Some(own) => own.draw(list),
            None => self.view_model.draw(list),
        }
    }

    pub fn clear(&mut self) {
        self.renderables.clear();
        self.states.clear();
        self.streaks.clear();
        self.queued.0.clear();
        self.effects.clear();
        self.view_model = ViewModelRenderer::default();
    }
}
