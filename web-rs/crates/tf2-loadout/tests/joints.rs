//! Bones that are worn and bones that swing, against the TypeScript and three.js (`compare/joints.ts`).

mod common;

use common::{compare, near, read};
use serde_json::{Value, json};
use tf2_loadout::jiggle::{Found, JiggleSpec, setup};
use tf2_loadout::math::{Mat4, Quat, V3, quat};
use tf2_loadout::skeleton::{Joint, merge};

fn numbers<const N: usize>(of: &Value) -> [f64; N] {
    let all: Vec<f64> = serde_json::from_value(of.clone()).unwrap();
    all.try_into().unwrap()
}

fn merging(ask: &Value) -> Value {
    let joints = |name: &str| -> Vec<Joint> {
        let all = ask[name].as_array().unwrap().iter();
        all.map(|of| Joint { name: of["name"].as_str().unwrap(), parent: of["parent"].as_u64().map(|at| at as usize) })
            .collect()
    };
    json!(merge(&joints("own"), &joints("body")).map(|out| json!({ "joints": out.joints, "moved": out.moved })))
}

fn swinging(ask: &Value) -> Value {
    let names: Vec<&str> = ask["bones"].as_array().unwrap().iter().map(|name| name.as_str().unwrap()).collect();
    let parents: Vec<Option<usize>> = serde_json::from_value(ask["parents"].clone()).unwrap();
    let local: Vec<(V3, Quat, V3)> = ask["local"]
        .as_array()
        .unwrap()
        .iter()
        .map(|of| {
            let [x, y, z, w] = numbers(&of[1]);
            (numbers(&of[0]).into(), quat(x, y, z, w), numbers(&of[2]).into())
        })
        .collect();
    let specs: Vec<JiggleSpec> = read(&ask["specs"]);
    let depth = |mut at: usize| {
        let mut depth = 1;
        while let Some(parent) = parents[at] {
            (at, depth) = (parent, depth + 1);
        }
        depth
    };
    let mut swinging = setup(&specs, |name| {
        let at = names.iter().position(|had| *had == name)?;
        Some(Found { bone: at, depth: depth(at), rest: local[at].1 })
    });
    let mut turns: Vec<Quat> = local.iter().map(|(_, turn, _)| *turn).collect();
    let mut out = vec![json!(swinging.iter().map(|bone| bone.bone).collect::<Vec<_>>())];
    for frame in ask["frames"].as_array().unwrap() {
        let root = Mat4(numbers(&frame[0]));
        let dt = frame[1].as_f64().unwrap();
        for bone in &mut swinging {
            if frame[2] == true {
                turns[bone.bone] = bone.reset();
            }
        }
        for bone in &mut swinging {
            let mut above = Vec::new();
            let mut next = parents[bone.bone];
            while let Some(at) = next {
                above.push(at);
                next = parents[at];
            }
            let parent =
                above.iter().rev().fold(root, |world, at| world * Mat4::place(local[*at].0, turns[*at], local[*at].2));
            let (at, _, scale) = local[bone.bone];
            turns[bone.bone] = bone.step(dt, &parent, at, scale);
        }
        out.push(swinging.iter().map(|bone| turns[bone.bone].array().map(near)).map(|turn| json!(turn)).collect());
    }
    json!(out)
}

#[test]
fn as_the_typescript() {
    compare("joints", |ask| if ask["own"].is_null() { swinging(ask) } else { merging(ask) });
}
