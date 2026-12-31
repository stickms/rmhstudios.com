//! A small player of boxes on bones, with things to wear, as the converter writes them.

use serde_json::{Value as Json, json};
use tf2_loadout::loadout::Placement;
use tf2_loadout::models::Team;
use tf2_loadout::warpaint::WarPaint;

use super::*;
use crate::Press;
use crate::stage::{Item, Player};

/// A bone: its name, the one above it, and where it is in that one.
type Bone = (&'static str, Option<usize>, [f32; 3]);

const PLAYER: [Bone; 6] = [
    ("bip_pelvis", None, [0.0, 0.9, 0.0]),
    ("bip_spine", Some(0), [0.0, 0.3, 0.0]),
    ("bip_head", Some(1), [0.0, 0.4, 0.0]),
    ("bip_arm", Some(1), [0.25, 0.3, 0.0]),
    ("bip_foot_L", Some(0), [0.12, -0.8, 0.0]),
    ("bip_foot_R", Some(0), [-0.12, -0.8, 0.0]),
];

/// A box: which bone it is on, its middle in the model, its size, its material, and what is noted on it.
struct Cube {
    bone: usize,
    at: [f32; 3],
    size: [f32; 3],
    material: usize,
    note: Json,
}

fn cube(bone: usize, at: [f32; 3], size: [f32; 3], material: usize) -> Cube {
    Cube { bone, at, size, material, note: Json::Null }
}

#[derive(Default)]
struct Glb {
    bin: Vec<u8>,
    views: Vec<Json>,
    accessors: Vec<Json>,
}

impl Glb {
    fn view(&mut self, bytes: &[u8]) -> usize {
        self.bin.resize(self.bin.len().next_multiple_of(4), 0);
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bin.len(), "byteLength": bytes.len() }));
        self.bin.extend(bytes);
        self.views.len() - 1
    }
    fn floats(&mut self, of: &[f32], kind: &str, parts: usize) -> usize {
        let bytes: Vec<u8> = of.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        let edge = |f: fn(f32, f32) -> f32, from: f32| -> Vec<f32> {
            (0..parts).map(|p| of.iter().skip(p).step_by(parts).fold(from, |a, b| f(a, *b))).collect()
        };
        self.accessors
            .push(json!({ "bufferView": view, "componentType": 5126, "count": of.len() / parts, "type": kind,
            "min": edge(f32::min, f32::MAX), "max": edge(f32::max, f32::MIN) }));
        self.accessors.len() - 1
    }
    fn shorts(&mut self, of: &[u16], kind: &str, parts: usize) -> usize {
        let bytes: Vec<u8> = of.iter().flat_map(|v| v.to_le_bytes()).collect();
        let view = self.view(&bytes);
        self.accessors
            .push(json!({ "bufferView": view, "componentType": 5123, "count": of.len() / parts, "type": kind }));
        self.accessors.len() - 1
    }
}

/// `turn` is the bone an idle clip turns, a quarter of the way round in a second and back.
fn glb(bones: &[Bone], cubes: &[Cube], materials: Json, extras: Json, turn: Option<usize>) -> Vec<u8> {
    let mut out = Glb::default();
    let place = |mut at: Option<usize>| {
        let mut sum = Vec3::ZERO;
        while let Some(bone) = at {
            sum += Vec3::from(bones[bone].2);
            at = bones[bone].1;
        }
        sum
    };
    let mut primitives = Vec::new();
    for cube in cubes {
        let shape = gl::shape::cuboid(cube.size[0], cube.size[1], cube.size[2]);
        let flat = |all: &[Vec3], by: Vec3| all.iter().flat_map(|p| (*p + by).to_array()).collect::<Vec<f32>>();
        let count = shape.positions.len();
        let mut attributes = json!({
            "POSITION": out.floats(&flat(&shape.positions, cube.at.into()), "VEC3", 3),
            "NORMAL": out.floats(&flat(&shape.normals, Vec3::ZERO), "VEC3", 3),
            "TEXCOORD_0": out.floats(&shape.uvs.iter().flat_map(|uv| uv.to_array()).collect::<Vec<_>>(), "VEC2", 2),
        });
        if !bones.is_empty() {
            let joints: Vec<u16> = (0..count).flat_map(|_| [cube.bone as u16, 0, 0, 0]).collect();
            let weights: Vec<f32> = (0..count).flat_map(|_| [1.0, 0.0, 0.0, 0.0]).collect();
            attributes["JOINTS_0"] = out.shorts(&joints, "VEC4", 4).into();
            attributes["WEIGHTS_0"] = out.floats(&weights, "VEC4", 4).into();
        }
        let index: Vec<u16> = shape.index.iter().map(|i| *i as u16).collect();
        let index = out.shorts(&index, "SCALAR", 1);
        primitives.push(
            json!({ "attributes": attributes, "indices": index, "material": cube.material, "extras": cube.note }),
        );
    }
    let mut nodes = vec![json!({ "name": "model", "mesh": 0 })];
    let mut roots = vec![0];
    let (mut skins, mut clips) = (Json::Null, Json::Null);
    if !bones.is_empty() {
        nodes[0]["skin"] = 0.into();
        for (at, (name, parent, by)) in bones.iter().enumerate() {
            let children: Vec<_> = (0..bones.len()).filter(|b| bones[*b].1 == Some(at)).map(|b| b + 1).collect();
            let mut node = json!({ "name": name, "translation": by });
            if !children.is_empty() {
                node["children"] = json!(children);
            }
            nodes.push(node);
            if parent.is_none() {
                roots.push(at + 1);
            }
        }
        let back: Vec<f32> =
            (0..bones.len()).flat_map(|bone| gl::Mat4::from_translation(-place(Some(bone))).to_cols_array()).collect();
        let back = out.floats(&back, "MAT4", 16);
        skins = json!([{ "joints": (1..=bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": back }]);
    }
    if let Some(bone) = turn {
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let times = out.floats(&[0.0, 1.0, 2.0], "SCALAR", 1);
        let turns = out.floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, half, half, 0.0, 0.0, 0.0, 1.0], "VEC4", 4);
        clips = json!([{ "name": "idle", "samplers": [{ "input": times, "output": turns }],
            "channels": [{ "sampler": 0, "target": { "node": bone + 1, "path": "rotation" } }] }]);
    }
    let mut images = Vec::new();
    for png in PICTURES {
        let view = out.view(png);
        images.push(json!({ "bufferView": view, "mimeType": "image/png" }));
    }
    let textures: Vec<_> = (0..images.len()).map(|at| json!({ "source": at, "sampler": 0 })).collect();
    out.bin.resize(out.bin.len().next_multiple_of(4), 0);
    let mut file = json!({
        "asset": { "version": "2.0" }, "scene": 0, "scenes": [{ "nodes": roots, "extras": extras }], "nodes": nodes,
        "meshes": [{ "primitives": primitives }], "materials": materials, "textures": textures, "images": images,
        "samplers": [{ "magFilter": 9728, "minFilter": 9728 }],
        "accessors": out.accessors, "bufferViews": out.views, "buffers": [{ "byteLength": out.bin.len() }],
    });
    if !skins.is_null() {
        file["skins"] = skins;
    }
    if !clips.is_null() {
        file["animations"] = clips;
    }
    let mut text = file.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let word = |n: usize| (n as u32).to_le_bytes();
    let whole = 28 + text.len() + out.bin.len();
    [&b"glTF"[..], &word(2), &word(whole), &word(text.len()), b"JSON", &text, &word(out.bin.len()), b"BIN\0", &out.bin]
        .concat()
}

/// RED's picture and BLU's: 2 by 2, the right half with an alpha of 0, where no paint goes.
const PICTURES: [&[u8]; 2] = [include_bytes!("red.png"), include_bytes!("blu.png")];

fn cloth(extras: Json) -> Json {
    json!({ "pbrMetallicRoughness": { "baseColorTexture": { "index": 0 }, "metallicFactor": 0, "roughnessFactor": 0.8 },
        "extras": extras })
}
fn plain(r: f32, g: f32, b: f32) -> Json {
    json!({ "pbrMetallicRoughness": { "baseColorFactor": [r, g, b, 1], "metallicFactor": 0.1, "roughnessFactor": 0.6 } })
}

fn body() -> Vec<u8> {
    let mut cap = cube(2, [0.0, 1.95, 0.0], [0.34, 0.1, 0.34], 1);
    cap.note = json!({ "bodygroup": "hat", "sub": 0 });
    let cubes = [
        cube(1, [0.0, 1.25, 0.0], [0.45, 0.7, 0.25], 0),
        cube(2, [0.0, 1.75, 0.0], [0.28, 0.3, 0.28], 2),
        cube(3, [0.55, 1.5, 0.0], [0.6, 0.12, 0.12], 2),
        cube(4, [0.12, 0.45, 0.0], [0.16, 0.9, 0.16], 1),
        cube(5, [-0.12, 0.45, 0.0], [0.16, 0.9, 0.16], 1),
        cap,
    ];
    let blu = json!({ "blu": { "baseColorTexture": 1 } });
    let materials = json!([cloth(blu), plain(0.2, 0.2, 0.25), plain(0.8, 0.55, 0.4)]);
    glb(&PLAYER, &cubes, materials, Json::Null, Some(3))
}

fn matrix(x: f32, y: f32, z: f32) -> Vec<f32> {
    gl::Mat4::from_translation(vec3(x, y, z)).to_cols_array().to_vec()
}

/// A hat of one piece, with lights only a festive one has. The player has no `prp_hat`, but what that hangs from.
fn hat() -> Vec<u8> {
    let cubes = [cube(0, [0.0, 0.1, 0.0], [0.4, 0.2, 0.4], 0), cube(0, [0.0, 0.25, 0.0], [0.1, 0.1, 0.1], 1)];
    let mut lights = plain(1.0, 0.9, 0.2);
    lights["extras"] = json!({ "festive": true });
    let extras = json!({
        "attach": { "bone": "prp_hat", "pose": matrix(9.0, 9.0, 9.0),
            "fallbacks": [{ "bone": "bip_head", "pose": matrix(0.0, 0.3, 0.0) }] },
        "particleAttachments": { "unusual": { "bone": "bip_head", "bind": matrix(0.0, 0.0, 0.0),
            "pose": matrix(0.0, 0.5, 0.0) } },
    });
    glb(&[], &cubes, json!([cloth(json!({ "tint": true, "tintDefault": [1, 1, 1] })), lights]), extras, None)
}

/// Boots on the player's feet, and a tassel on a bone of their own that swings.
fn boots() -> Vec<u8> {
    let bones: [Bone; 4] = [
        ("bip_pelvis", None, [0.0, 0.9, 0.0]),
        ("bip_foot_L", Some(0), [0.12, -0.8, 0.0]),
        ("bip_foot_R", Some(0), [-0.12, -0.8, 0.0]),
        ("tassel", Some(1), [0.0, 0.1, 0.1]),
    ];
    let cubes = [
        cube(1, [0.12, 0.12, 0.04], [0.22, 0.24, 0.34], 0),
        cube(2, [-0.12, 0.12, 0.04], [0.22, 0.24, 0.34], 0),
        cube(3, [0.12, 0.2, 0.25], [0.05, 0.05, 0.1], 0),
    ];
    let jiggle = json!([{ "bone": "tassel", "length": 0.1, "yawStiffness": 100, "yawDamping": 5, "pitchStiffness": 100,
        "pitchDamping": 5, "alongStiffness": 100, "alongDamping": 5, "angleLimit": 1 }]);
    let extras = json!({ "attach": { "bone": "bip_pelvis", "pose": matrix(0.0, 0.0, 0.0) }, "boneMerge": true,
        "jiggle": jiggle });
    glb(&bones, &cubes, json!([plain(0.35, 0.15, 0.05)]), extras, None)
}

const BODY: &str = "/m/class_scout.glb";
const CLIP: &str = "/m/anim_scout_wave.glb";

fn part(key: &str) -> Part {
    let url = ["/m/", key, ".glb"].concat();
    Part { key: key.into(), url, tint: None, paint: None, effect: None, festive: false }
}
fn stage(parts: &[&str]) -> Stage {
    let parts = parts.iter().map(|key| part(key)).collect();
    let player = Player {
        body: BODY.into(),
        class: TfClass::Scout,
        bodygroups: Bodygroups::default(),
        parts,
        effect: None,
        clip: None,
    };
    Stage { show: Show::Player(player), team: Team::Red, turning: 0.0, bare: false }
}
fn player(of: &mut Stage) -> &mut Player {
    let Show::Player(player) = &mut of.show else { panic!() };
    player
}

fn file(url: &str) -> Option<Vec<u8>> {
    match url.rsplit('/').next()? {
        "class_scout.glb" => Some(body()),
        "hat.glb" => Some(hat()),
        "boots.glb" => Some(boots()),
        // The same movement on another bone.
        "anim_scout_wave.glb" => {
            Some(glb(&PLAYER, &[cube(0, [0.0; 3], [1.0; 3], 0)], json!([{}]), Json::Null, Some(2)))
        }
        "manifest.json" => Some(json!({ "effects": { "13": EFFECT } }).to_string().into_bytes()),
        name if EFFECT.ends_with(name) => Some(bundle().to_string().into_bytes()),
        _ => None,
    }
}

const EFFECT: &str = "effects/0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef.json";

fn bundle() -> Json {
    let op = |function: &str, params: Json| json!({ "function": function, "params": params });
    json!({ "v": 1, "id": 13, "system": "glow", "schema": { "attachment": "unusual" }, "systems": { "glow": {
        "options": { "max_particles": 20, "radius": 4 }, "material": "m", "children": [], "forces": [], "constraints": [],
        "renderers": [op("render_animated_sprites", json!({}))],
        "emitters": [op("emit_continuously", json!({ "emission_rate": 20 }))],
        "initializers": [op("Lifetime Random", json!({ "lifetime_min": 1, "lifetime_max": 1 })),
            op("Position Within Sphere Random", json!({ "distance_max": 1 }))],
        "operators": [op("Lifespan Decay", json!({}))],
    } }, "materials": { "m": { "shader": "spritecard", "params": { "$additive": "1" }, "proxies": [],
        "textures": { "$basetexture": { "width": 8, "height": 8, "flags": 0, "frames": [], "sequences": {} } } } } })
}

/// Hands over every file that is asked for, and tells the pictures are there.
fn settle(world: &mut World) {
    for _ in 0..6 {
        for url in world.waiting().into_iter().map(str::to_owned).collect::<Vec<_>>() {
            world.arrive(&url, file(&url));
        }
        world.step(0.0);
        if world.pantry().is_some() {
            world.pictures_came();
        }
        world.drawn();
    }
}

fn shown(stage: &Stage) -> World {
    let mut world = World::new(|| 0.0);
    world.resize(300.0, 400.0);
    world.set(stage);
    settle(&mut world);
    world
}

/// How many of a figure's meshes are drawn.
fn seen(world: &World, figure: &Figure) -> Vec<bool> {
    figure.actor.meshes.iter().map(|mesh| world.scene[*mesh].layers & SEEN != 0).collect()
}
fn worn(world: &World, at: usize) -> &Figure {
    world.parts[at].figure.as_ref().unwrap()
}
fn near(a: Vec3, b: Vec3) -> bool {
    (a - b).length() < 1e-4
}

#[test]
fn a_player_comes_and_is_framed_from_the_front() {
    let mut world = World::new(|| 0.0);
    world.resize(300.0, 400.0);
    world.set(&stage(&["hat", "gone"]));
    assert_eq!(world.waiting(), [BODY, "/m/hat.glb", "/m/gone.glb"]);
    assert!(world.is_moving());
    settle(&mut world);
    assert_eq!(world.events(), [Event::Loading, Event::PartFailed("gone".into()), Event::Ready]);
    let camera = world.camera();
    // Two metres high, and wider than half of that with the arm: what is wider for its canvas counts.
    let (width, height) = (0.85 + 0.225, 2.0);
    let half = f32::max(height, width / 0.75) / 2.0;
    let away = half / 15.0_f32.to_radians().tan() * 1.15;
    assert!(near(camera.at, vec3((0.85 - 0.225) / 2.0, 1.0, away)), "{camera:?}");
    assert!((camera.forward() - Vec3::NEG_Z).length() < 1e-5);
    world.set(&stage(&[]));
    assert!(world.events().is_empty() && world.parts.is_empty(), "the same player does not come anew");
}

#[test]
fn what_is_missing_is_said_once() {
    let mut other = stage(&[]);
    player(&mut other).body = "/m/none.glb".into();
    assert_eq!(shown(&other).events(), [Event::Loading, Event::Failed]);
}

#[test]
fn a_hat_sits_on_the_head_and_goes_with_it() {
    let mut on = stage(&["hat"]);
    player(&mut on).clip = Some(CLIP.into());
    let mut world = shown(&on);
    let root = |world: &World| world.scene[worn(world, 0).actor.root].world.w_axis.truncate();
    assert!(near(root(&world), vec3(0.0, 1.9, 0.0)), "{}", root(&world));
    // A second later the clip has turned the head by a quarter to the left, and the hat is beside it.
    for _ in 0..10 {
        world.step(0.1);
    }
    let at = root(&world);
    assert!((at - vec3(-0.3, 1.6, 0.0)).length() < 0.02, "{at}");
    // One with no lights of its own shows none.
    assert_eq!(seen(&world, worn(&world, 0)), [true, false]);
    player(&mut on).parts[0].festive = true;
    world.set(&on);
    assert_eq!(seen(&world, worn(&world, 0)), [true, true]);
}

#[test]
fn boots_hang_on_the_players_own_feet() {
    let mut world = shown(&stage(&["boots", "hat"]));
    let before = world.scene.all(world.root).len();
    let boots = worn(&world, 0);
    let body = &world.body.as_ref().unwrap().figure;
    let skin = &world.scene[world.scene[boots.actor.meshes[0]].skin.unwrap()];
    let foot = body.node(&world.scene, "bip_foot_l").unwrap();
    assert_eq!(skin.joints[1], foot);
    assert_eq!(boots.node(&world.scene, "bip_foot_l"), None, "its own copy is gone");
    let tassel = boots.node(&world.scene, "tassel").unwrap();
    assert_eq!((skin.joints[3], world.scene[tassel].parent()), (tassel, Some(foot)));
    assert_eq!(world.scene.find(world.root, "tassel"), None, "a clip must not find what is worn");
    let extent = boots.extent(&world.scene);
    assert!(near(extent.low, vec3(-0.23, 0.0, -0.13)) && near(extent.high, vec3(0.23, 0.24, 0.3)), "{extent:?}");

    // Moved aside, the foot takes the boot with it, and the tassel swings behind.
    world.scene[foot].at.x += 0.5;
    world.step(0.05);
    let rest = world.scene[tassel].rot;
    world.scene[foot].rot = gl::Quat::from_rotation_z(0.8);
    world.step(0.05);
    assert!(world.scene[tassel].rot.angle_between(rest) > 0.05);
    world.scene[foot].at.x -= 0.5;

    world.set(&stage(&["hat"]));
    settle(&mut world);
    let nodes = world.scene.all(world.root);
    assert!(world.scene.get(tassel).is_none() && world.scene.get(foot).is_some());
    // The boots were a root, their file's root, three meshes and the one bone that moved.
    assert_eq!(before - nodes.len(), 6);
}

#[test]
fn a_hat_takes_the_players_cap_off_and_blu_is_blue() {
    let mut on = stage(&["hat"]);
    let mut world = shown(&on);
    let map = |world: &World, figure: &Figure| {
        let gl::What::Mesh(_, material) = world.scene[figure.actor.meshes[0]].what else { panic!() };
        world.scene[material].clone()
    };
    let body = |world: &World| world.body.as_ref().map(|body| &body.figure).unwrap() as *const Figure;
    assert!(seen(&world, &world.body.as_ref().unwrap().figure).iter().all(|seen| *seen));
    let size = world.body.as_ref().unwrap().figure.extent(&world.scene).size();
    let same = body(&world);
    player(&mut on).bodygroups.set("hat", 1);
    player(&mut on).parts[0].tint = Some("#ff0000".into());
    on.team = Team::Blu;
    world.set(&on);
    let figure = &world.body.as_ref().unwrap().figure;
    assert_eq!(seen(&world, figure), [true, true, true, true, true, false]);
    assert_eq!((size, same), (figure.extent(&world.scene).size(), body(&world)), "nothing is made anew or framed anew");
    let [red, blu] = [0, 1].map(|at| Some(figure.model.prefab.textures[at]));
    assert_eq!(map(&world, figure).map, red, "until the other picture is there");
    settle(&mut world);
    let figure = &world.body.as_ref().unwrap().figure;
    assert_eq!(map(&world, figure).map, blu);
    let hat = map(&world, worn(&world, 0));
    assert_eq!(hat.uniforms.get("uPaint"), Some(&gl::Value::V3(Vec3::X)));
    assert_eq!(hat.uniforms.get("uPaintHow"), Some(&gl::Value::V2(gl::vec2(0.0, 1.0))));
}

#[test]
fn nothing_moves_by_itself_under_still() {
    let mut on = stage(&["hat"]);
    on.turning = 1.0;
    player(&mut on).clip = Some(CLIP.into());
    player(&mut on).parts[0].effect =
        Some(EffectSpec { id: 13, suffix: None, placement: Placement { x: 0.0, y: 0.0, z: 0.0, s: 1.0 } });
    let mut world = World::new(|| 0.0);
    world.resize(300.0, 400.0);
    world.set_still(true);
    world.set(&on);
    settle(&mut world);
    let places =
        |world: &World| world.scene.all(world.root).iter().map(|id| world.scene[*id].world).collect::<Vec<_>>();
    let (was, cards) = (places(&world), world.effects_shown().next().unwrap().layers[0].cards.clone());
    assert!(!cards.is_empty() && !world.is_moving());
    // The middle of the clip, where the head is turned the farthest.
    let hat = world.scene[worn(&world, 0).actor.root].world.w_axis.truncate();
    assert!(near(hat, vec3(-0.3, 1.6, 0.0)), "{hat}");
    world.step(0.1);
    assert_eq!((places(&world), &world.effects_shown().next().unwrap().layers[0].cards), (was.clone(), &cards));
    // A hand still turns it.
    world.orbit.as_mut().unwrap().press(Press::Turn(gl::vec2(40.0, 0.0)));
    assert!(world.is_moving());
    world.step(0.016);
    assert!(!world.orbit.as_ref().unwrap().moving() && world.camera().at.x < 0.0);
    world.set_still(false);
    world.step(0.1);
    assert!(world.is_moving() && places(&world) != was);
}

#[test]
fn an_effect_is_where_the_hat_has_it() {
    let mut on = stage(&["hat"]);
    let effect = |s| Some(EffectSpec { id: 13, suffix: None, placement: Placement { x: 0.0, y: 0.0, z: 0.0, s } });
    player(&mut on).parts[0].effect = effect(1.0);
    let mut world = shown(&on);
    let shown = world.effects_shown().next().unwrap();
    // Run ahead for as long as its particles live, there are as many as there ever will be.
    let cards = &shown.layers[0].cards;
    let (count, stride) = (cards.len() / 31, 31);
    assert!((15..=21).contains(&count), "{count}");
    let middle = (0..count).map(|at| Vec3::from_slice(&cards[at * stride..])).sum::<Vec3>() / count as f32;
    // The head is at 1.6, and the place for effects half a metre above.
    assert!((middle - vec3(0.0, 2.1, 0.0)).length() < 0.02, "{middle}");
    assert_eq!((shown.scale, shown.needs()), (1.0, [true, false]));
    player(&mut on).parts[0].effect = effect(2.0);
    world.set(&on);
    settle(&mut world);
    let shown = world.effects_shown().next().unwrap();
    assert!((shown.shift.y + 2.1).abs() < 1e-4, "it grows out of its first point: {:?}", shown.shift);
    player(&mut on).parts[0].effect = None;
    world.set(&on);
    assert_eq!(world.effects_shown().count(), 0);
}

#[test]
fn an_item_by_itself_is_seen_from_above_its_side() {
    let item = Item { part: part("hat"), class: Some(TfClass::Heavy) };
    let mut on = Stage { show: Show::Item(item), team: Team::Red, turning: 0.0, bare: false };
    let mut world = shown(&on);
    assert_eq!(world.events(), [Event::Loading, Event::Ready]);
    assert!(!world.is_moving(), "at rest nothing is drawn");
    let extent = worn(&world, 0).extent(&world.scene);
    let radius = extent.size().length() / 2.0;
    let away = world.camera().at - extent.middle();
    assert!((away.length() - radius / 17.5_f32.to_radians().sin() * 1.15).abs() < 1e-3);
    assert!(near(away.normalize(), vec3(0.7, 0.4, 1.0).normalize()));
    on.turning = 1.0;
    world.set(&on);
    world.step(0.1);
    assert!(world.is_moving() && world.scene[world.table].rot.y > 0.04);
}

#[test]
fn a_war_paint_is_made_when_all_of_it_is_there() {
    let mut on =
        Stage { show: Show::Item(Item { part: part("hat"), class: None }), team: Team::Red, turning: 0.0, bare: false };
    let mut world = shown(&on);
    let paint = |seed| Some(WarPaint { script: "Kit".into(), wear: 1, seed });
    let Show::Item(item) = &mut on.show else { panic!() };
    item.part.paint = paint(1);
    let map = |world: &World| {
        let gl::What::Mesh(_, material) = world.scene[worn(world, 0).actor.meshes[0]].what else { panic!() };
        world.scene[material].map.unwrap()
    };
    let own = map(&world);
    world.set(&on);
    world.step(0.0);
    let kit = json!({ "w": [["m", ["t", "a/b", 0], ["t", "a/b_ao", 0]], null, null, null, null] }).to_string();
    assert_eq!(world.waiting(), ["/api/tf2-loadout/paintkits/kits/kit.json"]);
    world.arrive("/api/tf2-loadout/paintkits/kits/kit.json", Some(kit.into_bytes()));
    world.step(0.0);
    world.arrive("/api/tf2-loadout/paintkits/tex/a/b_ao.webp", None);
    world.arrive("/api/tf2-loadout/paintkits/tex/a/b.webp", Some(vec![1]));
    world.step(0.0);
    let wanted = world.undecoded();
    assert_eq!((wanted.len(), map(&world)), (1, own));
    world.decoded(&wanted[0].0, Some((1, 1, vec![10, 20, 30, 255])));
    world.step(0.0);
    let painted = map(&world);
    let gl::texture::Source::Pixels { data, .. } = &world.scene[painted].source else { panic!() };
    assert_eq!((data.len(), &data[..4]), (512 * 512 * 4, &[10, 20, 30, 255][..]));
    // Another seed, and the old picture is gone; no paint, and the hat has its own again.
    let Show::Item(item) = &mut on.show else { panic!() };
    item.part.paint = paint(2);
    world.set(&on);
    assert_eq!(map(&world), painted);
    world.step(0.0);
    assert!(map(&world) != painted && world.scene.get_texture(painted).is_none());
    let Show::Item(item) = &mut on.show else { panic!() };
    item.part.paint = None;
    world.set(&on);
    assert_eq!(map(&world), own);
}

#[test]
fn files_nobody_wears_are_let_go_of() {
    let mut world = shown(&stage(&["hat"]));
    let hat = worn(&world, 0).model.prefab.textures[0];
    for at in 0..SPARE_MODELS + 2 {
        let url = format!("/m/spare{at}.glb");
        world.files.get(&url, Kind::Model);
        world.arrive(&url, Some(super::tests::hat()));
    }
    world.step(0.0);
    world.set(&stage(&[]));
    world.set(&stage(&["boots"]));
    let models = world.files.all.iter().filter(|(.., file)| matches!(file, File::Model(_))).count();
    // The body, and as many spare ones as are kept. The hat was the oldest.
    assert_eq!(models, 1 + SPARE_MODELS);
    assert!(world.scene.get_texture(hat).is_none());
    // Broken files are missing ones.
    world.arrive("/m/boots.glb", Some(b"glTF".to_vec()));
    world.step(0.0);
    assert!(world.parts[0].failed);
}
