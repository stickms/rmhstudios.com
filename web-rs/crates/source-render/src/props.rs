//! Static props (render/props.ts; the BSP's sprp game lump): instanced by (model, skin, main world or 3D skybox).
//!
//! Lighting is the leaf ambient cube sampled at each prop's lighting origin, plus the sun when that origin sees it, a
//! stand-in for vrad's per-vertex prop lighting, which packages do not carry. Fade distances follow the lump, with a
//! screen-door dither between them. Instances outside the camera's PVS are left out when the camera changes cluster.
//!
//! Models arrive one at a time: ask [`StaticProps::wanted`] which, and give each to [`StaticProps::add_model`].

use crate::coords::{SOURCE_UNIT, transform_matrix};
use crate::geometry::clusters_visible;
use crate::lighting::{AmbientCube, AmbientOptions, SunLight, sample_ambient_cube};
use crate::materials::AMBIENT_CUBE_GLSL;
use crate::matrix::Mat4;
use crate::model_axes::{Bounds3, model_frame};
use crate::textures::TextureCache;
use gl::texture::Format;
use gl::texture::Source;
use gl::{Blend, Geometry, Id, Instance, Instances, Material, Node, Scene, Shader, Side, Texture, Uniforms, vec4};
use source_formats::bsp::{BspFile, StaticProp};
use source_formats::fs::AssetSource;
use source_formats::math::{Vec3, js};
use source_formats::model::{self, Model};
use std::collections::{BTreeSet, HashMap};

/// STATIC_PROP_* flags.
pub const STATIC_PROP_USE_LIGHTING_ORIGIN: u32 = 0x2;
pub const STATIC_PROP_NO_DRAW: u32 = 0x4;

/// What a model's material asks of the prop shader (its GLB material and models.py's extras).
#[derive(Clone, Debug, PartialEq)]
pub struct PropSurface {
    /// Linear; drawn when there is no picture.
    pub color: [f32; 3],
    pub translucent: bool,
    pub additive: bool,
    pub alphatest: bool,
    pub cutoff: f32,
    pub nocull: bool,
    pub selfillum: bool,
    pub unlit: bool,
}

pub fn prop_surface(m: &model::Material) -> PropSurface {
    let e = &m.extras;
    let flag =
        |name: &str| e.get(name).is_some_and(|v| v.as_bool().unwrap_or_else(|| v.as_f64().is_some_and(|n| n != 0.0)));
    let additive = flag("additive");
    let translucent = flag("translucent") || additive;
    let masked = m.alpha_mode == "MASK" && m.alpha_cutoff > 0.0;
    let cutoff = e.get("cutoff").and_then(|v| v.as_f64()).map(|v| v as f32);
    let [r, g, b, _] = m.base_color_factor;
    PropSurface {
        color: [r, g, b],
        translucent,
        additive,
        alphatest: flag("alphatest") || (!translucent && masked),
        cutoff: cutoff.unwrap_or(if masked { m.alpha_cutoff } else { 0.5 }),
        nocull: flag("nocull") || m.double_sided,
        selfillum: flag("selfillum"),
        unlit: flag("unlit") || e.get("shader").and_then(|v| v.as_str()) == Some("unlitgeneric"),
    }
}

/// The content-addressed file (`tex/<sha>.webp`) a GLB's `../tex/…` picture names.
pub fn texture_file(uri: &str) -> Option<&str> {
    let file = uri.trim_start_matches("../");
    let name = file.strip_prefix("tex/")?;
    (!name.contains(['/', '\\', ':', '?', '#']) && name != "..").then_some(file)
}

pub const PROP_VERT_BODY: &str = r"
uniform sampler2D uCubes;
uniform vec3 uPropSunDir;
uniform vec3 uPropSunColor;
out vec2 vUv;
out vec3 vLight;
out float vFade;
out float vDepth;
vec3 cubeAt(int k) { return texelFetch(uCubes, ivec2(k, int(aData.w)), 0).rgb; }
void main() {
  vUv = aUv;
  vec4 wp = model() * vec4(aPosition, 1.0);
  vec3 n = normalize(mat3(model()) * aNormal);
  vLight = tf2AmbientCube(n, cubeAt(0), cubeAt(1), cubeAt(2), cubeAt(3), cubeAt(4), cubeAt(5))
    + uPropSunColor * aData.z * max(dot(n, uPropSunDir), 0.0);
  float d = distance(wp.xyz, uEye);
  vFade = 1.0;
  if (aData.y > 0.0) vFade = clamp((aData.y - d) / max(aData.y - aData.x, 1e-3), 0.0, 1.0);
  vec4 mv = uView * wp;
  vDepth = -mv.z;
  gl_Position = vFade <= 0.0 ? vec4(2.0, 2.0, 2.0, 1.0) : uProj * mv;
}
";

pub const PROP_FRAG: &str = r"
uniform sampler2D uSkin;
uniform float uHasMap;
uniform vec3 uFlat;
uniform float uAlphaCut;
uniform vec4 uMapFog;
uniform vec2 uMapFogRange;
in vec2 vUv;
in vec3 vLight;
in float vFade;
in float vDepth;
float bayer4(vec2 p) {
  vec2 q = mod(floor(p), 4.0);
  int i = int(q.x + q.y * 4.0);
  float m[16] = float[16](0.,8.,2.,10.,12.,4.,14.,6.,3.,11.,1.,9.,15.,7.,13.,5.);
  return (m[i] + 0.5) / 16.0;
}
void main() {
  if (vFade < 1.0 && vFade < bayer4(gl_FragCoord.xy)) discard;
  vec4 albedo = uHasMap > 0.5 ? texture(uSkin, vUv) : vec4(uFlat, 1.0);
#ifdef ALPHATEST
  if (albedo.a < uAlphaCut) discard;
  albedo.a = 1.0;
#endif
#ifdef UNLIT
  vec3 c = albedo.rgb;
#else
  vec3 c = albedo.rgb * vLight;
#ifdef SELFILLUM
  c = mix(c, albedo.rgb, albedo.a);
  albedo.a = 1.0;
#endif
#endif
#ifndef TRANSLUCENT
  albedo.a = 1.0;
#endif
  if (uMapFogRange.y > uMapFogRange.x) {
    float f = clamp((vDepth - uMapFogRange.x) / (uMapFogRange.y - uMapFogRange.x), 0.0, uMapFog.a);
    c = mix(c, uMapFog.rgb, f);
  }
  outColor = vec4(toneAndEncode(c), albedo.a);
}
";

struct PropInstance {
    at: Mat4,
    cube: AmbientCube,
    /// Fade start and end (metres), sun visibility.
    params: [f64; 3],
    clusters: Vec<u32>,
}

struct PropGroup {
    model: String,
    skin: i32,
    sky3d: bool,
    instances: Vec<PropInstance>,
    nodes: Vec<Id<Node>>,
    lists: Vec<Id<Instances>>,
    visible: usize,
    /// The sphere of the visible instances' origins (GL) and their greatest fade distance (0: some never fade).
    center: [f64; 3],
    radius: f64,
    max_fade: f64,
}

pub struct PropsOptions<'a> {
    pub sun: Option<SunLight>,
    /// Whether the sun reaches a Source point.
    pub sun_visible: Option<&'a dyn Fn(Vec3) -> bool>,
    pub hdr: bool,
    pub light_scale: f64,
    pub sky_area: Option<i32>,
}

/// Where props are put, and the values their materials share there.
#[derive(Clone, Copy)]
pub struct PropsTarget {
    pub world: Id<Node>,
    pub sky: Id<Node>,
    pub world_shared: Id<Uniforms>,
    pub sky_shared: Id<Uniforms>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PropStats {
    pub instances: usize,
    pub models: usize,
    pub loaded: usize,
    pub failed: usize,
    pub meshes: usize,
}

#[derive(Default)]
pub struct StaticProps {
    /// Props farther from the camera (Source units) are hidden; 0 leaves it to the map.
    pub max_distance: f64,
    groups: Vec<PropGroup>,
    pub stats: PropStats,
    row: Option<Vec<u8>>,
    shaders: HashMap<Vec<&'static str>, Id<Shader>>,
    made: Vec<Id<Geometry>>,
    materials: Vec<Id<Material>>,
    cubes: Vec<Id<Texture>>,
    textures: Vec<String>,
}

fn normalize_model(path: &str) -> String {
    path.to_lowercase().replace('\\', "/")
}

impl StaticProps {
    pub fn collect(bsp: &BspFile, opts: &PropsOptions) -> StaticProps {
        let mut out = StaticProps::default();
        let Some(sp) = &bsp.static_props else { return out };
        let mut by_key: HashMap<(String, i32, bool), usize> = HashMap::new();
        for prop in &sp.props {
            if prop.flags & STATIC_PROP_NO_DRAW != 0 {
                continue;
            }
            let model = normalize_model(&prop.model);
            let first = prop.first_leaf.max(0) as usize;
            let mut sky3d = false;
            let mut clusters = BTreeSet::new();
            for &l in sp.leafs.iter().skip(first).take(prop.leaf_count) {
                let l = usize::from(l);
                if let Some(&c) = bsp.leafs.cluster.get(l)
                    && c >= 0
                {
                    clusters.insert(c as u32);
                }
                if opts.sky_area.is_some_and(|sky| bsp.leafs.area.get(l).is_some_and(|&a| i32::from(a) == sky)) {
                    sky3d = true;
                }
            }
            let g = *by_key.entry((model.clone(), prop.skin, sky3d)).or_insert_with(|| {
                out.groups.push(PropGroup {
                    model,
                    skin: prop.skin,
                    sky3d,
                    instances: Vec::new(),
                    nodes: Vec::new(),
                    lists: Vec::new(),
                    visible: 0,
                    center: [0.0; 3],
                    radius: 0.0,
                    max_fade: 0.0,
                });
                out.groups.len() - 1
            });
            out.groups[g].instances.push(instance(bsp, prop, opts, clusters.into_iter().collect()));
            out.stats.instances += 1;
        }
        out.stats.models = out.groups.iter().map(|g| g.model.as_str()).collect::<BTreeSet<_>>().len();
        out
    }

    /// The MDL paths of the models not yet given.
    pub fn wanted(&self) -> Vec<String> {
        let set: BTreeSet<&str> = self.groups.iter().filter(|g| g.nodes.is_empty()).map(|g| g.model.as_str()).collect();
        set.into_iter().map(str::to_owned).collect()
    }

    /// A model that could not be had.
    pub fn fail_model(&mut self) {
        self.stats.failed += 1;
    }

    /// Builds the meshes of every group of `path`.
    #[allow(clippy::too_many_arguments)]
    pub fn add_model(
        &mut self,
        scene: &mut Scene,
        target: PropsTarget,
        textures: &mut TextureCache,
        assets: Option<&dyn AssetSource>,
        path: &str,
        model: &Model,
    ) {
        let path = normalize_model(path);
        self.stats.loaded += 1;
        let v = |p: Vec3| [p.x, p.y, p.z];
        let hull = model.source.hull_min.zip(model.source.hull_max).map(|(a, b)| (v(a), v(b)));
        let bounds = Bounds3::of(model.meshes.iter().flat_map(|m| m.positions.iter().map(|p| p.map(f64::from))));
        let skinned = model.extras.get("skinned").and_then(|v| v.as_bool()) != Some(false);
        let (_, frame) = model_frame(hull, bounds, skinned, None);
        let geometries: Vec<Id<Geometry>> = model
            .meshes
            .iter()
            .map(|m| {
                let g = scene.geometry(Geometry::new(
                    m.positions.iter().map(|&p| p.into()).collect(),
                    m.normals.iter().map(|&p| p.into()).collect(),
                    if m.uvs.is_empty() {
                        vec![gl::Vec2::ZERO; m.positions.len()]
                    } else {
                        m.uvs.iter().map(|&p| p.into()).collect()
                    },
                    m.indices.clone(),
                ));
                self.made.push(g);
                g
            })
            .collect();
        let row = self.row.clone();
        for gi in 0..self.groups.len() {
            if self.groups[gi].model != path || !self.groups[gi].nodes.is_empty() {
                continue;
            }
            let g = &self.groups[gi];
            let (skin, sky3d, n) = (g.skin.max(0) as usize, g.sky3d, g.instances.len());
            let cubes: Vec<f32> = g
                .instances
                .iter()
                .flat_map(|i| i.cube.as_chunks::<3>().0.iter().flat_map(|c| [c[0], c[1], c[2], 1.0]))
                .collect();
            let mut texture = Texture::new(Source::Pixels {
                width: 6,
                height: n as u32,
                format: Format::Rgba32F,
                data: cubes.iter().flat_map(|f| f.to_le_bytes()).collect(),
            })
            .plain()
            .sharp();
            texture.flip = false;
            let cubes = scene.texture(texture);
            self.cubes.push(cubes);
            let family = model.skins.get(skin).or_else(|| model.skins.first());
            let (parent, shared) =
                if sky3d { (target.sky, target.sky_shared) } else { (target.world, target.world_shared) };
            for (mesh, &geometry) in model.meshes.iter().zip(&geometries) {
                if mesh.positions.is_empty() || mesh.normals.len() != mesh.positions.len() {
                    continue;
                }
                // The skin family remaps the mesh's slot to a material; -1 draws nothing there.
                let remapped = family.zip(mesh.slot).and_then(|(f, slot)| f.get(slot as usize)).copied();
                if remapped.is_some_and(|m| m < 0) {
                    continue;
                }
                let def = remapped
                    .and_then(|m| model.materials.get(m as usize))
                    .or_else(|| mesh.material.and_then(|m| model.materials.get(m)));
                let Some(def) = def else { continue };
                let material = self.material(scene, textures, assets, model, def, shared, cubes);
                let list = scene.instances(Instances::default());
                let mut node = Node::many(geometry, material, list);
                node.name = path.clone();
                let node = scene.add(parent, node);
                let g = &mut self.groups[gi];
                g.nodes.push(node);
                g.lists.push(list);
                self.stats.meshes += 1;
            }
            fill(&mut self.groups[gi], scene, frame, row.as_deref());
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn material(
        &mut self,
        scene: &mut Scene,
        textures: &mut TextureCache,
        assets: Option<&dyn AssetSource>,
        model: &Model,
        from: &model::Material,
        shared: Id<Uniforms>,
        cubes: Id<Texture>,
    ) -> Id<Material> {
        let def = prop_surface(from);
        let translucent = def.translucent;
        let defines: Vec<&'static str> = [
            (def.alphatest, "ALPHATEST"),
            (translucent, "TRANSLUCENT"),
            (def.selfillum, "SELFILLUM"),
            (def.unlit, "UNLIT"),
        ]
        .into_iter()
        .filter_map(|(on, name)| on.then_some(name))
        .collect();
        let shader = *self.shaders.entry(defines.clone()).or_insert_with(|| {
            let mut s = Shader::whole(format!("{AMBIENT_CUBE_GLSL}{PROP_VERT_BODY}"), PROP_FRAG);
            s.defines = defines;
            scene.shader(s)
        });
        let mut m = Material::custom(shader);
        m.shared = Some(shared);
        m.uniforms.set("uCubes", cubes);
        let image = from.base_color.and_then(|i| model.images.get(i));
        let map = image.and_then(|image| {
            if let Some(file) = image.uri.as_deref().and_then(texture_file) {
                self.textures.push(file.to_owned());
                return Some(textures.acquire(scene, assets, file));
            }
            // A picture inside the GLB belongs to that file alone.
            let mut own = Texture::new(Source::Encoded(image.data.clone()?, image.mime_type.clone())).repeat();
            own.flip = false;
            let id = textures.own(scene, own);
            self.cubes.push(id);
            Some(id)
        });
        m.uniforms.set("uHasMap", if map.is_some() { 1.0 } else { 0.0 });
        if let Some(map) = map {
            m.uniforms.set("uSkin", map);
        }
        m.uniforms.set("uFlat", if map.is_some() { gl::Vec3::ONE } else { gl::Vec3::from(def.color) });
        m.uniforms.set("uAlphaCut", def.cutoff);
        if translucent {
            m.blend = if def.additive { Blend::Add } else { Blend::Alpha };
            m.writes_depth = Some(false);
        }
        if def.nocull {
            m.side = Side::Both;
        }
        let id = scene.material(m);
        self.materials.push(id);
        id
    }

    /// Applies a PVS row (`None`: everything). The 3D skybox's props are always all there.
    pub fn set_pvs(&mut self, scene: &mut Scene, row: Option<&[u8]>) {
        self.row = row.map(<[u8]>::to_vec);
        for g in &mut self.groups {
            if !g.sky3d && !g.lists.is_empty() {
                refill(g, scene, row);
            }
        }
    }

    /// Hides groups whose every visible instance is past its fade distance from the camera (GL): the shader discards
    /// them already, and this saves the draw.
    pub fn cull_by_distance(&self, scene: &mut Scene, camera: [f64; 3]) {
        for g in &self.groups {
            // The nearer of the map's fade and the quality's distance; 0 is none.
            let far = match (g.max_fade, self.max_distance * SOURCE_UNIT) {
                (fade, most) if fade > 0.0 && most > 0.0 => fade.min(most),
                (fade, most) => fade.max(most),
            };
            if g.sky3d || g.nodes.is_empty() || g.visible == 0 {
                continue;
            }
            let d = js::hypot(&[camera[0] - g.center[0], camera[1] - g.center[1], camera[2] - g.center[2]]) - g.radius;
            for &n in &g.nodes {
                let show = far <= 0.0 || d < far;
                if scene.get(n).is_some_and(|node| node.visible != show) {
                    scene[n].visible = show;
                }
            }
        }
    }

    pub fn dispose(&mut self, scene: &mut Scene, textures: &mut TextureCache) {
        for g in &self.groups {
            for &n in &g.nodes {
                scene.remove(n);
            }
            for &l in &g.lists {
                scene.drop_instances(l);
            }
        }
        for id in self.made.drain(..) {
            scene.drop_geometry(id);
        }
        for id in self.materials.drain(..) {
            scene.drop_material(id);
        }
        for id in self.cubes.drain(..) {
            scene.drop_texture(id);
        }
        for (_, id) in self.shaders.drain() {
            scene.drop_shader(id);
        }
        for file in self.textures.drain(..) {
            textures.release(scene, &file);
        }
        self.groups.clear();
    }
}

fn instance(bsp: &BspFile, prop: &StaticProp, opts: &PropsOptions, clusters: Vec<u32>) -> PropInstance {
    let use_lo = prop.flags & STATIC_PROP_USE_LIGHTING_ORIGIN != 0;
    let lo = if use_lo { prop.lighting_origin } else { prop.origin };
    let pos = Vec3::new(lo.x, lo.y, lo.z + if use_lo { 0.0 } else { 8.0 });
    let ambient = AmbientOptions { hdr: opts.hdr, scale: opts.light_scale, leaf: None };
    let cube = sample_ambient_cube(bsp, pos, ambient).unwrap_or([0.0; 18]);
    let sun = opts.sun.is_some() && opts.sun_visible.is_none_or(|f| f(pos));
    let fade_scale = if prop.forced_fade_scale > 0.0 { prop.forced_fade_scale } else { 1.0 };
    let fades = prop.fade_max_dist > 0.0;
    let fade_max = if fades { (prop.fade_max_dist / fade_scale) * SOURCE_UNIT } else { 0.0 };
    let fade_min = if fades { (prop.fade_min_dist.max(0.0) / fade_scale) * SOURCE_UNIT } else { 0.0 };
    let scale = if prop.uniform_scale == 0.0 { 1.0 } else { prop.uniform_scale };
    PropInstance {
        at: transform_matrix(prop.origin, prop.angles, scale),
        cube,
        params: [fade_min, fade_max, if sun { 1.0 } else { 0.0 }],
        clusters,
    }
}

fn gl_matrix(m: &Mat4) -> gl::Mat4 {
    gl::Mat4::from_cols_array(&m.to_f32())
}

/// First fill of a group: the instance's matrix takes the model's frame.
fn fill(g: &mut PropGroup, scene: &mut Scene, frame: Mat4, row: Option<&[u8]>) {
    for i in &mut g.instances {
        i.at = i.at * frame;
    }
    refill(g, scene, row);
}

/// Writes the instances visible in `row` into a group's lists.
fn refill(g: &mut PropGroup, scene: &mut Scene, row: Option<&[u8]>) {
    let mut mn = [f64::INFINITY; 3];
    let mut mx = [f64::NEG_INFINITY; 3];
    let mut max_fade = 0f64;
    let mut fades_all = true;
    let mut list = Vec::with_capacity(g.instances.len());
    for (at, inst) in g.instances.iter().enumerate() {
        if let Some(row) = row
            && !g.sky3d
            && !clusters_visible(row, &inst.clusters)
        {
            continue;
        }
        let e = &inst.at.0;
        for a in 0..3 {
            mn[a] = mn[a].min(e[12 + a]);
            mx[a] = mx[a].max(e[12 + a]);
        }
        if inst.params[1] > 0.0 {
            max_fade = max_fade.max(inst.params[1]);
        } else {
            fades_all = false;
        }
        let mut one = Instance::new(gl_matrix(&inst.at));
        one.data = vec4(inst.params[0] as f32, inst.params[1] as f32, inst.params[2] as f32, at as f32);
        list.push(one);
    }
    g.visible = list.len();
    for (&node, &id) in g.nodes.iter().zip(&g.lists) {
        scene[node].visible = !list.is_empty();
        scene[id].0.clone_from(&list);
    }
    g.center = [0, 1, 2].map(|a| (mn[a] + mx[a]) / 2.0);
    g.radius = js::hypot(&[mx[0] - mn[0], mx[1] - mn[1], mx[2] - mn[2]]) / 2.0;
    g.max_fade = if fades_all { max_fade } else { 0.0 };
}
