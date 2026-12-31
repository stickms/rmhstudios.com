//! [`DrawList`] onto a `gl::Scene`, which a `gl::Renderer` puts on the canvas. Nodes are kept from frame to frame:
//! the n-th copy of a model in one frame is the n-th in the next. Everything here works without a browser.

use super::draw::{DrawList, ModelDraw};
use super::math::{Mat4, SOURCE_UNIT, src_to_three};
use super::model_asset::ModelAsset;
use super::model_material::{FRAGMENT_SHADER, InstanceLook, MaterialDesc, VERTEX_SHADER};
use crate::camera::SourceCamera;
use crate::coords::camera_rotation;
use crate::particles::{
    CARD_FRAGMENT_SHADER, CARD_STRIDE, CARD_VERTEX_SHADER, CardBatch, CardLook, CardPicture, DECAL_FRAGMENT_SHADER,
    DECAL_VERTEX_SHADER, DecalInstance, EffectDraw, Sprite, TracerInstance,
};
use crate::textures::TextureCache;
use gl::texture::Source;
use gl::{
    Blend, Geometry, Id, Instance, Instances, Material, Node, Scene, Shader, Side, Skin, Texture, Uniforms, Value,
    vec2, vec3, vec4,
};
use source_formats::fs::AssetSource;
use source_formats::math::Vec3;
use std::collections::HashMap;

fn matrix(m: &Mat4) -> gl::Mat4 {
    gl::Mat4::from_cols_array(&m.to_f32())
}

fn v3(v: [f32; 3]) -> gl::Vec3 {
    vec3(v[0], v[1], v[2])
}

/// Puts a matrix on a node as its place, turn and size.
fn set_node(scene: &mut Scene, id: Id<Node>, m: &Mat4) {
    let (scale, rot, at) = matrix(m).to_scale_rotation_translation();
    let node = &mut scene[id];
    (node.scale, node.rot, node.at) = (scale, rot, at);
}

struct ModelGpu {
    geometries: Vec<Id<Geometry>>,
    materials: Vec<Id<Material>>,
}

struct ModelCopy {
    root: Id<Node>,
    meshes: Vec<Id<Node>>,
    joints: Vec<Id<Node>>,
    skin: Option<Id<Skin>>,
    look: Id<Uniforms>,
}

fn geometry(asset: &ModelAsset, mesh: usize) -> Geometry {
    let m = &asset.model.meshes[mesh];
    let mut g = Geometry::new(
        m.positions.iter().map(|p| v3(*p)).collect(),
        m.normals.iter().map(|p| v3(*p)).collect(),
        m.uvs.iter().map(|p| vec2(p[0], p[1])).collect(),
        m.indices.clone(),
    );
    g.joints = m.joints.clone();
    g.weights = m.weights.iter().map(|w| vec4(w[0], w[1], w[2], w[3])).collect();
    g
}

fn look_uniforms(look: &InstanceLook, out: &mut Uniforms) {
    out.set("uAmbientCube", Value::V3s(look.ambient_cube.iter().map(|c| v3(*c)).collect()));
    out.set("uModelSunDir", v3(look.sun_dir));
    out.set("uModelSunColor", v3(look.sun_color));
    out.set("uLocalDir", Value::V3s(look.local_dir.iter().map(|c| v3(*c)).collect()));
    out.set("uLocalColor", Value::V3s(look.local_color.iter().map(|c| v3(*c)).collect()));
    out.set("uTint", v3(look.tint));
    out.set("uLookGlow", v3(look.glow));
    out.set("uAlpha", look.alpha);
    out.set("uCloak", look.cloak);
    out.set("uCloakColor", v3(look.cloak_color));
    out.set("uPaintOn", f32::from(u8::from(look.paint.is_some())));
    out.set("uPaint", v3(look.paint.unwrap_or([1.0; 3])));
    let [r, g, b, a] = look.sheen;
    out.set("uLookSheen", vec4(r, g, b, a));
    out.set("uSheenTime", look.sheen_time);
}

/// The entities' nodes in a scene.
pub struct GlEntities {
    stage: Id<Node>,
    /// The view model's own root: its view has `viewmodel_fov` and a cleared depth buffer.
    viewmodel: Id<Node>,
    textures: TextureCache,
    models: HashMap<String, ModelGpu>,
    copies: HashMap<(String, bool), Vec<ModelCopy>>,
    used: HashMap<(String, bool), usize>,
    shaders: HashMap<u8, Id<Shader>>,
    quad: Option<(Id<Geometry>, Id<Geometry>)>,
    tracers: Option<(Id<Node>, Id<Instances>)>,
    decals: Option<(Id<Node>, Id<Instances>)>,
    /// Alpha-blended and additive sprites.
    sprites: [Option<(Id<Node>, Id<Instances>)>; 2],
    pending_sprites: [Vec<Instance>; 2],
    scratch: Vec<Sprite>,
    /// The camera in the scene, for particle cards.
    eye: ([f64; 3], [f64; 4]),
    batches: Vec<CardBatch>,
    cards: Vec<CardGpu>,
    card_shaders: Vec<(Vec<&'static str>, Id<Shader>)>,
    card_quad: Option<Id<Geometry>>,
}

/// The cards of one material, in the world or with the view model.
struct CardGpu {
    look: CardLook,
    pictures: [Option<CardPicture>; 3],
    viewmodel: bool,
    material: Id<Material>,
    instances: Id<Instances>,
    pending: Vec<Instance>,
}

impl GlEntities {
    /// `base` is the address of the game's asset folder, ending in a slash.
    pub fn new(stage: Id<Node>, viewmodel: Id<Node>, base: &str) -> Self {
        GlEntities {
            stage,
            viewmodel,
            textures: TextureCache::new(base),
            models: HashMap::new(),
            copies: HashMap::new(),
            used: HashMap::new(),
            shaders: HashMap::new(),
            quad: None,
            tracers: None,
            decals: None,
            sprites: [None, None],
            pending_sprites: Default::default(),
            scratch: Vec::new(),
            eye: ([0.0; 3], [0.0, 0.0, 0.0, 1.0]),
            batches: Vec::new(),
            cards: Vec::new(),
            card_shaders: Vec::new(),
            card_quad: None,
        }
    }

    /// Where the frame is seen from; particle cards face it.
    pub fn look(&mut self, camera: &SourceCamera) {
        let turn = gl::Quat::from_mat4(&gl::Mat4::from_cols_array(&camera_rotation(camera.angles).to_f32()));
        self.eye = (camera.position(), turn.to_array().map(f64::from));
    }

    /// See [`TextureCache::limit`].
    pub fn limit_textures(&mut self, scene: &mut Scene, max_size: u32, anisotropy: f32) {
        self.textures.limit(scene, max_size, anisotropy);
    }

    /// With an empty asset address: the textures to hand to [`GlEntities::give_texture`].
    pub fn take_wanted_textures(&mut self) -> Vec<String> {
        self.textures.take_wanted()
    }

    pub fn give_texture(&mut self, scene: &mut Scene, file: &str, bytes: Option<&[u8]>) {
        self.textures.give(scene, file, bytes);
    }

    fn shader(&mut self, scene: &mut Scene, m: &MaterialDesc) -> Id<Shader> {
        let flags = [
            (m.alpha_test, "ALPHATEST"),
            (m.translucent, "TRANSLUCENT"),
            (m.self_illum, "SELFILLUM"),
            (m.unlit, "UNLIT"),
            (m.paint, "PAINT"),
        ];
        let key = flags.iter().enumerate().fold(0u8, |k, (i, f)| k | (u8::from(f.0) << i));
        *self.shaders.entry(key).or_insert_with(|| {
            let mut s = Shader::whole(VERTEX_SHADER, FRAGMENT_SHADER);
            s.defines = flags.iter().filter(|f| f.0).map(|f| f.1).collect();
            scene.shader(s)
        })
    }

    fn material(&mut self, scene: &mut Scene, asset: &ModelAsset, at: usize, files: &dyn AssetSource) -> Id<Material> {
        let desc = &asset.materials[at];
        let mut u = Uniforms::default();
        let image = asset.model.materials[at].base_color.and_then(|i| asset.model.images.get(i));
        // A file beside the models: `../tex/<sha>.webp`.
        if let Some(file) = image.and_then(|i| i.uri.as_deref()) {
            let file = file.trim_start_matches("../");
            u.set("uSkin", self.textures.acquire(scene, Some(files), file));
        } else if let Some((data, kind)) = image.and_then(|i| Some((i.data.as_ref()?, &i.mime_type))) {
            // A picture inside the GLB.
            let mut own = Texture::new(Source::Encoded(data.clone(), kind.clone())).repeat();
            own.flip = false;
            u.set("uSkin", self.textures.own(scene, own));
        }
        u.set("uHasMap", f32::from(u8::from(desc.has_map)));
        u.set("uBase", v3(desc.color));
        u.set("uAlphaCut", desc.cutoff);
        let [a, b, c, d] = desc.phong;
        u.set("uPhong", vec4(a, b, c, d));
        u.set("uFresnel", v3(desc.fresnel));
        u.set("uRim", v3(desc.rim));
        u.set("uSelfIllumTint", v3(desc.self_illum_tint));
        u.set("uPaintDefault", v3(desc.paint_default));
        u.set("uPaintReplace", desc.paint_replace);
        u.set("uPaintMasked", desc.paint_masked);
        let shader = self.shader(scene, desc);
        let blend = match (desc.additive, desc.translucent) {
            (true, _) => Blend::Add,
            (false, true) => Blend::Alpha,
            _ => Blend::None,
        };
        let m = Material {
            shader: Some(shader),
            uniforms: u,
            side: if desc.double_sided { Side::Both } else { Side::Front },
            blend,
            writes_depth: Some(!desc.translucent),
            waits: true,
            ..Material::default()
        };
        scene.material(m)
    }

    fn gpu(&mut self, scene: &mut Scene, asset: &ModelAsset, files: &dyn AssetSource) {
        if self.models.contains_key(&asset.mdl) {
            return;
        }
        let geometries = (0..asset.model.meshes.len()).map(|i| scene.geometry(geometry(asset, i))).collect();
        let materials = (0..asset.materials.len()).map(|i| self.material(scene, asset, i, files)).collect();
        self.models.insert(asset.mdl.clone(), ModelGpu { geometries, materials });
    }

    fn copy(&mut self, scene: &mut Scene, asset: &ModelAsset, viewmodel: bool) -> ModelCopy {
        let parent = if viewmodel { self.viewmodel } else { self.stage };
        let root = scene.add(parent, Node::group().named(&asset.mdl));
        let mut joints = Vec::new();
        let skin = asset.skinned.then(|| {
            // Joints stand beside the copy, so that where they are is where they are in the world.
            joints = (0..asset.bone_names.len()).map(|_| scene.add(parent, Node::group())).collect();
            scene.skin(Skin { joints: joints.clone(), inverse: asset.inverse_bind.iter().map(matrix).collect() })
        });
        let gpu = &self.models[&asset.mdl];
        let look = scene.share(Uniforms::default());
        let meshes = gpu
            .geometries
            .iter()
            .map(|&g| {
                let material = gpu.materials.first().copied();
                let mut node = match material {
                    Some(m) => Node::mesh(g, m),
                    None => Node::group(),
                };
                node.skin = skin;
                node.uniforms = Some(look);
                node.culled = skin.is_none();
                scene.add(root, node.hidden())
            })
            .collect();
        ModelCopy { root, meshes, joints, skin, look }
    }

    /// Starts a frame.
    pub fn begin(&mut self) {
        self.used.clear();
        self.pending_sprites = Default::default();
    }

    /// What draws a frame into the scene; call `begin` before and `end` after.
    pub fn painter<'a>(&'a mut self, scene: &'a mut Scene, files: &'a dyn AssetSource) -> Painter<'a> {
        Painter { entities: self, scene, files }
    }

    /// Hides what was not drawn this frame.
    pub fn end(&mut self, scene: &mut Scene) {
        for (key, copies) in &self.copies {
            let used = self.used.get(key).copied().unwrap_or(0);
            for copy in copies.iter().skip(used) {
                scene[copy.root].visible = false;
            }
        }
        for i in 0..2 {
            let list = std::mem::take(&mut self.pending_sprites[i]);
            if list.is_empty() && self.sprites[i].is_none() {
                continue;
            }
            let (_, instances) = *self.sprites[i].get_or_insert_with(|| {
                let m = Material {
                    look: gl::Look::Basic,
                    blend: if i == 0 { Blend::Alpha } else { Blend::Add },
                    writes_depth: Some(false),
                    ..Material::default()
                };
                let m = scene.material(m);
                let instances = scene.instances(Instances::default());
                (scene.add(self.stage, Node::sprites(m, instances)), instances)
            });
            scene[instances].0 = list;
        }
        for card in &mut self.cards {
            scene[card.instances].0 = std::mem::take(&mut card.pending);
        }
    }

    fn draw_cards(&mut self, scene: &mut Scene, files: &dyn AssetSource, viewmodel: bool) {
        let quad = *self.card_quad.get_or_insert_with(|| {
            let at = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
            scene.geometry(Geometry::new(
                at.iter().map(|&(x, y)| vec3(x, y, 0.0)).collect(),
                vec![vec3(0.0, 0.0, 1.0); 4],
                vec![vec2(0.0, 0.0); 4],
                vec![0, 1, 2, 0, 2, 3],
            ))
        });
        let parent = if viewmodel { self.viewmodel } else { self.stage };
        for batch in std::mem::take(&mut self.batches) {
            // All of a card is there, or it is not drawn.
            let mut here = true;
            for picture in batch.pictures.iter().flatten().chain(&batch.ahead) {
                here &= self.textures.card(scene, files, picture).is_some();
            }
            if !here {
                continue;
            }
            let had = self
                .cards
                .iter()
                .position(|c| c.viewmodel == viewmodel && c.pictures == batch.pictures && c.look == batch.look);
            let at = had.unwrap_or_else(|| {
                let look = &batch.look;
                let shader = self.card_shader(scene, look);
                let mut u = Uniforms::default();
                for (name, picture) in ["uSkin", "uSecond", "uRamp"].into_iter().zip(&batch.pictures) {
                    if let Some(id) = picture.as_ref().and_then(|picture| self.textures.card(scene, files, picture)) {
                        u.set(name, id);
                    }
                }
                u.set("uCardColor", vec3(look.color.x as f32, look.color.y as f32, look.color.z as f32));
                if let Some([a, b, c, d]) = look.sizes {
                    u.set("uSize", vec4(a as f32, b as f32, c as f32, d as f32));
                }
                for (name, value) in [
                    ("uOverbright", look.overbright),
                    ("uAddSelf", look.add_self),
                    ("uAddSecond", look.add_second),
                    ("uAlphaTest", look.alpha_test),
                    ("uBlendMode", look.blend_mode),
                    ("uZoomSecond", look.zoom_second),
                ] {
                    u.set(name, value as f32);
                }
                let material = scene.material(Material {
                    shader: Some(shader),
                    uniforms: u,
                    side: Side::Both,
                    blend: match (look.mod2x, look.premultiplied, look.additive) {
                        (true, ..) => Blend::Double,
                        (_, true, true) => Blend::Sum,
                        (_, true, false) => Blend::Over,
                        (_, false, true) => Blend::Add,
                        (_, false, false) => Blend::Alpha,
                    },
                    writes_depth: Some(false),
                    tests_depth: look.depth_test,
                    waits: true,
                    ..Material::default()
                });
                let instances = scene.instances(Instances::default());
                scene.add(parent, Node::many(quad, material, instances).always().order(1));
                let (look, pictures) = (batch.look.clone(), batch.pictures.clone());
                self.cards.push(CardGpu { look, pictures, viewmodel, material, instances, pending: Vec::new() });
                self.cards.len() - 1
            });
            let card = &mut self.cards[at];
            let uniforms = &mut scene[card.material].uniforms;
            uniforms.set("uScroll", vec2(batch.scroll[0] as f32, batch.scroll[1] as f32));
            uniforms.set("uAlpha", batch.alpha as f32);
            card.pending.extend(batch.cards.as_chunks::<CARD_STRIDE>().0.iter().map(card_instance));
        }
    }

    fn card_shader(&mut self, scene: &mut Scene, look: &CardLook) -> Id<Shader> {
        let all = [
            ("BLEND_FRAMES", look.blend_frames),
            ("DUAL_SEQUENCE", look.dual_sequence),
            ("MAX_LUM1", look.brightest[0]),
            ("MAX_LUM2", look.brightest[1]),
            ("EXTRACT_GREEN_ALPHA", look.green_alpha),
            ("COLOR_RAMP", look.ramp.is_some()),
            ("SECOND_TEXTURE", look.second.is_some()),
            ("PREMULTIPLIED", look.premultiplied),
            ("SIZE_LIMITS", look.sizes.is_some()),
        ];
        let defines: Vec<&'static str> = all.iter().filter(|(_, on)| *on).map(|(name, _)| *name).collect();
        if let Some((_, id)) = self.card_shaders.iter().find(|(had, _)| *had == defines) {
            return *id;
        }
        let whole = Shader::whole(CARD_VERTEX_SHADER, CARD_FRAGMENT_SHADER);
        let id = scene.shader(Shader { defines: defines.clone(), ..whole });
        self.card_shaders.push((defines, id));
        id
    }

    fn quads(&mut self, scene: &mut Scene) -> (Id<Geometry>, Id<Geometry>) {
        *self.quad.get_or_insert_with(|| {
            let uv = vec![vec2(0.0, 0.0), vec2(1.0, 0.0), vec2(1.0, 1.0), vec2(0.0, 1.0)];
            let quad = |x0: f32| {
                let corners = [(x0, -0.5), (x0 + 1.0, -0.5), (x0 + 1.0, 0.5), (x0, 0.5)];
                Geometry::new(
                    corners.iter().map(|&(x, y)| vec3(x, y, 0.0)).collect(),
                    vec![vec3(0.0, 0.0, 1.0); 4],
                    uv.clone(),
                    vec![0, 1, 2, 0, 2, 3],
                )
            };
            // A tracer's runs along +X from its tail; a decal's is centred.
            (scene.geometry(quad(0.0)), scene.geometry(quad(-0.5)))
        })
    }

    fn draw_tracers(&mut self, scene: &mut Scene, list: &[TracerInstance]) {
        let quad = self.quads(scene).0;
        let stage = self.stage;
        let (_, instances) = *self.tracers.get_or_insert_with(|| {
            let m = Material {
                look: gl::Look::Basic,
                blend: Blend::Add,
                side: Side::Both,
                toned: false,
                writes_depth: Some(false),
                ..Material::default()
            };
            let m = scene.material(m);
            let instances = scene.instances(Instances::default());
            (scene.add(stage, Node::many(quad, m, instances)), instances)
        });
        scene[instances].0 = list.iter().map(|t| Instance::new(matrix(&t.matrix)).tinted(v3(t.color))).collect();
    }

    fn draw_decals(&mut self, scene: &mut Scene, list: &[DecalInstance]) {
        let quad = self.quads(scene).1;
        let stage = self.stage;
        let (_, instances) = *self.decals.get_or_insert_with(|| {
            let m = Material {
                shader: Some(scene.shader(Shader::whole(DECAL_VERTEX_SHADER, DECAL_FRAGMENT_SHADER))),
                blend: Blend::Multiply,
                writes_depth: Some(false),
                offset: (-4.0, -4.0),
                ..Material::default()
            };
            let m = scene.material(m);
            let instances = scene.instances(Instances::default());
            (scene.add(stage, Node::many(quad, m, instances).order(-1)), instances)
        });
        scene[instances].0 = list
            .iter()
            .map(|d| {
                let mut i = Instance::new(matrix(&d.matrix));
                i.data = vec4(d.kind, d.fade, d.seed, 0.0);
                i
            })
            .collect();
    }
}

/// The numbers of a card ([`CARD_STRIDE`]: middle, right, up, tint, four places in the picture, two shares) in what the
/// renderer has for an instance. Two places that only blend go into one number.
fn card_instance(c: &[f32; CARD_STRIDE]) -> Instance {
    let both = |a: f32, b: f32| {
        let part = |v: f32| (v.clamp(0.0, 1.0) * 4095.0).round();
        part(a) * 4096.0 + part(b)
    };
    let mut i = Instance::new(gl::Mat4::from_cols(
        vec4(c[3], c[4], c[5], both(c[17], c[18])),
        vec4(c[6], c[7], c[8], both(c[19], c[20])),
        vec4(both(c[21], c[22]), both(c[23], c[24]), both(c[25], c[26]), both(c[27], c[28])),
        vec4(c[0], c[1], c[2], both(c[29], c[30])),
    ));
    i.color = vec4(c[9], c[10], c[11], c[12]);
    i.data = vec4(c[13], c[14], c[15], c[16]);
    i
}

/// One frame being drawn.
pub struct Painter<'a> {
    entities: &'a mut GlEntities,
    scene: &'a mut Scene,
    files: &'a dyn AssetSource,
}

impl DrawList for Painter<'_> {
    fn model(&mut self, draw: ModelDraw) {
        let (e, scene) = (&mut *self.entities, &mut *self.scene);
        e.gpu(scene, draw.asset, self.files);
        let key = (draw.asset.mdl.clone(), draw.viewmodel);
        let n = e.used.entry(key.clone()).or_default();
        let at = *n;
        *n += 1;
        if e.copies.get(&key).map_or(0, Vec::len) <= at {
            let copy = e.copy(scene, draw.asset, draw.viewmodel);
            e.copies.entry(key.clone()).or_default().push(copy);
        }
        let copy = &e.copies[&key][at];
        scene[copy.root].visible = true;
        if copy.skin.is_none() {
            set_node(scene, copy.root, &draw.world);
        }
        for (&joint, m) in copy.joints.iter().zip(draw.bones) {
            set_node(scene, joint, m);
        }
        look_uniforms(draw.look, &mut scene[copy.look]);
        for &node in &copy.meshes {
            scene[node].visible = false;
        }
        let materials = &e.models[&draw.asset.mdl].materials;
        for &(mesh, material) in draw.meshes {
            let (Some(&node), Some(&material)) = (copy.meshes.get(mesh as usize), materials.get(usize::from(material)))
            else {
                continue;
            };
            let geometry = e.models[&draw.asset.mdl].geometries[mesh as usize];
            scene[node].what = gl::What::Mesh(geometry, material);
            scene[node].visible = true;
        }
    }

    fn effect(&mut self, draw: EffectDraw) {
        let (e, scene) = (&mut *self.entities, &mut *self.scene);
        match draw {
            EffectDraw::Tracers(list) => e.draw_tracers(scene, list),
            EffectDraw::Decals(list) => e.draw_decals(scene, list),
            EffectDraw::Particles { sim, viewmodel, .. } => {
                sim.cards(e.eye.0, e.eye.1, &mut e.batches);
                e.draw_cards(scene, self.files, viewmodel);
                e.scratch.clear();
                sim.sprites(&mut e.scratch);
                for s in &e.scratch {
                    let p = src_to_three(Vec3 { x: s.position[0], y: s.position[1], z: s.position[2] });
                    let at = gl::Mat4::from_scale_rotation_translation(
                        gl::Vec3::splat((s.size * SOURCE_UNIT) as f32),
                        gl::Quat::from_rotation_z(s.rotation as f32),
                        vec3(p[0] as f32, p[1] as f32, p[2] as f32),
                    );
                    let mut i = Instance::new(at);
                    i.color = vec4(s.color[0], s.color[1], s.color[2], s.color[3]);
                    e.pending_sprites[usize::from(s.additive)].push(i);
                }
            }
        }
    }
}
