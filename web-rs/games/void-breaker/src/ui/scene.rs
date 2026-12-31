//! The arena in three dimensions (`engine/renderer3d.ts`): the scene, kept from frame to frame, and the picture's
//! settings. `gl::Renderer` draws it.

use std::f32::consts::FRAC_PI_2;

use gl::{
    Blend, Camera, Clear, Fog, Frame, Geometry, Id, Instance, Instances, Light, Material, Node, Quat, Scene, Shader,
    Side, Texture, Tone, Vec3, Vec4, View, What, hex, place, shape, turn, vec3,
};

use super::view::Chase;
use crate::engine::consts::*;
use crate::engine::data::SPRITES;
use crate::engine::game::Game;
use crate::engine::jsmath::{atan2, cos, sin};
use crate::engine::state::{Anim, Enemy};
use crate::engine::tables::{EnemyKind, ObstacleKind};

/// `#rrggbb`, as the tables have colours.
pub fn rgb(css: &str) -> u32 {
    css.strip_prefix('#').and_then(|h| u32::from_str_radix(h, 16).ok()).unwrap_or(0xff_ff_ff)
}

const DEATH: f64 = DEATH_ANIM_TIME;

/// The React page's passes after its bloom: `RGBShiftShader`, `VignetteShader` and `FilmPass`, in that order. They write
/// the light as it is to the screen, with no tone mapping and no sRGB curve, which is why the arena is as dark and deep
/// as it is; `gl` puts the curve on at the end, so it is taken off here.
const AFTER: &str = r"
uniform vec4 uFx; // shift, darkness, grain, time
void main() {
  vec2 off = vec2(uFx.x, 0.0);
  vec3 c = texture(uPicture, vUv).rgb;
  c.r = texture(uPicture, vUv + off).r;
  c.b = texture(uPicture, vUv - off).b;
  vec2 q = vUv - 0.5;
  c = mix(c, vec3(1.0 - uFx.y), dot(q, q));
  if (uFx.z > 0.0) {
    float turned = mod(dot(fract(vUv + uFx.w), vec2(12.9898, 78.233)), 3.14159265);
    float noise = fract(sin(turned) * 43758.5453);
    c = mix(c, c + c * clamp(0.1 + noise, 0.0, 1.0), uFx.z);
  }
  c = clamp(c, 0.0, 1.0);
  vec3 curved = pow((c + 0.055) / 1.055, vec3(2.4));
  outColor = vec4(mix(curved, c / 12.92, vec3(lessThanEqual(c, vec3(0.04045)))), 1.0);
}
";

/// How large and how solid an enemy is as it warps in or dissolves, and how white.
fn phase(e: &Enemy, from: f64) -> (f64, f64, f64) {
    match e.anim {
        Anim::Spawning => {
            let t = (1.0 - e.anim_timer / SPAWN_ANIM_TIME).clamp(0.0, 1.0);
            (from + (1.0 - from) * t, t, 0.0)
        }
        Anim::Dying => {
            let t = (e.anim_timer / DEATH).clamp(0.0, 1.0);
            (1.0 + (1.0 - t) * 0.6, t, 1.0 - t)
        }
        Anim::Alive => (1.0, 1.0, 0.0),
    }
}

/// Many of one thing: its instances are made anew each frame.
type Many = Id<Instances>;

struct Boss {
    group: Id<Node>,
    core: Id<Node>,
    rings: [Id<Node>; 2],
    paint: Id<gl::Material>,
    ring_paint: Id<gl::Material>,
}

pub struct Arena {
    pub scene: Scene,
    root: Id<Node>,
    floor: Id<gl::Material>,
    grid: Id<gl::Material>,
    border: Id<gl::Material>,
    rift: Id<Node>,
    ambient: Id<Node>,
    flash: Id<Node>,
    muzzle: Id<Node>,
    player: Id<Node>,
    body: Id<gl::Material>,
    boss: Boss,
    enemies: Many,
    sniper: Many,
    shielded: Many,
    healer: Many,
    /// The old sprite art laid flat, one lot for each picture.
    sprites: Vec<(EnemyKind, Many)>,
    shadows: Many,
    beams: Many,
    shots: Many,
    shards: Many,
    orbitals: Many,
    obstacles: Many,
    hearts: Many,
    particles: Many,
    waves: Many,
    bombs: Many,
    map: i32,
    after: Id<Shader>,
    clear: Vec3,
    fog: Vec3,
}

/// A soft dark disc, for what stands on the floor.
fn shadow_picture() -> Texture {
    let size = 64u32;
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let (dx, dy) = (f64::from(x) + 0.5 - 32.0, f64::from(y) + 0.5 - 32.0);
            let d = (dx * dx + dy * dy).sqrt() / 32.0;
            let alpha = if d < 0.6 { 0.75 - 0.35 * (d / 0.6) } else { (0.4 * (1.0 - (d - 0.6) / 0.4)).max(0.0) };
            data.extend([0, 0, 0, (alpha * 255.0) as u8]);
        }
    }
    let mut texture = Texture::data(size, size, gl::texture::Format::Rgba8, data);
    texture.mips = true;
    texture
}

/// A wall of neon windows, some lit.
fn window_picture() -> Texture {
    let size = 64usize;
    let mut data = [8u8, 8, 15, 255].repeat(size * size);
    const COLOURS: [[u8; 3]; 4] = [[0x00, 0xf5, 0xff], [0xff, 0x00, 0xcc], [0xff, 0xaa, 0x33], [0x66, 0xff, 0xcc]];
    let mut dice = 0x5b17;
    let mut roll = move || kit::js::mulberry32(&mut dice);
    for gy in 0..8 {
        for gx in 0..8 {
            if roll() <= 0.5 {
                continue;
            }
            let colour = COLOURS[(roll() * 4.0) as usize % 4];
            let alpha = 0.55 + roll() * 0.45;
            for y in gy * 8 + 2..gy * 8 + 7 {
                for x in gx * 8 + 2..gx * 8 + 6 {
                    let at = (y * size + x) * 4;
                    for c in 0..3 {
                        data[at + c] = (f64::from(data[at + c]) * (1.0 - alpha) + f64::from(colour[c]) * alpha) as u8;
                    }
                }
            }
        }
    }
    let mut texture = Texture::data(size as u32, size as u32, gl::texture::Format::Rgba8, data).repeat();
    // As a canvas texture of three.js is: in sRGB, with smaller copies, or the windows would sparkle far off.
    (texture.srgb, texture.mips) = (true, true);
    texture
}

/// A shape that lies on the floor, facing up.
fn lying(geometry: Geometry) -> Geometry {
    geometry.turned(-FRAC_PI_2, 0.0, 0.0)
}

fn lines(scene: &mut Scene, root: Id<Node>, points: Vec<Vec3>, color: u32, opacity: f32) -> Id<gl::Material> {
    let geometry = scene.geometry(Geometry::lines(points));
    let paint = scene.material(Material::basic(hex(color)).clear(opacity));
    scene.add(root, Node::mesh(geometry, paint));
    paint
}

fn many(scene: &mut Scene, root: Id<Node>, geometry: Geometry, paint: Material) -> Many {
    let geometry = scene.geometry(geometry);
    let paint = scene.material(paint);
    let instances = scene.instances(Instances::default());
    scene.add(root, Node::many(geometry, paint, instances));
    instances
}

/// Light added on top, without hiding what is behind.
fn glow(color: u32) -> Material {
    Material::basic(hex(color)).blend(Blend::Add).depth(false).side(Side::Both)
}

fn at(x: f64, y: f64, z: f64) -> Vec3 {
    vec3(x as f32, y as f32, z as f32)
}

fn one(position: Vec3, turned: Quat, scale: Vec3, color: Vec4) -> Instance {
    let mut instance = Instance::new(place(position, turned, scale));
    instance.color = color;
    instance
}

fn even(scale: f64) -> Vec3 {
    Vec3::splat(scale as f32)
}

impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}

impl Arena {
    pub fn new() -> Self {
        let mut scene = Scene::new();
        let root = scene.add(None, Node::group());

        let ambient = scene.add(root, Node::light(Light::Ambient(hex(0x33_55_77) * 0.6)));
        scene.add(root, Node::light(Light::sun(hex(0x88_bb_ff) * 0.7)).at(0.4, 1.0, 0.3));
        scene.add(root, Node::light(Light::sun(hex(0xff_33_70) * 0.25)).at(-0.3, 0.2, -0.6));
        let flash = scene.add(root, Node::light(Light::lamp(Vec3::ZERO, 900.0)).at(800.0, 70.0, 500.0));
        let muzzle = scene.add(root, Node::light(Light::lamp(Vec3::ZERO, 220.0)).at(800.0, 24.0, 500.0));

        let (w, h, hw, hh) = (ARENA_W as f32, ARENA_H as f32, ARENA_HW as f32, ARENA_HH as f32);
        let ground = scene.geometry(lying(shape::plane(w, h, 1, 1)));
        let floor = scene.material(Material::standard(hex(0x0a0a16)).rough(0.55).metal(0.5));
        scene.add(root, Node::mesh(ground, floor).at(hw, 0.0, hh));

        let mut points = Vec::new();
        let mut x = 0.0;
        while x <= w {
            points.extend([vec3(x, 0.5, 0.0), vec3(x, 0.5, h)]);
            x += 80.0;
        }
        let mut z = 0.0;
        while z <= h {
            points.extend([vec3(0.0, 0.5, z), vec3(w, 0.5, z)]);
            z += 80.0;
        }
        let grid = lines(&mut scene, root, points, 0x1a_2a_44, 0.35);
        let corners = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
        let mut points = Vec::new();
        for i in 0..4 {
            let ((x1, z1), (x2, z2)) = (corners[i], corners[(i + 1) % 4]);
            points.extend([vec3(x1, 1.0, z1), vec3(x2, 1.0, z2)]);
            points.extend([vec3(x1, 60.0, z1), vec3(x2, 60.0, z2)]);
            points.extend([vec3(x1, 1.0, z1), vec3(x1, 60.0, z1)]);
        }
        let border = lines(&mut scene, root, points, 0x00_f5_ff, 0.8);

        let rift = scene.add(root, Node::group().at(hw, 4.0, hh));
        let ring_paint = scene.material(Material::basic(hex(0xbe_82_ff)).clear(0.6));
        for i in 0..3 {
            let ring = scene.geometry(shape::torus(28.0 - i as f32 * 7.0, 1.5, 8, 48));
            scene.add(rift, Node::mesh(ring, ring_paint).turned(FRAC_PI_2, 0.0, 0.0));
        }
        let core = scene.geometry(shape::sphere(8.0, 16, 16));
        let white = scene.material(Material::basic(hex(0xe1_e8_ff)));
        scene.add(rift, Node::mesh(core, white));

        let player = scene.add(root, Node::group());
        let hull = scene.geometry(shape::ball(11.0, 0));
        let body = scene
            .material(Material::standard(hex(0xff_d2_4a)).glow(hex(0xff_aa_22) * 1.4).rough(0.3).metal(0.6).flat());
        scene.add(player, Node::mesh(hull, body).at(0.0, 12.0, 0.0));
        let nose = scene.geometry(shape::cone(4.0, 16.0, 12));
        let nose_paint = scene.material(Material::standard(Vec3::ONE).glow(hex(0x88_dd_ff) * 1.6));
        scene.add(player, Node::mesh(nose, nose_paint).at(14.0, 12.0, 0.0).turned(0.0, 0.0, -FRAC_PI_2));

        let group = scene.add(root, Node::group().hidden());
        let shell = scene.geometry(shape::dodecahedron(1.0, 0));
        let paint =
            scene.material(Material::standard(hex(0x331016)).glow(hex(0xff_22_44) * 2.0).rough(0.3).metal(0.6).flat());
        let boss_core = scene.add(group, Node::mesh(shell, paint));
        let ring_paint = scene.material(Material::basic(hex(0xff_55_77)).clear(0.7));
        let rings = [0, 1].map(|i| {
            let ring = scene.geometry(shape::torus(1.5 + i as f32 * 0.4, 0.06, 8, 40));
            scene.add(group, Node::mesh(ring, ring_paint))
        });
        let boss = Boss { group, core: boss_core, rings, paint, ring_paint };

        // Each instance glows with its own colour.
        let own = scene.shader(Shader { color: "glow += vTint.rgb * 0.9;".into(), ..Shader::default() });
        let lit = Material::standard(Vec3::ONE).rough(0.35).metal(0.4).flat().shader(own);
        let enemies = many(&mut scene, root, shape::octahedron(1.0, 0), lit);
        let typed = |color: u32, emissive: u32| {
            Material::standard(hex(color)).glow(hex(emissive) * 1.5).rough(0.35).metal(0.45).flat()
        };
        let dart = shape::cone(0.8, 2.6, 6).turned(0.0, 0.0, -FRAC_PI_2);
        let sniper = many(&mut scene, root, dart, typed(0x55_10_15, 0xff_55_44));
        let shielded = many(&mut scene, root, shape::cuboid(1.5, 1.5, 1.5), typed(0x10_1d_3a, 0x55_77_ff));
        let healer = many(&mut scene, root, shape::ball(1.0, 0), typed(0x0d_33_25, 0x33_ff_99));

        let mut sprites = Vec::new();
        for entry in &SPRITES.enemies {
            let picture = scene.texture(Texture::url(entry.sprite.url.0));
            let paint = glow(0xff_ff_ff).map(picture);
            sprites.push((entry.kind, many(&mut scene, root, lying(shape::plane(1.0, 1.0, 1, 1)), paint)));
        }

        let dark = scene.texture(shadow_picture());
        let paint = Material::basic(Vec3::ONE).map(dark).clear(0.55).depth(false);
        let shadows = many(&mut scene, root, lying(shape::plane(1.0, 1.0, 1, 1)), paint);
        let beams = many(&mut scene, root, lying(shape::plane(1.0, 1.0, 1, 1)), glow(0xff_40_30));
        let shots = many(&mut scene, root, shape::sphere(1.0, 8, 8), Material::basic(Vec3::ONE));
        let gold = Material::standard(hex(0xff_d7_00)).glow(hex(0xff_cc_33) * 1.6).rough(0.2).metal(0.8).flat();
        let shards = many(&mut scene, root, shape::octahedron(4.0, 0), gold);
        let blade = shape::octahedron(1.0, 0).scaled(0.45, 0.45, 1.1);
        let orbitals = many(&mut scene, root, blade, Material::basic(hex(0xae_f6_ff)));
        let windows = scene.texture(window_picture());
        let mut wall = Material::standard(hex(0x0d_0d_18)).map(windows).glow(Vec3::splat(1.1)).rough(0.7).metal(0.3);
        wall.emissive_map = Some(windows);
        wall.uv = Vec4::new(2.0, 2.0, 0.0, 0.0);
        let obstacles = many(&mut scene, root, shape::cuboid(1.0, 1.0, 1.0), wall);
        let hearts = many(&mut scene, root, shape::octahedron(8.0, 0), Material::basic(hex(0xff_3b_d0)));
        let particles = scene.material(glow(0xff_ff_ff));
        let motes = scene.instances(Instances::default());
        scene.add(root, Node::sprites(particles, motes));
        let waves = many(&mut scene, root, lying(shape::ring(0.86, 1.0, 48)), glow(0xff_ff_ff));
        let bombs = many(&mut scene, root, lying(shape::circle(1.0, 32)), glow(0xff_8a_3a));

        let after = scene.shader(Shader::whole("", AFTER));
        Self {
            after,
            scene,
            root,
            floor,
            grid,
            border,
            rift,
            ambient,
            flash,
            muzzle,
            player,
            body,
            boss,
            enemies,
            sniper,
            shielded,
            healer,
            sprites,
            shadows,
            beams,
            shots,
            shards,
            orbitals,
            obstacles,
            hearts,
            particles: motes,
            waves,
            bombs,
            map: -1,
            clear: hex(0x04_04_0c),
            fog: hex(0x05_05_0f),
        }
    }

    /// The zone's colours.
    fn paint_map(&mut self, game: &Game) {
        let map = game.map;
        if map.id == self.map {
            return;
        }
        self.map = map.id;
        let amb = hex(rgb(&map.ambient_glow));
        self.scene[self.floor].color = hex(rgb(&map.floor_color));
        self.scene[self.grid].color = hex(rgb(&map.grid_color));
        self.scene[self.border].color = hex(rgb(&map.border_color));
        self.fog = amb * 0.12;
        self.clear = amb * 0.05;
        self.scene[self.ambient].what = What::Light(Light::Ambient(amb.lerp(hex(0x66_88_aa), 0.4) * 0.6));
    }

    /// Brings the scene to the game.
    pub fn sync(&mut self, game: &Game, chase: &Chase, reduced: bool) {
        self.paint_map(game);
        let p = game.player;
        let calm = game.assist.calm;
        let time = chase.time;
        let secs = time as f32;

        let lamp = if calm { 0.0 } else { chase.flash * if reduced { 0.35 } else { 1.0 } };
        self.scene[self.flash].what = What::Light(Light::lamp(hex(0xff_8a_4a) * lamp as f32, 900.0));
        self.scene[self.flash].at = at(p.x, 70.0, p.y);
        let shot = if calm { 0.0 } else { chase.muzzle * if reduced { 0.4 } else { 1.0 } * (0.7 + p.recoil * 0.6) };
        self.scene[self.muzzle].what = What::Light(Light::lamp(hex(0x66_f5_ff) * shot as f32, 220.0));
        self.scene[self.muzzle].at = at(p.x + cos(p.aim_angle) * 16.0, 22.0, p.y + sin(p.aim_angle) * 16.0);

        let kick = p.recoil * 8.0 * if reduced { 0.5 } else { 1.0 };
        self.scene[self.player].at = at(p.x - cos(p.aim_angle) * kick, 0.0, p.y - sin(p.aim_angle) * kick);
        self.scene[self.player].rot = turn(0.0, -p.aim_angle as f32, 0.0);
        let strength = if p.focus_active {
            2.6
        } else if p.dash_active {
            3.2
        } else {
            1.4
        };
        self.scene[self.body].emissive = hex(0xff_aa_22) * strength;

        self.scene[self.rift].rot = turn(0.0, secs * 0.6, 0.0);
        self.scene[self.rift].scale = Vec3::splat(1.0 + (secs * 2.5).sin() * 0.15);

        self.sync_shadows(game);
        self.sync_enemies(game, time);
        self.sync_boss(game, time);
        self.sync_shots(game, time);
        self.sync_things(game, time);
    }

    fn set(&mut self, many: Many, all: Vec<Instance>) {
        // Nothing before and nothing now: nothing to send.
        if all.is_empty() && self.scene.get_instances(many).is_none_or(|had| had.0.is_empty()) {
            return;
        }
        self.scene[many].0 = all;
    }

    fn sync_shadows(&mut self, game: &Game) {
        let p = game.player;
        let disc = |x: f64, y: f64, size: f64| one(at(x, 1.5, y), Quat::IDENTITY, at(size, 1.0, size), Vec4::ONE);
        let mut all = vec![disc(p.x, p.y, p.radius * 3.0)];
        for e in game.enemies.iter().filter(|e| e.active) {
            all.push(disc(e.x, e.y, e.radius * if e.is_boss { 3.6 } else { 3.0 }));
        }
        self.set(self.shadows, all);
    }

    fn sync_enemies(&mut self, game: &Game, time: f64) {
        let mut octa = Vec::new();
        let (mut sniper, mut shielded, mut healer) = (Vec::new(), Vec::new(), Vec::new());
        let mut flat: Vec<Vec<Instance>> = self.sprites.iter().map(|_| Vec::new()).collect();
        let mut beams = Vec::new();
        for (i, e) in game.enemies.iter().enumerate() {
            if !e.active {
                continue;
            }
            if e.kind == EnemyKind::Sniper && e.special_active && e.telegraph_timer > 0.0 && beams.len() < 12 {
                const LEN: f64 = 700.0;
                let a = e.special_angle;
                let charge = 1.0 - e.telegraph_timer.max(0.0) / 0.85;
                beams.push(one(
                    at(e.x + cos(a) * LEN / 2.0, 2.5, e.y + sin(a) * LEN / 2.0),
                    turn(0.0, -a as f32, 0.0),
                    at(LEN, 1.0, 7.0),
                    Vec4::new(1.0, 1.0, 1.0, (0.15 + charge * 0.5) as f32),
                ));
            }
            if e.is_boss {
                continue;
            }
            let (scale, alpha, white) = phase(e, 0.2);
            let flashing = game.elapsed_ms < e.hit_flash_until || white > 0.01;
            let spin = i as f64;
            if let Some(n) = self.sprites.iter().position(|(kind, _)| *kind == e.kind) {
                let size = e.radius * 3.4 * if e.is_elite { 1.3 } else { 1.0 } * scale;
                let tint = if flashing {
                    vec3(2.2, 2.2, 2.2)
                } else if e.is_elite {
                    vec3(1.4, 0.7, 1.1)
                } else {
                    Vec3::ONE
                };
                flat[n].push(one(at(e.x, 7.0, e.y), Quat::IDENTITY, even(size), tint.extend(alpha as f32)));
                continue;
            }
            let dedicated = matches!(e.kind, EnemyKind::Sniper | EnemyKind::Shielded | EnemyKind::Healer);
            if dedicated {
                let r = e.radius * if e.is_elite { 1.3 } else { 1.1 };
                let turned = if e.kind == EnemyKind::Sniper {
                    turn(0.0, -atan2(game.player.y - e.y, game.player.x - e.x) as f32, 0.0)
                } else {
                    turn((time * 0.8 + spin) as f32, (time + spin) as f32, 0.0)
                };
                let instance = one(at(e.x, r + 2.0, e.y), turned, even(r * scale), Vec4::ONE);
                match e.kind {
                    EnemyKind::Sniper => sniper.push(instance),
                    EnemyKind::Shielded => shielded.push(instance),
                    _ => healer.push(instance),
                }
                continue;
            }
            let r = e.radius * 1.15;
            let color =
                if flashing { Vec3::ONE } else { hex(rgb(if e.color.is_empty() { "#cc4466" } else { e.color })) };
            let turned = turn((time * 0.8 + spin) as f32, (time * 1.1 + spin) as f32, 0.0);
            octa.push(one(at(e.x, r, e.y), turned, even(r * scale), color.extend(1.0)));
        }
        self.set(self.enemies, octa);
        self.set(self.sniper, sniper);
        self.set(self.shielded, shielded);
        self.set(self.healer, healer);
        self.set(self.beams, beams);
        for (n, all) in flat.into_iter().enumerate() {
            self.set(self.sprites[n].1, all);
        }
    }

    fn sync_boss(&mut self, game: &Game, time: f64) {
        let Some(b) = game.enemies.iter().find(|e| e.active && e.is_boss) else {
            self.scene[self.boss.group].visible = false;
            return;
        };
        self.scene[self.boss.group].visible = true;
        let r = b.radius;
        let float = r + 18.0 + (time * 1.5).sin() * 4.0;
        self.scene[self.boss.group].at = at(b.x, float, b.y);
        let (scale, alpha, _) = phase(b, 0.2);
        let phased = b.special_active;
        let strength = if phased {
            0.4
        } else if game.elapsed_ms < b.hit_flash_until {
            4.0
        } else {
            2.0
        };
        let paint = &mut self.scene[self.boss.paint];
        paint.emissive = hex(0xff_22_44) * strength;
        paint.blend = if alpha < 0.999 { Blend::Alpha } else { Blend::None };
        paint.opacity = alpha as f32;
        self.scene[self.boss.core].scale = even(r * scale);
        self.scene[self.boss.core].rot = turn((time * 0.5) as f32, (time * 0.7) as f32, 0.0);
        for (i, ring) in self.boss.rings.into_iter().enumerate() {
            let spin = 0.6 + i as f64 * 0.5;
            self.scene[ring].scale = even(r * scale);
            self.scene[ring].rot = turn(FRAC_PI_2 + i as f32 * 0.5, 0.0, (time * spin) as f32);
        }
        self.scene[self.boss.ring_paint].opacity = (if phased { 0.15 } else { 0.7 } * alpha) as f32;
    }

    fn sync_shots(&mut self, game: &Game, time: f64) {
        let mut shots = Vec::new();
        let mut bombs = Vec::new();
        for b in game.projectiles.iter().filter(|b| b.active) {
            if b.fuse > 0.0 {
                if bombs.len() < 10 {
                    let fill = 1.0 - b.fuse.max(0.0) / 1.3;
                    bombs.push(one(
                        at(b.x, 2.0, b.y),
                        Quat::IDENTITY,
                        at(b.blast_radius, 1.0, b.blast_radius),
                        Vec4::new(1.0, 1.0, 1.0, (0.12 + fill * 0.3) as f32),
                    ));
                }
                continue;
            }
            // Stretched along its way.
            let angle = atan2(b.vy, b.vx);
            let heavy = b.radius >= 6.0;
            let arc = b.is_player && b.chains > 0.0;
            let length = if b.pierce > 0.0 {
                8.0
            } else if arc {
                6.0
            } else {
                4.5
            };
            let girth = if heavy {
                1.9
            } else if arc {
                1.0
            } else {
                1.3
            };
            let color = if arc {
                0xcc_77_ff
            } else if b.is_player {
                if heavy { 0xbf_ff_ff } else { 0x66_f5_ff }
            } else {
                0xff_3b_d0
            };
            shots.push(one(
                at(b.x, 14.0, b.y),
                turn(0.0, -angle as f32, 0.0),
                at(b.radius * length, b.radius * girth, b.radius * girth),
                hex(color).extend(1.0),
            ));
        }
        self.set(self.shots, shots);
        self.set(self.bombs, bombs);

        let spin = time * 5.0;
        let blades = game
            .orbitals
            .iter()
            .take(8)
            .enumerate()
            .map(|(i, o)| {
                let turned = turn(0.0, (spin + i as f64 * 1.3) as f32, (time * 3.0) as f32);
                one(at(o.0, 14.0, o.1), turned, Vec3::splat(9.0), Vec4::ONE)
            })
            .collect();
        self.set(self.orbitals, blades);
    }

    fn sync_things(&mut self, game: &Game, time: f64) {
        let shards = game
            .shards
            .iter()
            .enumerate()
            .filter(|(_, s)| s.active)
            .map(|(i, s)| {
                let i = i as f64;
                let turned = turn((time * 2.0 + i) as f32, (time * 2.5 + i) as f32, 0.0);
                one(at(s.x, 20.0, s.y), turned, Vec3::ONE, Vec4::ONE)
            })
            .collect();
        self.set(self.shards, shards);

        let walls = game
            .obstacles
            .iter()
            .take(96)
            .filter(|o| {
                o.active
                    && !matches!(o.def.kind, ObstacleKind::Hazard | ObstacleKind::Billboard | ObstacleKind::Terminal)
            })
            .map(|o| {
                let d = o.def;
                let h = d.extrude_height.unwrap_or(40.0).max(20.0);
                one(at(d.x + d.w / 2.0, h / 2.0, d.y + d.h / 2.0), Quat::IDENTITY, at(d.w, h, d.h), Vec4::ONE)
            })
            .collect();
        self.set(self.obstacles, walls);

        let hearts = game
            .hearts
            .iter()
            .enumerate()
            .filter(|(_, h)| h.active)
            .map(|(i, h)| {
                let bob = 16.0 + (time * 4.0 + i as f64).sin() * 3.0;
                let turned = turn(0.0, (time * 2.0) as f32, FRAC_PI_2 / 2.0);
                one(at(h.x, bob, h.y), turned, Vec3::ONE, Vec4::ONE)
            })
            .collect();
        self.set(self.hearts, hearts);

        // A point of size 10 in three.js, seen at this field of view.
        const MOTE: f64 = 4.14;
        let motes = game
            .particles
            .iter()
            .filter(|p| p.active)
            .map(|p| {
                let a = (p.life / p.max_life).max(0.0) as f32;
                let color = hex(rgb(if p.color.is_empty() { "#ffffff" } else { p.color })) * a;
                one(at(p.x, 13.0, p.y), Quat::IDENTITY, even(MOTE), color.extend(1.0))
            })
            .collect();
        self.set(self.particles, motes);

        let waves = game
            .shockwaves
            .iter()
            .take(24)
            .map(|s| {
                let r = s.radius.max(0.001);
                let alpha = (s.life / s.max_life).max(0.0) * 0.85;
                one(at(s.x, 3.0, s.y), Quat::IDENTITY, at(r, 1.0, r), hex(rgb(s.color)).extend(alpha as f32))
            })
            .collect();
        self.set(self.waves, waves);
    }

    /// The picture: the view and what is done to it after. `bloom` is off only on a machine that cannot keep up.
    pub fn frame(&mut self, game: &Game, chase: &Chase, reduced: bool, bloom: bool) -> Frame {
        let calm = game.assist.calm;
        let boss = game.enemies.iter().any(|e| e.active && e.is_boss);
        let fx = if reduced { 0.35 } else { 1.0 };
        let escal = ((game.combo_multiplier.max(game.surge_multiplier) - 1.4) / 1.6).clamp(0.0, 1.0);
        let surge = ((game.surge_multiplier - 1.4) / 1.6).clamp(0.0, 1.0);
        let camera: Camera = chase.camera();
        let fog = Fog::Linear { color: self.fog, near: 600.0, far: 1600.0 };
        let view = View::new(self.root, camera).clear(Clear::Color(self.clear)).fog(fog);
        let mut frame = Frame::of(view).tone(Tone::None, 1.0);
        if bloom {
            let strength = if boss { 1.15 } else { 0.9 }
                + if game.player.focus_active { 0.55 } else { 0.0 }
                + escal * 0.5 * fx
                + chase.boss_flash * 0.8;
            frame = frame.bloom(strength as f32, 0.6, 0.2);
        }
        let (mut shift, mut grain) = (0.0, 0.0);
        if !calm && !reduced {
            shift = 0.0012 + if boss { 0.0008 } else { 0.0 } + chase.ca * 0.005 + surge * 0.0015 * fx;
            if game.elapsed_ms < game.player.hit_flash_until + 130.0 {
                shift += 0.0035;
            }
            grain = 0.22;
        }
        let darkness = 1.05 + surge * 0.5 * fx;
        let time = (chase.time % 64.0) as f32;
        self.scene.uniforms.set("uFx", Vec4::new(shift as f32, darkness as f32, grain, time));
        frame.post.passes = vec![self.after];
        frame
    }

    pub fn root(&self) -> Id<Node> {
        self.root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_follows_a_run_to_the_last_boss() {
        let mut game = Game::new(3);
        game.boss_rush = true;
        game.modifiers.max_hp_delta = 500.0;
        game.modifiers.damage_bonus = 30.0;
        game.start();
        let mut arena = Arena::new();
        let mut chase = Chase::default();
        for step in 0..20_000 {
            let near = game.enemies.iter().find(|e| e.active);
            let input = crate::engine::state::Input {
                mouse_x: near.map_or(900.0, |e| e.x),
                mouse_y: near.map_or(500.0, |e| e.y),
                ..Default::default()
            };
            game.update(1.0 / 60.0, &input);
            if let Some(choice) = game.pending_upgrades.first() {
                let id = choice.id;
                game.apply_upgrade(id);
            }
            if step % 100 == 0 {
                chase.follow(&game, 1.0 / 60.0, false);
                arena.sync(&game, &chase, false);
                let frame = arena.frame(&game, &chase, false, true);
                assert!(frame.post.bloom.is_some() && frame.post.passes.len() == 1 && frame.views.len() == 1);
            }
        }
        assert!(game.wave > 5);
    }
}
