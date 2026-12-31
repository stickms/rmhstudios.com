//! What the entity renderer's parts share (render/entities/common.ts): the per-entity state it reads, the world it
//! lights models from and lands ragdolls on, and per-instance lighting.

use super::animator::anim_lod;
use super::math::{SOURCE_UNIT, V3, distance, normalize, src_dir_to_three, src_to_three};
use super::model_material::InstanceLook;
use crate::lighting::{AmbientCube, SunLight};
use source_formats::bsp::BspWorldLight;
use source_formats::math::Vec3;
use std::collections::HashMap;

/// A networked field; a boolean is 0 or 1, as the renderer reads them.
#[derive(Clone, Debug, PartialEq)]
pub enum NetValue {
    Number(f64),
    Text(String),
}

pub type Fields = HashMap<String, NetValue>;

pub fn num(f: &Fields, k: &str, d: f64) -> f64 {
    match f.get(k) {
        Some(NetValue::Number(v)) => *v,
        _ => d,
    }
}
pub fn str_field<'a>(f: &'a Fields, k: &str) -> &'a str {
    match f.get(k) {
        Some(NetValue::Text(v)) => v,
        _ => "",
    }
}
pub fn flag(f: &Fields, k: &str) -> bool {
    match f.get(k) {
        Some(NetValue::Number(v)) => *v != 0.0 && !v.is_nan(),
        Some(NetValue::Text(v)) => !v.is_empty(),
        None => false,
    }
}

/// One networked entity as the renderer sees it, by the schema's field names.
#[derive(Clone, Debug, Default)]
pub struct EntityState {
    pub id: i32,
    /// The net schema's type: "player", "projectile", "sentrygun", "prop", "pickup", "flag", …
    pub kind: String,
    pub fields: Fields,
    /// Overrides `ox/oy/oz` when the caller interpolates it itself.
    pub origin: Option<Vec3>,
    /// Overrides `pitch/yaw/roll`.
    pub angles: Option<Vec3>,
}

impl EntityState {
    pub fn num(&self, k: &str) -> f64 {
        num(&self.fields, k, 0.0)
    }
    pub fn str(&self, k: &str) -> &str {
        str_field(&self.fields, k)
    }
    pub fn flag(&self, k: &str) -> bool {
        flag(&self.fields, k)
    }
    pub fn origin(&self) -> Vec3 {
        self.origin.unwrap_or_else(|| Vec3 { x: self.num("ox"), y: self.num("oy"), z: self.num("oz") })
    }
    pub fn angles(&self) -> Vec3 {
        self.angles.unwrap_or_else(|| Vec3 { x: self.num("pitch"), y: self.num("yaw"), z: self.num("roll") })
    }
    /// TF_COND bit test over the record's `cond0…cond4` words.
    pub fn in_cond(&self, cond: u32) -> bool {
        in_cond(&self.fields, cond)
    }
}

pub fn in_cond(f: &Fields, cond: u32) -> bool {
    let word = source_formats::math::js::to_int32(num(f, &format!("cond{}", cond >> 5), 0.0)) as u32;
    (word >> (cond & 31)) & 1 == 1
}

/// A box trace against the world, in Source units.
#[derive(Clone, Copy, Debug)]
pub struct TraceResult {
    pub fraction: f64,
    pub end_pos: Vec3,
    pub normal: Vec3,
    pub start_solid: bool,
}

/// The map, as models and effects ask after it.
pub trait World {
    fn sample_ambient(&self, pos: Vec3) -> AmbientCube;
    fn sun(&self) -> Option<SunLight> {
        None
    }
    /// The world lights, and what their intensities are multiplied by.
    fn world_lights(&self) -> (&[BspWorldLight], f64) {
        (&[], 1.0)
    }
    /// Whether a cluster may be seen from a point (its PVS).
    fn cluster_visible(&self, _from: Vec3, _cluster: i32) -> bool {
        true
    }
    /// Whether the sun reaches a point.
    fn sun_visible(&self, _pos: Vec3) -> bool {
        true
    }
    fn line_of_sight(&self, _a: Vec3, _b: Vec3) -> bool {
        true
    }
    /// A box of half-width `radius` swept from `from` to `to`; `None` when there is nothing to hit.
    fn trace_box(&self, _from: Vec3, _to: Vec3, _radius: f64) -> Option<TraceResult> {
        None
    }
}

/// Radius (Source units) of the sphere a character is tested against, centred 40 units up.
const LOD_CULL_RADIUS: f64 = 72.0;

/// The animation level of detail of a model at a Source origin: off screen, or by distance from the camera (renderer
/// space, metres).
pub fn model_lod(origin: Vec3, camera: Option<V3>, is_visible: Option<&dyn Fn(Vec3, f64) -> bool>) -> u8 {
    let centre = Vec3 { z: origin.z + 40.0, ..origin };
    let on_screen = is_visible.is_none_or(|f| f(centre, LOD_CULL_RADIUS));
    let d = camera.map_or(0.0, |c| distance(src_to_three(origin), c) / SOURCE_UNIT);
    anim_lod(d, on_screen)
}

/// DWL_FLAGS_INAMBIENTCUBE: the light is already in the leaf ambient cubes.
const DWL_FLAGS_INAMBIENTCUBE: i32 = 0x1;
/// Local lights fainter than this at a model are skipped (lightmap units).
const LOCAL_LIGHT_MIN: f64 = 0.01;

/// A world light vrad left out of the ambient cubes, attenuated to a point (the engine's per-model local lights).
pub fn local_light_at(l: &BspWorldLight, p: Vec3, scale: f64) -> f64 {
    let (dx, dy, dz) = (l.origin.x - p.x, l.origin.y - p.y, l.origin.z - p.z);
    let d2 = dx * dx + dy * dy + dz * dz;
    let d = d2.sqrt();
    let d = if d == 0.0 { 1.0 } else { d };
    if l.radius > 0.0 && d > l.radius {
        return 0.0;
    }
    let facing = -(dx * l.normal.x + dy * l.normal.y + dz * l.normal.z) / d;
    let ratio = if l.kind == 0 {
        // emit_surface: cosine at the emitter over d².
        if facing > 0.0 { facing / d2 } else { 0.0 }
    } else {
        let denom = l.constant_attn + l.linear_attn * d + l.quadratic_attn * d2;
        let mut ratio = if denom > 0.0 { 1.0 / denom } else { 0.0 };
        if l.kind == 2 {
            if facing <= l.stopdot2 {
                ratio = 0.0;
            } else if facing <= l.stopdot {
                let f = (facing - l.stopdot2) / (l.stopdot - l.stopdot2).max(1e-6);
                ratio *= if l.exponent > 0.0 { f.powf(l.exponent) } else { f };
            }
        }
        ratio
    };
    ratio * scale
}

/// Ambient cube, sun and local lights for one instance, sampled again when it has moved 16 units or 0.25 s have
/// passed.
#[derive(Clone, Debug, Default)]
pub struct LightProbe {
    last: Option<(Vec3, f64)>,
}

impl LightProbe {
    pub fn update(
        &mut self,
        world: Option<&dyn World>,
        time: f64,
        look: &mut InstanceLook,
        origin: Vec3,
        height: f64,
        force: bool,
    ) {
        let Some(world) = world else { return };
        if let Some((last, at)) = self.last
            && !force
            && last.distance_sqr(origin) < 256.0
            && time - at < 0.25
            && time >= at
        {
            return;
        }
        self.last = Some((origin, time));
        let p = Vec3 { z: origin.z + height, ..origin };
        let cube = world.sample_ambient(p);
        let sun = world.sun();
        let reaches = sun.is_some() && world.sun_visible(p);
        let sun = sun.unwrap_or_default();
        let dir = src_dir_to_three(Vec3 { x: sun.dir[0], y: sun.dir[1], z: sun.dir[2] });
        look.set_lighting(&cube, dir, sun.color, if reaches { 1.0 } else { 0.0 });
        local_lights(world, p, look);
    }
}

/// The two strongest local lights the point's cluster can see.
fn local_lights(world: &dyn World, p: Vec3, look: &mut InstanceLook) {
    look.local_color = [[0.0; 3]; 2];
    let (lights, scale) = world.world_lights();
    let mut best: [Option<(usize, f64)>; 2] = [None, None];
    for (i, l) in lights.iter().enumerate() {
        if !(0..=2).contains(&l.kind) || l.flags & DWL_FLAGS_INAMBIENTCUBE != 0 {
            continue;
        }
        if l.cluster >= 0 && !world.cluster_visible(p, l.cluster) {
            continue;
        }
        let v = local_light_at(l, p, scale);
        let lum = v * (l.intensity.x + l.intensity.y + l.intensity.z);
        if lum < LOCAL_LIGHT_MIN {
            continue;
        }
        if lum > best[0].map_or(0.0, |b| b.1) {
            best = [Some((i, lum)), best[0]];
        } else if lum > best[1].map_or(0.0, |b| b.1) {
            best[1] = Some((i, lum));
        }
    }
    for (k, b) in best.iter().enumerate() {
        let Some((i, _)) = *b else { continue };
        let l = &lights[i];
        if !world.line_of_sight(p, l.origin) {
            continue;
        }
        let v = local_light_at(l, p, scale);
        look.local_color[k] = [l.intensity.x, l.intensity.y, l.intensity.z].map(|c| (c * v) as f32);
        let to = Vec3 { x: l.origin.x - p.x, y: l.origin.y - p.y, z: l.origin.z - p.z };
        look.local_dir[k] = normalize(src_dir_to_three(to)).map(|c| c as f32);
    }
}

/// Team colours (linear) for glows, tints and fallbacks.
pub fn team_glow(team: i32) -> Option<[f32; 3]> {
    match team {
        2 => Some([0.9, 0.18, 0.12]),
        3 => Some([0.15, 0.35, 0.9]),
        _ => None,
    }
}
