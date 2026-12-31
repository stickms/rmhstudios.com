//! The store's side of the game, held to what the TypeScript gives (`play.jsonl`, written by `play-trace.ts`): the
//! camera, the walking, the drags, the trigger and the tools. What goes through `Math.sin`, `cos`, `exp` or `log` is
//! held to within [`NEAR`]: their last bit differs from one JavaScript engine to another (Node 26's `sin` is not
//! `libm`'s), and none of it is a rule.

use hearthworks::engine::types::{Command, Tile, World};
use hearthworks::play::camera::{Pose, blend, ease, iso_pose, step_view_progress, third_pose};
use hearthworks::play::combat_input::Trigger;
use hearthworks::play::runtime::{Runtime, camera_relative_move};
use hearthworks::play::store::{Store, Tool, ViewKind};
use hearthworks::play::{avatar, city_input, tools};
use hearthworks::scene::mesh;
use serde_json::Value;

const NEAR: f64 = 1e-9;

#[track_caller]
fn near(got: &[f64], wanted: &[f64], at: &str) {
    assert_eq!(got.len(), wanted.len(), "{at}");
    for (got, wanted) in got.iter().zip(wanted) {
        assert!((got - wanted).abs() <= NEAR * wanted.abs().max(1.0), "{at}: {got} is not {wanted}");
    }
}
fn numbers(p: Pose) -> Vec<f64> {
    [&p.position[..], &p.target[..], &[p.fov][..]].concat()
}
/// Commands as text, their aimed points rounded: a shot's goes through `sin`.
fn coarse(all: Vec<String>) -> Vec<String> {
    let round = |word: &str| match word.trim_end_matches([',', ' ', '}']).parse::<f64>() {
        Ok(n) => format!("{n:.9}"),
        Err(_) => word.to_owned(),
    };
    all.iter().map(|c| c.split(' ').map(round).collect::<Vec<_>>().join(" ")).collect()
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("no number: {v}"))
}
fn i(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("no whole number: {v}"))
}
fn tile(v: &Value) -> Tile {
    Tile { x: i(&v["x"]), z: i(&v["z"]) }
}
fn commands(v: &Value) -> Vec<String> {
    let read = |c: &Value| serde_json::from_value::<Command>(c.clone()).unwrap_or_else(|e| panic!("{e}: {c}"));
    v.as_array().unwrap().iter().map(|c| format!("{:?}", read(c))).collect()
}
fn debug(all: &[Command]) -> Vec<String> {
    all.iter().map(|c| format!("{c:?}")).collect()
}
fn pose(v: &Value) -> Pose {
    let three = |v: &Value| [f(&v[0]), f(&v[1]), f(&v[2])];
    Pose { position: three(&v["position"]), target: three(&v["target"]), fov: f(&v["fov"]) }
}

/// The TypeScript's `{ kind, ... }`.
fn armed(v: &Value) -> Tool {
    let mut of = v.as_object().unwrap().clone();
    let kind = of.remove("kind").unwrap();
    let mut name = kind.as_str().unwrap().to_owned();
    name[..1].make_ascii_uppercase();
    let tool = if of.is_empty() { Value::String(name) } else { serde_json::json!({ name: of }) };
    serde_json::from_value(tool).unwrap()
}

#[test]
fn as_the_typescript_has_it() {
    let text = include_str!("play.jsonl");
    let mut towns: Vec<World> = Vec::new();
    let mut seen = std::collections::BTreeMap::new();
    for (line, case) in text.lines().enumerate() {
        let c: Value = serde_json::from_str(case).unwrap();
        let kind = c["k"].as_str().unwrap().to_owned();
        *seen.entry(kind.clone()).or_insert(0) += 1;
        let at = format!("line {}", line + 1);
        match kind.as_str() {
            "town" => towns.push(serde_json::from_value(c["world"].clone()).unwrap()),
            "mesh" => {
                let world = &towns[i(&c["town"]) as usize];
                let mesh = match c["which"].as_str().unwrap() {
                    "terrain" => mesh::terrain(world),
                    "roads" => mesh::roads(world),
                    _ => mesh::zones(world),
                };
                // The TypeScript's are 32-bit, and written to five places.
                let same = |got: &[[f64; 3]], wanted: &Value| {
                    let wanted: Vec<f64> = wanted.as_array().unwrap().iter().map(f).collect();
                    let got: Vec<f64> = got.concat();
                    assert_eq!(got.len(), wanted.len(), "{at}");
                    for (got, wanted) in got.iter().zip(wanted) {
                        assert!((got - wanted).abs() < 2e-5, "{at}: {got} is not {wanted}");
                    }
                };
                same(&mesh.positions, &c["positions"]);
                same(&mesh.normals, &c["normals"]);
                same(&mesh.colors, &c["colors"]);
                let indices: Vec<i64> = c["indices"].as_array().unwrap().iter().map(i).collect();
                assert_eq!(mesh.indices.iter().map(|&n| i64::from(n)).collect::<Vec<_>>(), indices, "{at}");
            }
            "camera" => {
                let progress = f(&c["progress"]);
                let target: ViewKind = serde_json::from_value(c["target"].clone()).unwrap();
                assert_eq!(step_view_progress(progress, target, f(&c["dt"])), f(&c["stepped"]), "{at}");
                assert_eq!(ease(progress), f(&c["eased"]), "{at}");
                let a = &c["avatar"];
                let iso = iso_pose((f(&c["center"]["x"]), f(&c["center"]["z"])), f(&c["distance"]));
                assert_eq!(iso, pose(&c["iso"]), "{at}");
                let third = third_pose(f(&a["x"]), f(&a["z"]), f(&a["yaw"]), f(&a["y"]));
                near(&numbers(blend(iso, third, ease(progress))), &numbers(pose(&c["pose"])), &at);
            }
            "sums" => {
                let front = tools::tile_in_front(f(&c["x"]), f(&c["z"]), f(&c["yaw"]));
                assert_eq!(front, (i(&c["front"]["x"]), i(&c["front"]["z"])), "{at}");
                let blend = avatar::locomotion_blend(f(&c["speed"]));
                assert_eq!(blend.to_vec(), c["blend"].as_array().unwrap().iter().map(f).collect::<Vec<_>>(), "{at}");
            }
            "relative" => {
                let out = camera_relative_move(f(&c["forward"]), f(&c["right"]), f(&c["yaw"]));
                near(&[out.0, out.1], &[f(&c["out"][0]), f(&c["out"][1])], &at);
            }
            "drag" => {
                let (a, b) = (tile(&c["a"]), tile(&c["b"]));
                let tiles: Vec<Tile> = c["tiles"].as_array().unwrap().iter().map(tile).collect();
                assert_eq!(city_input::road_tiles(a, b), tiles, "{at}");
                let remove = c["remove"].as_bool().unwrap();
                assert_eq!(debug(&city_input::road_commands(a, b, remove)), commands(&c["roads"]), "{at}");
                let rect = &c["rect"];
                let rect = [i(&rect["x"]), i(&rect["z"]), i(&rect["x2"]), i(&rect["z2"])];
                assert_eq!(city_input::brush_rect(a, b), rect, "{at}");
                let zone = city_input::zone_command(hearthworks::engine::ids::ZoneId::Homes, a, b);
                assert_eq!(debug(&[zone]), commands(&Value::Array(vec![c["zone"].clone()])), "{at}");
            }
            "walk" => {
                let world = &towns[i(&c["town"]) as usize];
                let s = &c["start"];
                let mut walker = avatar::Avatar { x: f(&s[0]), z: f(&s[1]), yaw: f(&s[2]), speed: f(&s[3]) };
                for (n, step) in c["steps"].as_array().unwrap().iter().enumerate() {
                    let input = (f(&step[0]), f(&step[1]));
                    let run = step[2].as_bool().unwrap();
                    walker = avatar::step_avatar(world, walker, input, run, f(&step[3]));
                    let wanted = [f(&step[4]), f(&step[5]), f(&step[6]), f(&step[7])];
                    near(&[walker.x, walker.z, walker.yaw, walker.speed], &wanted, &format!("{at}, frame {n}"));
                }
            }
            "tool" => {
                let mut store = Store::new(1.0, 8.0);
                store.world = towns[i(&c["town"]) as usize].clone();
                store.tool = armed(&c["tool"]);
                let how = if c["how"] == "apply" { tools::apply_tool_at } else { tools::interact_at };
                how(&mut store, i(&c["x"]), i(&c["z"]));
                assert_eq!(debug(&store.pending), commands(&c["sent"]), "{at}: {case}");
            }
            "fire" => {
                let mut store = Store::new(1.0, 8.0);
                let player = store.world.players.get_mut("local").unwrap();
                (player.x, player.z) = (f(&c["player"][0]), f(&c["player"][1]));
                player.arms.equipped = serde_json::from_value(c["gun"].clone()).unwrap();
                let mut runtime = Runtime::new(0.0, 0.0);
                let a = &c["avatar"];
                runtime.avatar = avatar::Avatar { x: f(&a[0]), z: f(&a[1]), yaw: f(&a[2]), speed: 0.0 };
                let mut trigger = Trigger::default();
                for shot in c["shots"].as_array().unwrap() {
                    let sent = trigger.fire(&mut store, &runtime, f(&shot[0]));
                    assert_eq!(sent, shot[1].as_bool().unwrap(), "{at}");
                }
                assert_eq!(coarse(debug(&store.pending)), coarse(commands(&c["sent"])), "{at}");
            }
            other => panic!("{at}: {other}"),
        }
    }
    let kinds: Vec<_> = seen.keys().map(String::as_str).collect();
    assert_eq!(kinds, ["camera", "drag", "fire", "mesh", "relative", "sums", "tool", "town", "walk"]);
}
