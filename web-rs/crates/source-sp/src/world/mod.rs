//! `world/sp-world.ts`: one map of Half-Life 2 or Portal, its entities, the player, rigid bodies, portals,
//! and what entities ask of them (CGlobalEntityList, CServerGameDLL::GameFrame, IEngineTrace, the event
//! queue, saves and level transitions).
//!
//! One [`SpWorld::step`] is one tick of 0.015 s: the player's command, then thinks, movers and parents, then
//! physics, touches, the queue of inputs, and the sounds of impacts.
//!
//! Every entity ever made stays in `objects`, so that an [`Ent`] goes on naming what the TypeScript's object
//! reference would; `slots` says who has which id now.

mod collision;
pub mod convex_trace;
pub mod events;
pub mod free_space;
mod movers;
pub mod snapshot;
mod touch;

pub use snapshot::{AnimSnapshot, EntitySnapshot, PlayerSnapshot, SpSnapshot, ViewSnapshot};

use crate::assets::SpAssets;
use crate::constants::{PLAYER_ENTITY_ID, SP_GRAVITY, SpGame};
use crate::entities::base::{Ent, Entity, Input, Kind, create_entity};
use crate::entities::{brush, props, triggers};
use crate::level::checkpoint::Checkpoint;
use crate::level::transition::TransitionData;
use crate::math::js_number_to_string;
use crate::physics::{BodyId, BodyInit, PhysicsWorld, PhysicsWorldOptions, phys_group};
use crate::player::{SpPlayer, SpUserCmd};
use crate::portal::service::PortalService;
use crate::save::SpSave;
use events::{SoundEvent, SpEvent};
use source_formats::bsp::BspFile;
use source_formats::keyvalues::BspEntity;
use source_formats::math::{Vec3, js};
use source_sim::collision::MapWorld;
use source_sim::collision::map::{MapCollision, MapCollisionOptions, SOLID_NONE};
use source_sim::collision::prop::{PropCollisionModel, add_bsp_static_props};
use source_sim::constants::{MOVETYPE_WALK, TICK_INTERVAL};
use source_sim::game::damage_info::DamageInfo;
use source_sim::game::entity::{DAMAGE_YES, FSOLID_NOT_SOLID, SOLID_BBOX, SOLID_BSP, collision_group};
use source_sim::game::io::{EventQueue, MAX_EVENTS_PER_SERVICE, QueuedEvent, Target};
use source_sim::game::text::atoi;
use source_sim::random::UniformRandomStream;
use source_sim::types::NO_ENTITY;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;

/// How the map was entered (gpGlobals->eLoadType), which logic_auto's outputs go by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadType {
    New,
    Transition,
    Load,
}

pub struct SpWorldInit {
    pub game: SpGame,
    pub map_name: String,
    pub bsp: Arc<BspFile>,
    pub assets: Rc<dyn SpAssets>,
    /// `None` is a transition when there is one, else a new game.
    pub load_type: Option<LoadType>,
    pub transition: Option<TransitionData>,
    pub seed: i32,
    /// Solver steps to a tick.
    pub substeps: usize,
}

impl SpWorldInit {
    pub fn new(game: SpGame, map_name: &str, bsp: Arc<BspFile>, assets: Rc<dyn SpAssets>) -> Self {
        SpWorldInit {
            game,
            map_name: map_name.into(),
            bsp,
            assets,
            load_type: None,
            transition: None,
            seed: 1,
            substeps: 2,
        }
    }

    /// The map a save goes on in, entered as it was then.
    pub fn from_save(save: &SpSave, bsp: Arc<BspFile>, assets: Rc<dyn SpAssets>) -> Self {
        SpWorldInit { transition: save.transition_data(), ..Self::new(save.game, &save.map, bsp, assets) }
    }
}

/// What a trigger_changelevel asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct ChangeLevel {
    pub map: String,
    pub landmark: String,
    pub transition: TransitionData,
}

/// An input that reached an entity.
#[derive(Clone, Debug, PartialEq)]
pub struct Dispatched {
    pub time: f64,
    pub entity: Ent,
    pub input: String,
    pub value: String,
}

pub struct SpWorld {
    pub game: SpGame,
    pub map_name: String,
    pub bsp: Arc<BspFile>,
    pub assets: Rc<dyn SpAssets>,
    pub load_type: LoadType,
    pub curtime: f64,
    pub tick_count: u32,
    pub(crate) objects: Vec<Entity>,
    slots: Vec<Option<Ent>>,
    /// Ids given back, and when each may be used again.
    free_slots: Vec<(i32, f64)>,
    pub player: Ent,
    pub world_entity: Ent,
    pub map: MapCollision,
    pub physics: PhysicsWorld,
    /// Entities traced as boxes.
    boxes: Vec<Ent>,
    /// Box traces go through the mouths of portals while this is set.
    pub(crate) carving: Cell<bool>,
    pub queue: EventQueue,
    pub portals: PortalService,
    pub events: Vec<SpEvent>,
    /// env_global states, carried from map to map.
    pub globals: BTreeMap<String, f64>,
    /// The active point_viewcontrol.
    pub view_control: Option<Ent>,
    /// The active env_soundscape's name, "" for none.
    pub soundscape: String,
    /// The host loads this map next.
    pub pending_change_level: Option<ChangeLevel>,
    pub checkpoint: Option<Rc<Checkpoint>>,
    start_checkpoint_taken: bool,
    /// point_template and npc_template_maker templates by lower-case name.
    pub templates: HashMap<String, BspEntity>,
    /// Every entity of a template's name.
    pub template_lists: HashMap<String, Vec<BspEntity>>,
    /// Numbers the names of what templates make.
    pub(crate) template_instance: u32,
    random: UniformRandomStream,
    /// Which brush models the map made solid.
    initial_model_solid: Vec<bool>,
    /// Bodies by the entity that owns them, in the order they were given.
    bodies: Vec<(i32, BodyId)>,
    touch: touch::Touches,
    rider: movers::Rider,
    /// Those a KillHierarchy is on its way through.
    pub(crate) killing: Vec<Ent>,
    /// Set to keep every input that reaches an entity.
    pub dispatched: Option<Vec<Dispatched>>,
}

impl std::ops::Index<Ent> for SpWorld {
    type Output = Entity;
    fn index(&self, e: Ent) -> &Entity {
        &self.objects[e.serial as usize]
    }
}

impl std::ops::IndexMut<Ent> for SpWorld {
    fn index_mut(&mut self, e: Ent) -> &mut Entity {
        &mut self.objects[e.serial as usize]
    }
}

type PropModels = HashMap<String, Option<Arc<PropCollisionModel>>>;

fn prop_model(assets: &dyn SpAssets, cache: &mut PropModels, model: &str) -> Option<Arc<PropCollisionModel>> {
    let load = |key: &String| {
        let info = assets.model(key)?;
        let phys = info.physics.as_ref();
        let wide = |h: &Vec<f32>| h.iter().map(|&v| f64::from(v)).collect();
        Some(Arc::new(PropCollisionModel {
            hulls: phys.map(|p| p.hulls.iter().map(wide).collect()).unwrap_or_default(),
            mins: info.mins,
            maxs: info.maxs,
            surface_prop: phys.map_or(&info.surface_prop, |p| &p.surface_prop).clone(),
            contents: 1,
        }))
    };
    cache.entry(model.to_lowercase()).or_insert_with_key(load).clone()
}

/// The world's brushes, displacements and static props as fixed bodies.
fn static_physics(
    physics: &mut PhysicsWorld,
    bsp: &BspFile,
    map: &MapCollision,
    assets: &dyn SpAssets,
    models: &mut PropModels,
) {
    let surfaces = assets.surface_props();
    let of = |material: &str| assets.material(material).surface_prop;
    physics.add_world_brushes(bsp, map.model_brushes(0), brush::PHYSICS_CONTENTS, surfaces, of);
    physics.add_displacements(map.displacements(), surfaces, |ti| {
        let info = usize::try_from(ti).ok().and_then(|i| bsp.tex_info.get(i));
        let data = info.and_then(|t| bsp.tex_data.get(usize::try_from(t.tex_data).ok()?));
        of(data.map_or("", |d| &d.name))
    });
    for p in bsp.static_props.iter().flat_map(|l| &l.props).filter(|p| p.solid != SOLID_NONE) {
        if let Some(m) = prop_model(assets, models, &p.model).filter(|m| !m.hulls.is_empty()) {
            physics.add_static_hulls(&m.hulls, p.origin, p.angles, &surfaces.get(&m.surface_prop));
        }
    }
}

/// `/^template\d+$/i`.
fn is_template_key(k: &str) -> bool {
    let k = k.to_ascii_lowercase();
    k.strip_prefix("template").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

impl SpWorld {
    pub fn new(init: SpWorldInit) -> Self {
        let SpWorldInit { game, map_name, bsp, assets, load_type, transition, seed, substeps } = init;
        let mut models = PropModels::new();
        let mut map = MapCollision::new(&bsp, MapCollisionOptions::default());
        add_bsp_static_props(&mut map, &bsp, |m| prop_model(&*assets, &mut models, m));
        let initial_model_solid = (0..map.model_count()).map(|i| i > 0 && map.is_model_solid(i)).collect();
        let mut physics =
            PhysicsWorld::new(&PhysicsWorldOptions { gravity: SP_GRAVITY, substeps, tick_interval: TICK_INTERVAL });
        static_physics(&mut physics, &bsp, &map, &*assets, &mut models);

        let state = SpPlayer::new(game);
        let hulls =
            [(state.params.hull_min, state.params.hull_max), (state.params.duck_hull_min, state.params.duck_hull_max)];
        let mut player = Entity::new("player", Kind::Player(Box::new(state)));
        player.health = 100.0;
        player.max_health = 100.0;
        player.take_damage = DAMAGE_YES;
        player.collision_group = collision_group::PLAYER;
        player.move_type = MOVETYPE_WALK;
        player.solid = SOLID_BBOX;
        (player.mins, player.maxs) = hulls[0];

        let nobody = Ent { id: 0, serial: 0 };
        let mut w = SpWorld {
            game,
            map_name,
            bsp,
            assets,
            load_type: load_type.unwrap_or(if transition.is_some() { LoadType::Transition } else { LoadType::New }),
            curtime: 0.0,
            tick_count: 0,
            objects: Vec::new(),
            slots: Vec::new(),
            free_slots: Vec::new(),
            player: nobody,
            world_entity: nobody,
            map,
            physics,
            boxes: Vec::new(),
            carving: Cell::new(false),
            queue: EventQueue::default(),
            portals: PortalService::default(),
            events: Vec::new(),
            globals: BTreeMap::new(),
            view_control: None,
            soundscape: String::new(),
            pending_change_level: None,
            checkpoint: None,
            start_checkpoint_taken: false,
            templates: HashMap::new(),
            template_lists: HashMap::new(),
            template_instance: 0,
            random: UniformRandomStream::new(seed),
            initial_model_solid,
            bodies: Vec::new(),
            touch: touch::Touches::default(),
            rider: movers::Rider::default(),
            killing: Vec::new(),
            dispatched: None,
        };
        w.world_entity = w.add(Entity::new("worldspawn", Kind::Plain));
        w.player = w.add(player);
        let [stand, duck] = [(hulls[0], phys_group::PLAYER), (hulls[1], 0)].map(|(hull, membership)| {
            w.create_kinematic_box(PLAYER_ENTITY_ID, hull, Vec3::ZERO, (membership, phys_group::PROP))
        });
        let p = w.p_mut();
        p.phys = Some(stand);
        p.duck_phys = Some(duck);

        w.spawn_map_entities();
        w.place_at_start(transition.as_ref());
        // A changelevel the player begins inside (the way back) waits until the player has left it.
        for e in w.entities() {
            if let Kind::Trigger(_) = w[e].kind {
                triggers::rearm_check(&mut w, e);
            }
        }
        w
    }

    /// MapEntity_ParseAllEntities: templates are kept aside, the rest made, given their keys, spawned and
    /// activated.
    fn spawn_map_entities(&mut self) {
        let bsp = self.bsp.clone();
        let is = |kv: &BspEntity, class: &str| kv.classname().eq_ignore_ascii_case(class);
        let template_names: HashSet<String> = bsp
            .entities
            .iter()
            .filter(|kv| is(kv, "point_template"))
            .flat_map(|kv| &kv.props)
            .filter(|(k, v)| is_template_key(k) && !v.is_empty())
            .map(|(_, v)| v.to_lowercase())
            .collect();
        let mut created = Vec::new();
        for kv in &bsp.entities {
            let class = kv.classname().to_lowercase();
            if class == "worldspawn" {
                let e = self.world_entity;
                self[e].kv = Some(kv.clone());
                continue;
            }
            if class == "player" || class.is_empty() {
                continue;
            }
            let name = kv.get("targetname").unwrap_or("").to_lowercase();
            if !name.is_empty() && template_names.contains(&name) {
                self.templates.entry(name.clone()).or_insert_with(|| kv.clone());
                self.template_lists.entry(name).or_default().push(kv.clone());
                continue;
            }
            // NPCs of an npc_template_maker.
            let flags = js::to_int32(atoi(kv.get("spawnflags").unwrap_or("0")));
            if class.starts_with("npc_") && flags & 2048 != 0 && !name.is_empty() {
                self.templates.insert(name, kv.clone());
                continue;
            }
            let e = self.add(create_entity(&class));
            self.apply_key_values(e, kv.clone());
            created.push(e);
        }
        // Parents are linked where the map has them, before anything spawns and moves (SpawnHierarchicalList).
        for &e in &created {
            let name = std::mem::take(&mut self[e].parent_name);
            if name.is_empty() {
                continue;
            }
            if let Some(p) = self.find_by_name(&name).filter(|&p| p != e) {
                self.set_parent(e, Some(p));
            }
        }
        for &e in &created {
            if !self[e].removed {
                self.spawn(e);
            }
        }
        for e in created {
            if !self[e].removed {
                self.activate(e);
            }
        }
    }

    /// EntSelectSpawnPoint: the master info_player_start, else the first.
    fn place_at_start(&mut self, transition: Option<&TransitionData>) {
        if let Some(t) = transition {
            return self.apply_transition_arrival(t);
        }
        let mut spot: Option<Ent> = None;
        for e in self.entities() {
            if self[e].classname == "info_player_start"
                && spot.is_none_or(|s| self[e].spawnflags & 1 != 0 && self[s].spawnflags & 1 == 0)
            {
                spot = Some(e);
            }
        }
        let (o, a) = spot.map_or((Vec3::ZERO, Vec3::ZERO), |s| (self[s].origin, self[s].angles));
        self.place_player(o, Some(a), None);
    }

    // ─── The entity list ───

    fn allocate_id(&mut self) -> i32 {
        match self.free_slots.iter().position(|&(_, at)| at <= self.curtime) {
            Some(i) => self.free_slots.remove(i).0,
            None => self.slots.len() as i32,
        }
    }

    fn add(&mut self, mut entity: Entity) -> Ent {
        let id = self.allocate_id();
        let e = Ent { id, serial: self.objects.len() as u32 };
        entity.id = id;
        entity.core.serial = e.serial;
        entity.spawn_time = self.curtime;
        self.objects.push(entity);
        self.put_in_slot(e);
        e
    }

    pub(crate) fn put_in_slot(&mut self, e: Ent) {
        let i = e.id as usize;
        if self.slots.len() <= i {
            self.slots.resize(i + 1, None);
        }
        self.slots[i] = Some(e);
    }

    /// CreateEntityByName, its keys, DispatchSpawn and Activate. `init` runs before it spawns.
    pub fn spawn_entity(
        &mut self,
        classname: &str,
        kv: Option<BspEntity>,
        init: impl FnOnce(&mut SpWorld, Ent),
    ) -> Ent {
        let e = self.add(create_entity(classname));
        if let Some(kv) = kv {
            self.apply_key_values(e, kv);
        }
        init(self, e);
        self.spawn(e);
        if !self[e].removed {
            self.activate(e);
        }
        e
    }

    pub fn entity(&self, id: i32) -> Option<Ent> {
        let e = (*self.slots.get(usize::try_from(id).ok()?)?)?;
        (!self[e].removed).then_some(e)
    }

    /// Every entity there is now, by id.
    pub fn entities(&self) -> Vec<Ent> {
        self.slots.iter().flatten().copied().filter(|&e| !self[e].removed).collect()
    }

    fn live(&self) -> impl Iterator<Item = Ent> {
        self.slots.iter().flatten().copied().filter(|&e| !self[e].removed)
    }

    pub fn remove(&mut self, e: Ent) {
        if self[e].removed || e == self.world_entity || e == self.player {
            return;
        }
        self[e].removed = true;
        self.end_touches_of(e);
        self.on_remove(e);
        if let Ok(m @ 1..) = usize::try_from(self[e].bsp_model) {
            self.map.set_model_solid(m, false);
        }
        self.remove_box(e);
        if self.view_control == Some(e) {
            self.view_control = None;
        }
        self.free_slots.push((e.id, self.curtime + 1.0));
    }

    /// CGlobalEntityList::FindEntityByName: !self, !activator, !caller, !player, and a `*` at the end.
    pub fn all_by_name(
        &self,
        name: &str,
        searching: Option<Ent>,
        activator: Option<Ent>,
        caller: Option<Ent>,
    ) -> Vec<Ent> {
        if name.is_empty() {
            return Vec::new();
        }
        let lc = name.to_lowercase();
        if lc.starts_with('!') {
            let e = match lc.as_str() {
                "!self" => searching,
                "!activator" => activator,
                "!caller" => caller,
                "!player" | "!pvsplayer" => Some(self.player),
                _ => None,
            };
            return e.filter(|&e| !self[e].removed).into_iter().collect();
        }
        let named = |e: &Ent| self[*e].targetname_lower();
        match lc.strip_suffix('*') {
            Some(prefix) => self.live().filter(|e| !named(e).is_empty() && named(e).starts_with(prefix)).collect(),
            None => self.live().filter(|e| named(e) == lc).collect(),
        }
    }

    pub fn all_by_classname(&self, classname: &str) -> Vec<Ent> {
        let lc = classname.to_lowercase();
        match lc.strip_suffix('*') {
            Some(prefix) => self.live().filter(|&e| self[e].classname.starts_with(prefix)).collect(),
            None => self.live().filter(|&e| self[e].classname == lc).collect(),
        }
    }

    /// By name, then by class.
    fn targets(&self, name: &str, searching: Option<Ent>, activator: Option<Ent>, caller: Option<Ent>) -> Vec<Ent> {
        if name.is_empty() {
            return Vec::new();
        }
        let named = self.all_by_name(name, searching, activator, caller);
        if named.is_empty() { self.all_by_classname(name) } else { named }
    }

    pub fn find_by_name(&self, name: &str) -> Option<Ent> {
        self.targets(name, None, None, None).first().copied()
    }

    /// What `name` means to `e`.
    pub fn find_for(&self, e: Ent, name: &str, activator: Option<Ent>, caller: Option<Ent>) -> Option<Ent> {
        self.targets(name, Some(e), activator, caller).first().copied()
    }

    /// Queues an input for every entity of a name, or else of a class.
    pub fn fire_input(&mut self, target: &str, input: &str, value: &str, delay: f64, by: Option<Ent>) {
        self.queue.insert(QueuedEvent {
            fire_time: self.curtime + delay,
            target: Target::Name(target.into()),
            input: input.into(),
            value: value.into(),
            activator: by,
            caller: by,
        });
    }

    fn service_queue(&mut self) {
        for _ in 0..MAX_EVENTS_PER_SERVICE {
            let Some(ev) = self.queue.pop_due(self.curtime) else { break };
            let activator = ev.activator.filter(|&e| !self[e].removed);
            let caller = ev.caller.filter(|&e| !self[e].removed);
            let targets = match ev.target {
                Target::Entity(e) => vec![e],
                Target::Name(name) => self.targets(&name, caller, activator, caller),
            };
            let name = ev.input.to_lowercase();
            for e in targets {
                if self[e].removed {
                    continue;
                }
                if let Some(log) = &mut self.dispatched {
                    let (input, value) = (name.clone(), ev.value.clone());
                    log.push(Dispatched { time: self.curtime, entity: e, input, value });
                }
                self.accept_input(e, &Input { name: &name, value: &ev.value, activator, caller });
            }
        }
    }

    // ─── Time and chance ───

    pub fn tick(&self) -> f64 {
        TICK_INTERVAL
    }

    /// 0 to 1.
    pub fn random(&mut self) -> f64 {
        self.random.random_float(0.0, 1.0)
    }

    pub fn random_float(&mut self, lo: f64, hi: f64) -> f64 {
        self.random.random_float(lo, hi)
    }

    // ─── Brush models ───

    fn model_index(&self, e: Ent) -> Option<usize> {
        usize::try_from(self[e].bsp_model).ok().filter(|&m| m > 0)
    }

    pub fn apply_brush_model_bounds(&mut self, e: Ent) {
        let Some(m) = self.model_index(e).filter(|&m| m < self.map.model_count()) else { return };
        let bounds = self.map.model_bounds(m);
        let solid = self.initial_model_solid[m];
        self.map.set_model_entity(m, e.id);
        self.map.set_model_transform(m, self[e].origin, Vec3::ZERO);
        self.map.set_model_solid(m, solid);
        self.map.set_model_contents(m, None);
        let ent = &mut self[e];
        (ent.mins, ent.maxs) = bounds;
        ent.solid = SOLID_BSP;
        if !solid {
            ent.solid_flags |= FSOLID_NOT_SOLID;
        }
    }

    pub fn sync_brush_model(&mut self, e: Ent) {
        if let Some(m) = self.model_index(e) {
            self.map.set_model_transform(m, self[e].origin, self[e].angles);
        }
    }

    pub fn set_brush_solid(&mut self, e: Ent, solid: bool) {
        if let Some(m) = self.model_index(e) {
            self.map.set_model_solid(m, solid);
        }
        let flags = &mut self[e].solid_flags;
        if solid {
            *flags &= !FSOLID_NOT_SOLID;
        } else {
            *flags |= FSOLID_NOT_SOLID;
        }
    }

    pub fn box_touches_entity(&self, e: Ent, mins: Vec3, maxs: Vec3) -> bool {
        if let Some(m) = self.model_index(e) {
            return self.map.box_touches_model(m, mins, maxs);
        }
        let (lo, hi) = (self[e].origin + self[e].mins, self[e].origin + self[e].maxs);
        mins.x < hi.x && maxs.x > lo.x && mins.y < hi.y && maxs.y > lo.y && mins.z < hi.z && maxs.z > lo.z
    }

    pub fn point_in_entity(&self, e: Ent, p: Vec3) -> bool {
        if let Some(m) = self.model_index(e) {
            return self.map.point_in_model(m, p);
        }
        let (lo, hi) = (self[e].origin + self[e].mins, self[e].origin + self[e].maxs);
        p.x >= lo.x && p.x <= hi.x && p.y >= lo.y && p.y <= hi.y && p.z >= lo.z && p.z <= hi.z
    }

    // ─── Bodies ───

    pub fn create_body(&mut self, init: BodyInit) -> Option<BodyId> {
        let assets = self.assets.clone();
        self.physics.create_body(init, assets.surface_props())
    }

    pub fn create_kinematic_box(
        &mut self,
        entity: i32,
        hull: (Vec3, Vec3),
        origin: Vec3,
        groups: (u32, u32),
    ) -> BodyId {
        let assets = self.assets.clone();
        self.physics.create_kinematic_box(entity, hull, origin, groups, assets.surface_props())
    }

    pub fn body_of(&self, id: i32) -> Option<BodyId> {
        self.bodies.iter().find(|(e, _)| *e == id).map(|&(_, b)| b)
    }

    pub fn bodies_by_entity(&self) -> &[(i32, BodyId)] {
        &self.bodies
    }

    pub fn register_body(&mut self, e: Ent, b: BodyId) {
        match self.bodies.iter_mut().find(|(id, _)| *id == e.id) {
            Some(own) => own.1 = b,
            None => self.bodies.push((e.id, b)),
        }
    }

    pub(crate) fn forget_body(&mut self, id: i32) {
        self.bodies.retain(|&(e, _)| e != id);
    }

    /// Takes an entity's body away, out of the player's hands too.
    pub fn unregister_body(&mut self, e: Ent) {
        let Some(b) = self.body_of(e.id) else { return };
        self.forget_body(e.id);
        if self.p().held.is_some_and(|h| h.id == e.id) {
            self.drop_held(false);
        }
        self.physics.remove_body(b);
    }

    /// Puts an entity where its body is.
    pub(crate) fn sync_from_body(&mut self, e: Ent) {
        match self[e].kind {
            Kind::PropPhysics(_) => props::sync_from_body(self, e),
            Kind::Brush(_) => brush::sync_from_body(self, e),
            _ => {}
        }
    }

    pub fn model_of(&self, e: Ent) -> Option<Arc<crate::assets::SpModelInfo>> {
        if self[e].model.is_empty() { None } else { self.assets.model(&self[e].model) }
    }

    // ─── Damage ───

    /// The damage the victim took.
    pub fn damage(
        &mut self,
        victim: Ent,
        amount: f64,
        damage_type: u32,
        attacker: Option<Ent>,
        inflictor: Option<Ent>,
    ) -> f64 {
        let id = |e: Option<Ent>| e.map_or(NO_ENTITY, |e| e.id);
        let info = DamageInfo {
            damage: amount,
            base_damage: amount,
            damage_type,
            attacker: id(attacker),
            inflictor: id(inflictor),
            ..DamageInfo::default()
        };
        self.on_take_damage(victim, &info)
    }

    /// Something breakable loses health; true when none is left.
    pub(crate) fn hurt_by(&mut self, e: Ent, info: &DamageInfo, attacker: Option<Ent>) -> bool {
        self[e].health -= info.damage;
        let health = self[e].health;
        self.fire_value(e, "OnHealthChanged", attacker, &js_number_to_string(js::max(0.0, health)));
        health <= 0.0
    }

    // ─── What the host hears ───

    pub fn emit(&mut self, ev: SpEvent) {
        self.events.push(ev);
    }

    pub fn emit_sound(&mut self, s: SoundEvent) {
        if !s.name.is_empty() {
            self.events.push(SpEvent::Sound(s));
        }
    }

    pub fn drain_events(&mut self) -> Vec<SpEvent> {
        std::mem::take(&mut self.events)
    }

    // ─── The tick ───

    /// One tick; `None` repeats the player's last command.
    pub fn step(&mut self, cmd: Option<SpUserCmd>) {
        if !self.start_checkpoint_taken {
            // Whoever dies before any autosave begins the map again.
            self.start_checkpoint_taken = true;
            self.checkpoint = Some(Rc::new(Checkpoint::capture(self)));
        }
        self.tick_count += 1;
        self.curtime = f64::from(self.tick_count) * TICK_INTERVAL;

        self.run_command(cmd);
        if self.game == SpGame::Portal {
            self.pass_player();
        }

        // What is made meanwhile is reached too.
        let mut i = PLAYER_ENTITY_ID as usize + 1;
        while i < self.slots.len() {
            let e = self.slots[i];
            i += 1;
            let Some(e) = e.filter(|&e| !self[e].removed) else { continue };
            let at = self[e].next_think;
            if at >= 0.0 && at <= self.curtime + 1e-9 {
                self[e].next_think = -1.0;
                self.think(e);
                if self[e].removed {
                    continue;
                }
            }
            self.simulate(e);
            if !self[e].removed && self[e].parent != NO_ENTITY {
                self.follow_parent(e);
            }
        }
        self.carry_rider();

        self.physics.step();
        let mut i = 0;
        while let Some(&(id, b)) = self.bodies.get(i) {
            i += 1;
            if let Some(e) = self.entity(id).filter(|_| !self.physics[b].removed) {
                self.sync_from_body(e);
            }
        }
        if self.game == SpGame::Portal {
            self.pass_bodies();
        }
        self.resolve_player_overlap();

        self.update_touches();
        self.service_queue();
        for imp in self.physics.drain_impacts() {
            self.emit_sound(SoundEvent {
                name: imp.sound,
                entity: Some(imp.entity),
                pos: Some(imp.pos),
                volume: Some(js::min(1.0, imp.speed / 500.0)),
                ..SoundEvent::default()
            });
        }
    }

    // ─── Checkpoints and levels ───

    /// logic_autosave.
    pub fn save_checkpoint(&mut self, dangerous: bool) {
        if self.p().dead || (dangerous && self[self.player].health <= 0.0) {
            return;
        }
        self.checkpoint = Some(Rc::new(Checkpoint::capture(self)));
        self.emit(SpEvent::Autosave { dangerous });
    }

    /// Back to the last checkpoint.
    pub fn reload_after_death(&mut self) {
        let Some(c) = self.checkpoint.clone() else { return };
        c.restore(self);
        self.revive_player();
        self.emit(SpEvent::Reload { from_checkpoint: true });
    }

    pub(crate) fn request_change_level(&mut self, map: String, landmark: String, transition: TransitionData) {
        if self.pending_change_level.is_some() {
            return;
        }
        self.emit(SpEvent::ChangeLevel {
            map: map.clone(),
            landmark: landmark.clone(),
            transition: Box::new(transition.clone()),
        });
        self.pending_change_level = Some(ChangeLevel { map, landmark, transition });
    }
}
