//! The map renderer (render/world-renderer.ts): world brushes and displacements (lightmapped, chunked by material and
//! space, PVS culled), brush entity models, the 2D sky, the 3D skybox, static props and fog.
//!
//! What it makes is a `gl::Scene`, so it works, and is tested, without a browser; a `gl::Renderer` puts it on a
//! canvas. Each frame: 2D sky (depth off) → 3D skybox (its area's geometry and props, scaled by sky_camera around its
//! origin, with its own fog) → the world → the view model.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN goes the way the TypeScript takes it

use crate::Detail;
use crate::camera::{SourceCamera, source_fov_to_vertical};
use crate::coords::{SOURCE_UNIT, camera_rotation, src_to_gl, transform_matrix};
use crate::entities::common::World;
use crate::geometry::{
    ChunkData, WorldGeometryOptions, build_overlay_chunks, build_world_chunks, clusters_visible, leaf_clusters,
    leaves_in_box, normalize_material_name, unpatch_material_name,
};
use crate::lighting::{AmbientCube, AmbientOptions, SunLight, find_sun, numbers, sample_ambient_cube};
use crate::lightmap::{LightmapAtlas, LightmapAtlasOptions, build_lightmap_atlas, hdr_to_ldr_scale, measure_hdr_scale};
use crate::manifest::{Game, Lighting, MapManifest, MapMaterial};
use crate::materials::{DebugView, WORLD_FRAG, WORLD_VERT, fallback_material, gamma_to_linear, surface};
use crate::props::{PropsOptions, PropsTarget, StaticProps};
use crate::sky::{SKY_COLOR, SKY_FACES, SKY_FRAG, SKY_INDICES, SKY_VERT, half_height, sky_quad};
use crate::textures::TextureCache;
use gl::texture::Format;
use gl::{
    Attribute, Blend, Camera, Clear, Frame, Geometry, Id, Material, Node, Scene, Shader, Side, Texture, Uniforms, View,
};
use source_formats::bsp::{BspFile, BspWorldLight, decompress_vis, find_leaf, vis_test};
use source_formats::displacement::build_displacements;
use source_formats::fs::AssetSource;
use source_formats::keyvalues::BspEntity;
use source_formats::math::{QAngle, Vec3, js};
use source_formats::model::Model;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// Entity classes whose brush model is not drawn by default.
const HIDDEN_BRUSH_CLASSES: [&str; 16] = [
    "func_respawnroomvisualizer",
    "func_respawnroom",
    "func_regenerate",
    "func_nobuild",
    "func_areaportal",
    "func_areaportalwindow",
    "func_occluder",
    "func_clip_vphysics",
    "func_precipitation",
    "func_dustcloud",
    "func_dustmotes",
    "func_vehicleclip",
    "func_ladderendpoint",
    "func_capturezone",
    "func_flagdetectionzone",
    "func_upgradestation",
];

/// Brush entity classes whose "angles" key is a move direction, not a rotation.
const MOVEDIR_CLASSES: [&str; 4] = ["func_door", "func_movelinear", "func_button", "func_water_analog"];

const LEAF_FLAGS_SKY: u8 = 0x1;
const CONTENTS_WATER: i32 = 0x20;
const CONTENTS_SLIME: i32 = 0x10;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogParams {
    /// Linear.
    pub color: [f64; 3],
    /// Metres.
    pub start: f64,
    pub end: f64,
    pub max_density: f64,
}

#[derive(Default)]
pub struct WorldOptions<'a> {
    /// The lighting lump; else the manifest's, else LDR when present.
    pub lighting: Option<Lighting>,
    /// HDR → LDR brightness (else measured when both lumps exist, else by game).
    pub hdr_scale: Option<f64>,
    /// The game, when there is no manifest to say.
    pub game: Option<Game>,
    /// Split a chunk while it has more triangles than this (0: 4096).
    pub max_chunk_tris: usize,
    pub debug_view: DebugView,
    /// Whether the sun reaches a Source point (static prop lighting).
    pub sun_visible: Option<&'a dyn Fn(Vec3) -> bool>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorldStats {
    pub chunks: usize,
    pub sky_chunks: usize,
    /// World chunks in the camera's PVS.
    pub pvs_chunks: usize,
    pub materials: usize,
    pub vertices: usize,
    pub triangles: usize,
    /// Width, height and luxels of the lightmap atlas.
    pub lightmap: (usize, usize, usize),
    /// The camera's leaf and cluster at the last update.
    pub leaf: Option<usize>,
    pub cluster: i32,
}

struct ChunkNode {
    node: Id<Node>,
    model: usize,
    sky3d: bool,
    clusters: Vec<u32>,
}

struct BrushModel {
    node: Id<Node>,
    shown: bool,
    clusters: Vec<u32>,
}

struct SkyCam {
    /// GL.
    origin: [f64; 3],
    scale: f64,
    fog: Option<FogParams>,
}

pub struct WorldRenderer {
    pub bsp: Arc<BspFile>,
    pub manifest: Option<Arc<MapManifest>>,
    /// The main world: add game things under it.
    pub root: Id<Node>,
    /// The 3D skybox, scaled into place.
    pub sky_root: Id<Node>,
    /// Drawn over the world with the view model's field of view.
    pub viewmodel_root: Id<Node>,
    sky2d_root: Id<Node>,
    pub sun: Option<SunLight>,
    pub hdr: bool,
    pub light_scale: f64,
    pub stats: WorldStats,
    pub props: StaticProps,
    /// PVS culling (a debugging switch).
    pub pvs_enabled: bool,

    textures: TextureCache,
    acquired: Vec<String>,
    world_shared: Id<Uniforms>,
    sky_shared: Id<Uniforms>,
    resolved: HashMap<String, MapMaterial>,
    materials: HashMap<(String, bool, bool), Id<Material>>,
    shaders: HashMap<Vec<&'static str>, Id<Shader>>,
    geometries: Vec<Id<Geometry>>,
    own_materials: Vec<Id<Material>>,
    own_shaders: Vec<Id<Shader>>,
    lightmap: Id<Texture>,
    chunks: Vec<ChunkNode>,
    brushes: HashMap<usize, BrushModel>,
    sky3d: Option<SkyCam>,
    world_fog: Option<FogParams>,
    water_fog: Option<FogParams>,
    last_cluster: i32,
    pvs_row: Option<Vec<u8>>,
    camera_leaf: usize,
    /// Where a model's lights were last looked for from, and which clusters that sees; none sees all.
    lit_row: RefCell<Option<(Vec3, Option<Vec<u8>>)>>,
}

impl World for WorldRenderer {
    fn sample_ambient(&self, pos: Vec3) -> AmbientCube {
        WorldRenderer::sample_ambient(self, pos)
    }
    fn sun(&self) -> Option<SunLight> {
        self.sun
    }
    fn world_lights(&self) -> (&[BspWorldLight], f64) {
        if self.hdr && !self.bsp.world_lights_hdr.is_empty() {
            (&self.bsp.world_lights_hdr, self.light_scale)
        } else {
            (&self.bsp.world_lights, 1.0)
        }
    }
    fn cluster_visible(&self, from: Vec3, cluster: i32) -> bool {
        // Asked for every light of the map from one place after another.
        let mut row = self.lit_row.borrow_mut();
        if row.as_ref().is_none_or(|had| had.0 != from) {
            let own = self.bsp.leafs.cluster.get(find_leaf(&self.bsp, from, 0)).map_or(-1, |&c| i32::from(c));
            let vis = self.bsp.visibility.as_ref().filter(|_| own >= 0);
            *row = Some((from, vis.map(|vis| decompress_vis(vis, own, 0))));
        }
        row.as_ref().and_then(|had| had.1.as_deref()).is_none_or(|row| vis_test(row, cluster))
    }
}

fn vec_of(s: Option<&str>) -> Option<[f64; 3]> {
    let p = numbers(s?)?;
    Some([*p.first()?, *p.get(1)?, *p.get(2)?])
}

fn number_of(s: Option<&str>, default: f64) -> f64 {
    s.map_or(default, |s| s.trim().parse().unwrap_or(f64::NAN))
}

/// env_fog_controller and sky_camera fog keys (distances scaled by `scale`, metres out).
pub fn parse_fog(e: &BspEntity, scale: f64) -> Option<FogParams> {
    if e.get("fogenable").unwrap_or("0") == "0" {
        return None;
    }
    let col = vec_of(e.get("fogcolor")).unwrap_or([128.0; 3]);
    let start = number_of(e.get("fogstart"), 0.0);
    let end = number_of(e.get("fogend"), 0.0);
    if !(end > start) {
        return None;
    }
    let density = number_of(e.get("fogmaxdensity"), 1.0);
    Some(FogParams {
        color: col.map(|c| gamma_to_linear(c / 255.0)),
        start: start * scale * SOURCE_UNIT,
        end: end * scale * SOURCE_UNIT,
        max_density: if density.is_finite() && density > 0.0 { density.min(1.0) } else { 1.0 },
    })
}

fn set_fog(scene: &mut Scene, shared: Id<Uniforms>, fog: Option<FogParams>) {
    let u = &mut scene[shared];
    let range = fog.map_or(gl::vec2(1.0, 0.0), |f| gl::vec2(f.start as f32, f.end as f32));
    if let Some(f) = fog {
        let [r, g, b] = f.color.map(|v| v as f32);
        u.set("uMapFog", gl::vec4(r, g, b, f.max_density as f32));
    }
    u.set("uMapFogRange", range);
}

fn gl_vec(v: [f64; 3]) -> gl::Vec3 {
    gl::vec3(v[0] as f32, v[1] as f32, v[2] as f32)
}

/// The atlas's pixels go to the scene; its layout stays for building the geometry.
fn lightmap_texture(atlas: &mut LightmapAtlas) -> Texture {
    let data = std::mem::take(&mut atlas.data);
    let mut t = Texture::data(atlas.width as u32, atlas.height as u32, Format::Rgba8, data);
    t.smooth = true;
    t
}

fn chunk_geometry(c: &ChunkData) -> Geometry {
    let v3 = |a: &[f32]| a.as_chunks::<3>().0.iter().map(|p| gl::vec3(p[0], p[1], p[2])).collect::<Vec<_>>();
    let mut g = Geometry::new(
        v3(&c.positions),
        v3(&c.normals),
        c.uvs.as_chunks::<2>().0.iter().map(|p| gl::vec2(p[0], p[1])).collect(),
        c.indices.clone(),
    );
    g.colors = c.colors.as_chunks::<4>().0.iter().map(|p| gl::vec4(1.0, 1.0, 1.0, f32::from(p[3]) / 255.0)).collect();
    g.extra.push(Attribute { name: "aLmUv", size: 2, data: c.uv2s.clone() });
    g
}

impl WorldRenderer {
    /// Builds a map into `scene`. `assets` gives the textures it has; the rest are asked for under `asset_url`.
    pub fn new(
        scene: &mut Scene,
        bsp: Arc<BspFile>,
        manifest: Option<Arc<MapManifest>>,
        assets: Option<&dyn AssetSource>,
        asset_url: &str,
        opts: &WorldOptions,
    ) -> WorldRenderer {
        let game = opts.game.or(manifest.as_ref().map(|m| m.game)).unwrap_or_default();

        // Lighting lump and calibration.
        let lighting = opts.lighting.or(manifest.as_ref().map(|m| m.lighting)).unwrap_or(if bsp.lighting.is_empty() {
            Lighting::Hdr
        } else {
            Lighting::Ldr
        });
        let hdr = lighting == Lighting::Hdr && !bsp.lighting_hdr.is_empty();
        let light_scale = if hdr {
            opts.hdr_scale.or_else(|| measure_hdr_scale(&bsp, 5)).unwrap_or_else(|| hdr_to_ldr_scale(game))
        } else {
            1.0
        };
        let sun = find_sun(&bsp, hdr, light_scale);
        let mut atlas = build_lightmap_atlas(&bsp, LightmapAtlasOptions { hdr, scale: light_scale, max_size: 4096 });

        // 3D skybox and fog, from the entity lump (the manifest's sky camera wins).
        let sky_cam_ent = bsp.entities.iter().find(|e| e.classname() == "sky_camera");
        let manifest_cam = manifest.as_ref().and_then(|m| m.sky.as_ref()).and_then(|s| s.camera);
        let cam_origin = manifest_cam.map(|c| c.origin).or_else(|| vec_of(sky_cam_ent?.get("origin")));
        let cam_scale =
            manifest_cam.map(|c| c.scale).unwrap_or_else(|| number_of(sky_cam_ent.and_then(|e| e.get("scale")), 16.0));
        let cam_scale = if cam_scale > 0.0 { cam_scale } else { 16.0 };
        let mut sky_area = None;
        if let Some([x, y, z]) = cam_origin {
            let leaf = find_leaf(&bsp, Vec3::new(x, y, z), 0);
            if bsp.leafs.cluster.get(leaf).is_some_and(|&c| c >= 0) {
                sky_area = bsp.leafs.area.get(leaf).map(|&a| i32::from(a));
            }
        }
        let sky3d = cam_origin.filter(|_| sky_area.is_some()).map(|[x, y, z]| SkyCam {
            origin: src_to_gl(Vec3::new(x, y, z)),
            scale: cam_scale,
            fog: sky_cam_ent.and_then(|e| parse_fog(e, cam_scale)),
        });
        let world_fog =
            bsp.entities.iter().find(|e| e.classname() == "env_fog_controller").and_then(|e| parse_fog(e, 1.0));

        let root = scene.add(None, Node::group().named("world"));
        let mut sky_node = Node::group().named("sky3d");
        if let Some(s) = &sky3d {
            let k = s.scale as f32;
            sky_node.scale = gl::vec3(k, k, k);
            sky_node.at = gl_vec(s.origin.map(|o| -o * s.scale));
        }
        let sky_root = scene.add(None, sky_node);
        let viewmodel_root = scene.add(None, Node::group().named("viewmodel"));
        let sky2d_root = scene.add(None, Node::group().named("sky2d"));
        let stats =
            WorldStats { lightmap: (atlas.width, atlas.height, atlas.luxels), cluster: -1, ..WorldStats::default() };
        let lightmap = scene.texture(lightmap_texture(&mut atlas));
        let shared = |scene: &mut Scene| {
            let mut u = Uniforms::default()
                .with("uLightmap", lightmap)
                .with("uTime", 0.0)
                .with("uMapFog", gl::Vec4::ZERO)
                .with("uMapFogRange", gl::vec2(1.0, 0.0))
                .with("uPropSunDir", gl::Vec3::Y)
                .with("uPropSunColor", gl::Vec3::ZERO);
            if let Some(sun) = sun {
                let [x, y, z] = sun.dir;
                u.set("uPropSunDir", gl_vec([y, z, x]));
                u.set("uPropSunColor", gl_vec(sun.color));
            }
            scene.share(u)
        };
        let world_shared = shared(scene);
        let sky_shared = shared(scene);
        set_fog(scene, sky_shared, sky3d.as_ref().and_then(|s| s.fog));

        let mut out = WorldRenderer {
            props: StaticProps::collect(
                &bsp,
                &PropsOptions {
                    sun,
                    sun_visible: opts.sun_visible,
                    hdr,
                    light_scale,
                    sky_area: if sky3d.is_some() { sky_area } else { None },
                },
            ),
            bsp,
            manifest,
            root,
            sky_root,
            viewmodel_root,
            sky2d_root,
            sun,
            hdr,
            light_scale,
            stats,
            pvs_enabled: true,
            textures: TextureCache::new(asset_url),
            acquired: Vec::new(),
            world_shared,
            sky_shared,
            resolved: HashMap::new(),
            materials: HashMap::new(),
            shaders: HashMap::new(),
            geometries: Vec::new(),
            own_materials: Vec::new(),
            own_shaders: Vec::new(),
            lightmap,
            chunks: Vec::new(),
            brushes: HashMap::new(),
            sky3d,
            world_fog,
            water_fog: None,
            last_cluster: -2,
            pvs_row: None,
            camera_leaf: usize::MAX,
            lit_row: RefCell::default(),
        };
        out.water_fog = out.find_water_fog();
        out.build_world(scene, assets, &atlas, sky_area, opts);
        out.place_brush_entities(scene);
        out.load_sky(scene, assets);
        out
    }

    fn build_world(
        &mut self,
        scene: &mut Scene,
        assets: Option<&dyn AssetSource>,
        atlas: &LightmapAtlas,
        sky_area: Option<i32>,
        opts: &WorldOptions,
    ) {
        let bsp = self.bsp.clone();
        // Every name a face or overlay may ask about, resolved first.
        for td in &bsp.tex_data {
            self.resolve_material(&normalize_material_name(&td.name));
        }
        let displacements = build_displacements(&bsp);
        let light_faces = if self.hdr && bsp.faces_hdr.len() == bsp.faces.len() { &bsp.faces_hdr } else { &bsp.faces };
        let resolved = &self.resolved;
        let draw = |name: &str| resolved.get(name).is_some_and(|m| !(m.nodraw || m.sky));
        let geometry = WorldGeometryOptions {
            atlas,
            light_faces,
            displacements: &displacements,
            draw_material: &draw,
            sky_area: if self.sky3d.is_some() { sky_area } else { None },
            max_chunk_tris: if opts.max_chunk_tris == 0 { 4096 } else { opts.max_chunk_tris },
        };
        let mut chunks = build_world_chunks(&bsp, &geometry);
        // Overlays need their real (translucent) materials: left out without a manifest.
        let overlay_start = chunks.len();
        if self.manifest.is_some() {
            chunks.extend(build_overlay_chunks(&bsp, &geometry));
        }
        for (ci, c) in chunks.into_iter().enumerate() {
            let sky3d = c.sky3d && c.model == 0;
            let material = self.material_for(scene, assets, &c.material, ci >= overlay_start, sky3d, opts.debug_view);
            let id = scene.geometry(chunk_geometry(&c));
            self.geometries.push(id);
            self.stats.vertices += c.positions.len() / 3;
            self.stats.triangles += c.indices.len() / 3;
            self.stats.chunks += 1;
            let mut node = Node::mesh(id, material);
            node.name.clone_from(&c.material);
            node.order = i32::from(scene[material].blend != Blend::None);
            let parent = if c.model != 0 {
                self.brush_node(scene, c.model)
            } else if sky3d {
                self.stats.sky_chunks += 1;
                self.sky_root
            } else {
                self.root
            };
            let node = scene.add(parent, node);
            self.chunks.push(ChunkNode { node, model: c.model, sky3d, clusters: c.clusters });
        }
        self.stats.materials = self.materials.len();
    }

    /// The manifest's entry for a texdata material, else its colour.
    pub fn resolve_material(&mut self, name: &str) -> &MapMaterial {
        if !self.resolved.contains_key(name) {
            let found = self
                .manifest
                .as_ref()
                .and_then(|m| m.materials.get(name).or_else(|| m.materials.get(unpatch_material_name(name)?)).cloned());
            let m = found.unwrap_or_else(|| {
                let reflectivity = self
                    .bsp
                    .tex_data
                    .iter()
                    .find(|t| normalize_material_name(&t.name) == name)
                    .map_or(Vec3::new(0.5, 0.5, 0.5), |t| t.reflectivity);
                fallback_material(unpatch_material_name(name).unwrap_or(name), reflectivity)
            });
            self.resolved.insert(name.to_owned(), m);
        }
        &self.resolved[name]
    }

    fn texture(
        &mut self,
        scene: &mut Scene,
        assets: Option<&dyn AssetSource>,
        id: &str,
    ) -> Option<(Id<Texture>, u32, u32)> {
        let t = self.manifest.as_ref()?.textures.get(id)?;
        let (file, w, h) = (t.file.clone(), t.w, t.h);
        let texture = self.textures.acquire(scene, assets, &file);
        self.acquired.push(file);
        Some((texture, w, h))
    }

    fn material_for(
        &mut self,
        scene: &mut Scene,
        assets: Option<&dyn AssetSource>,
        name: &str,
        overlay: bool,
        sky3d: bool,
        debug: DebugView,
    ) -> Id<Material> {
        let key = (name.to_owned(), overlay, sky3d);
        if let Some(&m) = self.materials.get(&key) {
            return m;
        }
        let s = surface(self.resolve_material(name), overlay, debug);
        let own_shaders = &mut self.own_shaders;
        let shader = *self.shaders.entry(s.defines.clone()).or_insert_with(|| {
            let mut shader = Shader::whole(WORLD_VERT, WORLD_FRAG);
            shader.defines.clone_from(&s.defines);
            let id = scene.shader(shader);
            own_shaders.push(id);
            id
        });
        let mut m = Material::custom(shader);
        m.shared = Some(if sky3d { self.sky_shared } else { self.world_shared });
        let mut has = [0.0f32; 4];
        for (i, (uniform, id)) in ["uBase", "uBase2", "uBlendMod"].into_iter().zip(&s.textures).enumerate() {
            if let Some((texture, ..)) = id.as_deref().and_then(|id| self.texture(scene, assets, id)) {
                m.uniforms.set(uniform, texture);
                has[i] = 1.0;
            }
        }
        m.uniforms.set("uHas", gl::Vec4::from(has));
        m.uniforms.set("uFlat", gl_vec(s.color));
        m.uniforms.set("uFlat2", gl_vec(s.color));
        m.uniforms.set("uAlpha", s.alpha as f32);
        m.uniforms.set("uAlphaCut", s.cutoff as f32);
        m.uniforms.set("uScroll", gl::vec2(s.scroll[0] as f32, s.scroll[1] as f32));
        if s.transparent {
            m.blend = if s.additive { Blend::Add } else { Blend::Alpha };
            m.writes_depth = Some(false);
        }
        if s.double_sided {
            m.side = Side::Both;
        }
        if s.decal {
            m.offset = (-1.0, -4.0);
        }
        let id = scene.material(m);
        self.own_materials.push(id);
        self.materials.insert(key, id);
        id
    }

    fn find_water_fog(&mut self) -> Option<FogParams> {
        let bsp = self.bsp.clone();
        for td in &bsp.tex_data {
            let water = self.resolve_material(&normalize_material_name(&td.name)).water.clone();
            if let Some(w) = water {
                return Some(FogParams {
                    color: w.fog_color.map(gamma_to_linear),
                    start: w.fog_start * SOURCE_UNIT,
                    end: w.fog_end.max(w.fog_start + 1.0) * SOURCE_UNIT,
                    max_density: 1.0,
                });
            }
        }
        None
    }

    fn load_sky(&mut self, scene: &mut Scene, assets: Option<&dyn AssetSource>) {
        let faces = self.manifest.as_ref().and_then(|m| m.sky.as_ref()).map(|s| {
            let f = &s.faces;
            [&f.rt, &f.lf, &f.bk, &f.ft, &f.up, &f.dn].map(Clone::clone)
        });
        let shader = scene.shader(Shader::whole(SKY_VERT, SKY_FRAG));
        self.own_shaders.push(shader);
        for (face, name) in SKY_FACES.iter().enumerate() {
            let (pos, uvs) = sky_quad(face);
            let geometry = scene.geometry(Geometry::new(
                pos.map(gl_vec).to_vec(),
                Vec::new(),
                uvs.map(gl::Vec2::from).to_vec(),
                SKY_INDICES.to_vec(),
            ));
            self.geometries.push(geometry);
            let mut m = Material::custom(shader);
            m.uniforms.set("uFlat", gl_vec(SKY_COLOR));
            m.uniforms.set("uHasMap", 0.0);
            m.uniforms.set("uHalfTexel", gl::Vec2::ZERO);
            m.uniforms.set("uHalfHeight", 0.0);
            let id = faces.as_ref().and_then(|f| f[face].clone());
            if let Some((texture, w, h)) = id.and_then(|id| self.texture(scene, assets, &id)) {
                m.uniforms.set("uSkin", texture);
                m.uniforms.set("uHasMap", 1.0);
                m.uniforms.set("uHalfTexel", gl::vec2(0.5 / w as f32, 0.5 / h as f32));
                m.uniforms.set("uHalfHeight", if half_height(face, w, h) { 1.0 } else { 0.0 });
            }
            m.tests_depth = false;
            m.writes_depth = Some(false);
            m.side = Side::Both;
            let material = scene.material(m);
            self.own_materials.push(material);
            let mut node = Node::mesh(geometry, material).always();
            node.name = format!("sky_{name}");
            scene.add(self.sky2d_root, node);
        }
    }

    // --- brush entities ------------------------------------------------------------

    fn brush_node(&mut self, scene: &mut Scene, model: usize) -> Id<Node> {
        if let Some(b) = self.brushes.get(&model) {
            return b.node;
        }
        let node = scene.add(self.root, Node::group().named(&format!("*{model}")));
        self.brushes.insert(model, BrushModel { node, shown: true, clusters: Vec::new() });
        node
    }

    fn apply_brush_visibility(&self, scene: &mut Scene, model: usize) {
        let Some(b) = self.brushes.get(&model) else { return };
        let pvs = self.pvs_row.as_deref().is_none_or(|row| clusters_visible(row, &b.clusters));
        let visible = b.shown && pvs;
        if scene[b.node].visible != visible {
            scene[b.node].visible = visible;
        }
    }

    fn place_brush_entities(&mut self, scene: &mut Scene) {
        let bsp = self.bsp.clone();
        for e in &bsp.entities {
            let Some(index) = e.get("model").and_then(|m| m.strip_prefix('*')).and_then(|n| n.parse::<usize>().ok())
            else {
                continue;
            };
            if !self.brushes.contains_key(&index) {
                continue;
            }
            let origin = vec_of(e.get("origin")).unwrap_or([0.0; 3]);
            let class = e.classname();
            let angles =
                if MOVEDIR_CLASSES.contains(&class) { [0.0; 3] } else { vec_of(e.get("angles")).unwrap_or([0.0; 3]) };
            let v = |a: [f64; 3]| Vec3::new(a[0], a[1], a[2]);
            self.set_entity_transform(scene, index, v(origin), v(angles));
            let render_mode = number_of(e.get("rendermode"), 0.0);
            let disabled = e.get("StartDisabled") == Some("1") && class == "func_brush";
            if HIDDEN_BRUSH_CLASSES.contains(&class) || class.starts_with("trigger_") || render_mode == 10.0 || disabled
            {
                self.set_visible(scene, index, false);
            }
        }
    }

    /// Moves a brush entity model (Source origin and angles).
    pub fn set_entity_transform(&mut self, scene: &mut Scene, model: usize, origin: Vec3, angles: QAngle) {
        let Some(b) = self.brushes.get_mut(&model) else { return };
        let m = transform_matrix(origin, angles, 1.0);
        let (_, rot, at) = gl::Mat4::from_cols_array(&m.to_f32()).to_scale_rotation_translation();
        if scene[b.node].at != at || scene[b.node].rot != rot {
            scene[b.node].at = at;
            scene[b.node].rot = rot;
        }
        // The PVS clusters of the model's bounds where it now is (a sphere, for any turn).
        let Some(md) = self.bsp.models.get(model) else { return };
        let size = md.maxs - md.mins;
        let r = js::hypot(&[size.x, size.y, size.z]) / 2.0;
        let c = origin + (md.mins + md.maxs) * 0.5;
        let leaves = leaves_in_box(&self.bsp, [c.x - r, c.y - r, c.z - r], [c.x + r, c.y + r, c.z + r], 0);
        b.clusters = leaf_clusters(&self.bsp, &leaves);
        self.apply_brush_visibility(scene, model);
    }

    pub fn set_visible(&mut self, scene: &mut Scene, model: usize, visible: bool) {
        let Some(b) = self.brushes.get_mut(&model) else { return };
        b.shown = visible;
        self.apply_brush_visibility(scene, model);
    }

    /// The node of a brush model (`None` when it has no drawn faces).
    pub fn brush_model(&self, model: usize) -> Option<Id<Node>> {
        self.brushes.get(&model).map(|b| b.node)
    }

    /// Holds the map to a quality step: its textures and how far its props are drawn.
    pub fn set_detail(&mut self, scene: &mut Scene, detail: &Detail) {
        self.textures.limit(scene, detail.max_texture_size, detail.anisotropy);
        self.props.max_distance = detail.prop_distance;
    }

    // --- files ----------------------------------------------------------------------

    /// With an empty asset address: the textures to hand to [`WorldRenderer::give_texture`].
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        self.textures.take_wanted()
    }

    pub fn give_texture(&mut self, scene: &mut Scene, file: &str, bytes: Option<&[u8]>) {
        self.textures.give(scene, file, bytes);
    }

    // --- models ----------------------------------------------------------------------

    /// Gives a static prop model that [`StaticProps::wanted`] named.
    pub fn add_prop_model(&mut self, scene: &mut Scene, assets: Option<&dyn AssetSource>, path: &str, model: &Model) {
        let target = PropsTarget {
            world: self.root,
            sky: self.sky_root,
            world_shared: self.world_shared,
            sky_shared: self.sky_shared,
        };
        self.props.add_model(scene, target, &mut self.textures, assets, path, model);
    }

    /// The ambient light at a Source point (characters, projectiles, pickups).
    pub fn sample_ambient(&self, pos: Vec3) -> AmbientCube {
        let opts = AmbientOptions { hdr: self.hdr, scale: self.light_scale, leaf: None };
        sample_ambient_cube(&self.bsp, pos, opts).unwrap_or([0.0; 18])
    }

    // --- per frame -----------------------------------------------------------------

    /// Updates PVS visibility, fog and time for a camera.
    pub fn update(&mut self, scene: &mut Scene, camera: &SourceCamera, time: f64) {
        for shared in [self.world_shared, self.sky_shared] {
            scene[shared].set("uTime", time as f32);
        }
        let leaf = find_leaf(&self.bsp, camera.origin, 0);
        self.camera_leaf = leaf;
        let leaf_index = Some(leaf).filter(|&l| l < self.bsp.leafs.count);
        let cluster = leaf_index
            .filter(|_| self.pvs_enabled)
            .and_then(|l| self.bsp.leafs.cluster.get(l))
            .map_or(-1, |&c| i32::from(c));
        if cluster != self.last_cluster {
            self.last_cluster = cluster;
            self.pvs_row = match &self.bsp.visibility {
                Some(vis) if cluster >= 0 => Some(decompress_vis(vis, cluster, 0)),
                _ => None,
            };
            let mut n = 0;
            for c in &self.chunks {
                if c.model != 0 || c.sky3d {
                    continue;
                }
                let v = self.pvs_row.as_deref().is_none_or(|row| clusters_visible(row, &c.clusters));
                if scene[c.node].visible != v {
                    scene[c.node].visible = v;
                }
                n += usize::from(v);
            }
            self.stats.pvs_chunks = n;
            let models: Vec<usize> = self.brushes.keys().copied().collect();
            for m in models {
                self.apply_brush_visibility(scene, m);
            }
            self.props.set_pvs(scene, self.pvs_row.as_deref());
        }
        self.props.cull_by_distance(scene, camera.position());
        let contents = leaf_index.and_then(|l| self.bsp.leafs.contents.get(l)).copied().unwrap_or(0);
        let under_water = contents & (CONTENTS_WATER | CONTENTS_SLIME) != 0;
        set_fog(scene, self.world_shared, self.water_fog.filter(|_| under_water).or(self.world_fog));
        self.stats.leaf = leaf_index;
        self.stats.cluster = cluster;
    }

    /// Whether the 3D skybox is drawn from where the camera was at the last update.
    pub fn sees_sky(&self, scene: &Scene) -> bool {
        let flags = self.bsp.leafs.flags.get(self.camera_leaf).copied().unwrap_or(LEAF_FLAGS_SKY);
        self.sky3d.is_some() && !scene[self.sky_root].children().is_empty() && flags & LEAF_FLAGS_SKY != 0
    }

    /// The views of one picture: sky, 3D skybox, world, and the view model when there is one.
    pub fn frame(&self, scene: &Scene, camera: &SourceCamera, viewmodel_fov: f64) -> Frame {
        let rot = gl::Mat4::from_cols_array(&camera_rotation(camera.angles).to_f32());
        let rot = gl::Quat::from_mat4(&rot);
        let at = gl_vec(camera.position());
        let cam = |fov: f64, near: f64, far: f64, at: gl::Vec3| {
            let mut c = Camera::new(source_fov_to_vertical(fov) as f32, near as f32, far as f32);
            c.at = at;
            c.rot = rot;
            c
        };
        let mut frame = Frame::of(View::new(self.sky2d_root, cam(camera.fov, 0.1, 100.0, gl::Vec3::ZERO)));
        if let Some(sky) = self.sky3d.as_ref().filter(|_| self.sees_sky(scene)) {
            let c = cam(camera.fov, camera.near * sky.scale, camera.far * sky.scale, at);
            frame = frame.and(View::new(self.sky_root, c).clear(Clear::None));
        }
        frame = frame.and(View::new(self.root, cam(camera.fov, camera.near, camera.far, at)).clear(Clear::Depth));
        if !scene[self.viewmodel_root].children().is_empty() {
            let fov = if viewmodel_fov > 0.0 { viewmodel_fov } else { camera.fov };
            let c = cam(fov, SOURCE_UNIT, camera.far, at);
            frame = frame.and(View::new(self.viewmodel_root, c).clear(Clear::Depth));
        }
        frame
    }

    /// Takes the map out of the scene again.
    pub fn dispose(mut self, scene: &mut Scene) {
        self.props.dispose(scene, &mut self.textures);
        for root in [self.root, self.sky_root, self.viewmodel_root, self.sky2d_root] {
            scene.remove(root);
        }
        for id in self.geometries.drain(..) {
            scene.drop_geometry(id);
        }
        for id in self.own_materials.drain(..) {
            scene.drop_material(id);
        }
        for id in self.own_shaders.drain(..) {
            scene.drop_shader(id);
        }
        scene.drop_texture(self.lightmap);
        scene.drop_share(self.world_shared);
        scene.drop_share(self.sky_shared);
        for file in self.acquired.drain(..) {
            self.textures.release(scene, &file);
        }
    }
}
