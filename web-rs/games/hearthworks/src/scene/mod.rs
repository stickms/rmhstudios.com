//! The town in three dimensions (`ui/scene/`): what stands in it, the camera, and which tile a finger is on. It is
//! made of `gl`'s nodes, so that it is built and picked from in a plain `cargo test`; only drawing needs a browser.

mod figure;
pub mod mesh;
mod models;
mod people;

use gl::{
    Camera, Clear, Frame, Geometry, Id, Instance, Instances, Light, Material, Node, Scene, Side, Tone, Vec2, Vec3,
    View, shape, vec2, vec3,
};

use crate::engine::city_cells::*;
use crate::engine::helpers::crop_stage;
use crate::engine::ids::*;
use crate::engine::math::round;
use crate::engine::nav::tile_top;
use crate::engine::types::{Event, Tile, World};
use crate::play::camera::Pose;
use crate::play::city_input::{brush_rect, road_tiles};
use crate::play::rig::Rig;
use crate::play::store::{Store, Tool, ViewKind};
use mesh::{Mesh, rgb};
use models::{Batches, Placed};
use people::People;

/// Stable per-tile chance, so that trees differ (`Scene.tsx`'s own hash).
fn chance(x: i64, z: i64, salt: i64) -> f32 {
    let mut h = ((x + 374_761_393) as i32).wrapping_mul(668_265_263)
        ^ ((z + 1_274_126_177) as i32).wrapping_mul(2_246_822_519_u32 as i32)
        ^ salt as i32;
    h = (h ^ ((h as u32) >> 13) as i32).wrapping_mul(1_274_126_177);
    (f64::from((h ^ ((h as u32) >> 16) as i32) as u32) / 4_294_967_296.0) as f32
}

fn geometry(of: &Mesh) -> Geometry {
    let three = |v: &[f64; 3]| vec3(v[0] as f32, v[1] as f32, v[2] as f32);
    let mut made = Geometry::new(
        of.positions.iter().map(three).collect(),
        of.normals.iter().map(three).collect(),
        Vec::new(),
        of.indices.clone(),
    );
    made.colors = of.colors.iter().map(|c| three(c).extend(1.0)).collect();
    made
}

/// The road beside a lot, which its front (+z) is turned to.
fn facing(w: &World, x: i64, z: i64) -> f32 {
    use std::f32::consts::{FRAC_PI_2, PI};
    [(0, 1, 0.0), (1, 0, FRAC_PI_2), (-1, 0, -FRAC_PI_2), (0, -1, PI)]
        .iter()
        .find(|(dx, dz, _)| cell_road(cell_at(w, x + dx, z + dz)))
        .map_or(0.0, |&(_, _, turn)| turn)
}

/// The names of the models, so that one can be asked for without writing it anew each time.
fn model(kind: &str, of: &str) -> String {
    [kind, ":", of].concat()
}

/// Whether the armed stroke would do something on a tile: for the preview's colour, the rules have the last word.
fn would(w: &World, tool: Tool, x: i64, z: i64) -> bool {
    if x < 0 || z < 0 || x >= w.size || z >= w.size || w.buildings.iter().any(|b| b.x == x && b.z == z) {
        return false;
    }
    let cell = cell_at(w, x, z);
    if cell_level(cell) > 0 || cell_utility(cell).is_some() {
        return false;
    }
    let ground = w.terrain[(z * w.size + x) as usize];
    match tool {
        Tool::Road => matches!(ground, TerrainKind::Grass | TerrainKind::Sand),
        Tool::Zone { zone } => ground == TerrainKind::Grass && !cell_road(cell) && cell_zone(cell) != Some(zone),
        _ => false,
    }
}

pub struct Town3d {
    pub scene: Scene,
    root: Id<Node>,
    ground: Id<Node>,
    roads: Id<Node>,
    zones: Id<Node>,
    sun: Id<Node>,
    trees: (Id<Node>, Batches),
    lots: (Id<Node>, Batches),
    hover: Id<Node>,
    stroke: Id<Instances>,
    people: People,
    camera: Camera,
    /// Which town and which state of it stand, and whether with the planning marks.
    stood: Option<(u64, u64, bool)>,
}

impl Town3d {
    pub fn new() -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());
        let empty = scene.geometry(Geometry::default());
        let soil = scene.material(Material::standard(Vec3::ONE).rough(0.95).vertex_colors());
        let ground = scene.add(root, Node::mesh(empty, soil).always());
        let pads = scene.material(Material::standard(Vec3::ONE).rough(0.95).vertex_colors());
        let zones = scene.add(root, Node::mesh(empty, pads).order(1).always());
        let paving = scene.material(Material::standard(Vec3::ONE).rough(0.9).vertex_colors().side(Side::Both));
        let roads = scene.add(root, Node::mesh(empty, paving).order(1).always());
        scene.add(root, Node::light(Light::Ambient(Vec3::splat(1.7))));
        let sun = scene.add(root, Node::light(Light::sun(Vec3::splat(1.3))));
        let trees = (scene.add(root, Node::group()), Batches::default());
        let lots = (scene.add(root, Node::group()), Batches::default());
        let square = scene.geometry(shape::plane(0.96, 0.96, 1, 1).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0));
        let shade = scene.material(Material::basic(gl::hex(rgb("ink"))).clear(0.3).depth(false));
        let hover = scene.add(root, Node::mesh(square, shade).order(2).hidden());
        let small = scene.geometry(shape::plane(0.92, 0.92, 1, 1).turned(-std::f32::consts::FRAC_PI_2, 0.0, 0.0));
        let ghost = scene.material(Material::basic(Vec3::ONE).clear(0.55).depth(false));
        let stroke = scene.instances(Instances::default());
        scene.add(root, Node::many(small, ghost, stroke).order(3));
        let people = People::new(&mut scene, root);
        let camera = Camera::new(6.0, 0.3, 900.0);
        Self { scene, root, ground, roads, zones, sun, trees, lots, hover, stroke, people, camera, stood: None }
    }

    fn lay(&mut self, node: Id<Node>, made: &Mesh) {
        let gl::What::Mesh(old, material) = self.scene[node].what else { return };
        let new = self.scene.geometry(geometry(made));
        self.scene[node].what = gl::What::Mesh(new, material);
        // The one empty geometry all three begin with is left where it is.
        if self.scene.get_geometry(old).is_some_and(|g| !g.positions.is_empty()) {
            self.scene.drop_geometry(old);
        }
    }

    /// Brings what stands up to the town as it is.
    pub fn sync(&mut self, store: &Store) {
        let w = &store.world;
        let markers = store.view == ViewKind::Iso;
        let now = (store.worlds, store.rev, markers);
        if self.stood == Some(now) {
            return;
        }
        let another = self.stood.is_none_or(|(world, ..)| world != store.worlds);
        self.stood = Some(now);
        if another {
            self.people.clear(&mut self.scene);
            self.lay(self.ground, &mesh::terrain(w));
            let mid = (w.size - 1) as f32 / 2.0;
            self.scene[self.sun].at = vec3(mid + 10.0, 16.0, mid + 6.0);
            let mut trees = Vec::new();
            for z in 0..w.size {
                for x in 0..w.size {
                    if w.terrain[(z * w.size + x) as usize] != TerrainKind::Forest {
                        continue;
                    }
                    trees.push(Placed {
                        model: if chance(x, z, 1) > 0.5 { "pine" } else { "tree" },
                        at: vec3(
                            x as f32 + (chance(x, z, 2) - 0.5) * 0.3,
                            tile_top(w, x as f64, z as f64) as f32,
                            z as f32 + (chance(x, z, 3) - 0.5) * 0.3,
                        ),
                        scale: 0.85 + chance(x, z, 4) * 0.4,
                        turn: 0.0,
                    });
                }
            }
            self.trees.1.show(&mut self.scene, self.trees.0, &trees);
        }
        self.lay(self.roads, &mesh::roads(w));
        self.lay(self.zones, &mesh::zones(w));
        self.stand(w, markers);
    }

    /// Lots, utilities, the green, buildings and crops.
    fn stand(&mut self, w: &World, markers: bool) {
        let n = w.size;
        let hub = n / 2;
        let mut free = !w.buildings.iter().any(|b| b.x == hub && b.z == hub);
        // (model, x, z, height above the tile, scale, turn)
        let mut all: Vec<(String, i64, i64, f32, f32, f32)> = Vec::new();
        for (i, &cell) in w.city.cells.iter().enumerate() {
            let (x, z) = (i as i64 % n, i as i64 / n);
            let level = cell_level(cell);
            if let Some(zone) = cell_zone(cell).filter(|_| level > 0) {
                all.push((["lot:", zone.word(), ":", &level.to_string()].concat(), x, z, 0.0, 1.0, facing(w, x, z)));
                let flags = w.city.flags[i];
                if markers && (flags & FLAG_POWERED == 0 || flags & FLAG_WATERED == 0) {
                    all.push(("marker:unserved".into(), x, z, 0.0, 1.0, 0.0));
                }
                free &= (x, z) != (hub, hub);
            } else if let Some(utility) = cell_utility(cell) {
                all.push((model("utility", utility.word()), x, z, 0.0, 1.0, facing(w, x, z)));
                free &= (x, z) != (hub, hub);
            }
        }
        if free {
            let lift = if cell_road(cell_at(w, hub, hub)) { 0.04 } else { 0.0 };
            all.push(("city:green".into(), hub, hub, lift, 1.0, 0.0));
        }
        for b in &w.buildings {
            let turn = b.rot as f32 * std::f32::consts::FRAC_PI_2;
            all.push((model("building", b.kind.word()), b.x, b.z, 0.0, 1.0, turn));
        }
        for crop in &w.crops {
            let growth = crop_stage(w.tick, crop) as f32 / crop.kind.def().stages as f32;
            all.push((model("crop", crop.kind.word()), crop.x, crop.z, 0.1, 0.3 + 0.7 * growth, 0.0));
        }
        let placed: Vec<Placed> = all
            .iter()
            .map(|(model, x, z, lift, scale, turn)| Placed {
                model,
                at: vec3(*x as f32, tile_top(w, *x as f64, *z as f64) as f32 + lift, *z as f32),
                scale: *scale,
                turn: *turn,
            })
            .collect();
        self.lots.1.show(&mut self.scene, self.lots.0, &placed);
    }

    /// What moves by itself, a frame on.
    pub fn frame(&mut self, store: &Store, rig: &Rig, events: &[Event], dt_ms: f64, now: f64) {
        self.sync(store);
        self.people.told(&mut self.scene, &store.world, events, now);
        self.people.frame(&mut self.scene, &store.world, rig, dt_ms, now);
        self.look(rig.pose());
    }

    pub fn look(&mut self, pose: Pose) {
        let three = |v: [f64; 3]| vec3(v[0] as f32, v[1] as f32, v[2] as f32);
        self.camera.fov = pose.fov as f32;
        self.camera.at = three(pose.position);
        self.camera.aim(three(pose.target), Vec3::Y);
    }

    /// The tile under a point of a canvas this large.
    pub fn pick(&mut self, store: &Store, x: f64, y: f64, width: f64, height: f64) -> Option<Tile> {
        if width <= 0.0 || height <= 0.0 {
            return None;
        }
        self.sync(store);
        self.scene.settle(self.root);
        let on = vec2((x / width * 2.0 - 1.0) as f32, (1.0 - y / height * 2.0) as f32);
        let ray = self.camera.ray(on, (width / height) as f32);
        let hit = self.scene.hits(&ray, self.ground).into_iter().next()?;
        // A hair into the face, so that a cliff answers for the tile it is the side of.
        let inside = hit.point - hit.normal * 0.001;
        let tile = Tile { x: round(f64::from(inside.x)) as i64, z: round(f64::from(inside.z)) as i64 };
        let size = store.world.size;
        (tile.x >= 0 && tile.z >= 0 && tile.x < size && tile.z < size).then_some(tile)
    }

    /// Where the top of a tile is on a canvas this large.
    pub fn on_screen(&self, store: &Store, tile: Tile, width: f64, height: f64) -> Option<(f64, f64)> {
        let top = tile_top(&store.world, tile.x as f64, tile.z as f64);
        let at = vec3(tile.x as f32, top as f32, tile.z as f32);
        let seen: Vec2 = self.camera.project(at, (width / height) as f32)?.truncate();
        Some(((f64::from(seen.x) + 1.0) / 2.0 * width, (1.0 - f64::from(seen.y)) / 2.0 * height))
    }

    /// The tile a tool would act on, and the tiles a drag would.
    pub fn show_aim(&mut self, store: &Store, hover: Option<Tile>, stroke: Option<(Tile, Tile)>) {
        let w = &store.world;
        let top = |t: Tile| tile_top(w, t.x as f64, t.z as f64) as f32;
        let armed = hover.filter(|_| store.tool != Tool::Inspect && stroke.is_none());
        let node = &mut self.scene[self.hover];
        node.visible = armed.is_some();
        if let Some(t) = armed {
            node.at = vec3(t.x as f32, top(t) + 0.03, t.z as f32);
        }
        let tiles = match stroke {
            None => Vec::new(),
            Some((from, to)) if store.tool == Tool::Road => road_tiles(from, to),
            Some((from, to)) => {
                let [x, z, x2, z2] = brush_rect(from, to);
                (z.min(z2)..=z.max(z2)).flat_map(|z| (x.min(x2)..=x.max(x2)).map(move |x| Tile { x, z })).collect()
            }
        };
        let (ok, not) = (gl::hex(rgb("deepTeal")), gl::hex(rgb("blush")));
        self.scene[self.stroke].0 = tiles
            .into_iter()
            .map(|t| {
                let at = vec3(t.x as f32, top(t) + 0.05, t.z as f32);
                let color = if would(w, store.tool, t.x, t.z) { ok } else { not };
                Instance::new(gl::place(at, gl::Quat::IDENTITY, Vec3::ONE)).tinted(color)
            })
            .collect();
    }

    /// How many solids stand (trees, and lots and buildings) and how many figures.
    pub fn counts(&self) -> (usize, usize, usize) {
        (self.trees.1.count(&self.scene), self.lots.1.count(&self.scene), self.people.count())
    }

    pub fn picture(&self) -> Frame {
        let sky: Vec3 = gl::hex(rgb("sky"));
        Frame::of(View::new(self.root, self.camera).clear(Clear::Color(sky))).tone(Tone::Aces, 1.0)
    }
}

impl Default for Town3d {
    fn default() -> Self {
        Self::new()
    }
}
