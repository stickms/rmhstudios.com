//! `traces/game.ts`'s made-up game files.

use super::{list, num, nums, text, vec_of};
use serde_json::Value;
use source_sp::assets::{SpAssets, SpMaterialInfo, SpModelInfo, SpModelPhysics};
use source_sp::constants::SpGame;
use source_sp::formats::mdl_sequences::{MdlEvent, MdlSequence};
use source_sp::formats::scene_image::{VcdEvent, VcdScene};
use source_sp::physics::surface_props::SurfacePropsTable;
use std::collections::HashMap;
use std::sync::Arc;

pub struct FakeAssets {
    game: SpGame,
    surfaces: SurfacePropsTable,
    models: HashMap<String, Arc<SpModelInfo>>,
    materials: HashMap<String, SpMaterialInfo>,
    scenes: HashMap<String, Arc<VcdScene>>,
    captions: HashMap<String, String>,
}

fn string(v: &Value) -> String {
    text(v).to_owned()
}

fn is(v: &Value) -> bool {
    v.as_bool().unwrap_or(false)
}

fn sequence(s: &Value) -> MdlSequence {
    let event = |e: &Value| MdlEvent {
        cycle: num(&e["cycle"]),
        event: num(&e["event"]) as i32,
        name: string(&e["name"]),
        options: string(&e["options"]),
    };
    MdlSequence {
        name: string(&s["name"]),
        activity: string(&s["activity"]),
        flags: num(&s["flags"]) as i32,
        looping: is(&s["looping"]),
        fps: num(&s["fps"]),
        frames: num(&s["frames"]) as i32,
        duration: num(&s["duration"]),
        events: list(&s["events"]).iter().map(event).collect(),
        ground_speed: num(&s["groundSpeed"]),
    }
}

fn model(path: &str, m: &Value) -> SpModelInfo {
    let p = &m["physics"];
    SpModelInfo {
        path: path.into(),
        mins: vec_of(&m["mins"]),
        maxs: vec_of(&m["maxs"]),
        surface_prop: string(&m["surfaceProp"]),
        sequences: list(&m["sequences"]).iter().map(sequence).collect(),
        attachments: list(&m["attachments"]).iter().map(string).collect(),
        key_values: string(&m["keyValues"]),
        physics: (!p.is_null()).then(|| SpModelPhysics {
            hulls: list(&p["hulls"]).iter().map(|h| nums(h).iter().map(|&v| v as f32).collect()).collect(),
            mass: num(&p["mass"]),
            damping: num(&p["damping"]),
            rot_damping: num(&p["rotDamping"]),
            inertia: num(&p["inertia"]),
            surface_prop: string(&p["surfaceProp"]),
            mass_center: vec_of(&p["massCenter"]),
        }),
    }
}

fn scene(s: &Value) -> VcdScene {
    let event = |e: &Value| VcdEvent {
        kind: num(&e["type"]) as i32,
        name: string(&e["name"]),
        start: num(&e["start"]),
        end: num(&e["end"]),
        param1: string(&e["param1"]),
        param2: string(&e["param2"]),
        param3: string(&e["param3"]),
        actor: string(&e["actor"]),
        channel: string(&e["channel"]),
        cc_token: string(&e["ccToken"]),
        cc_type: num(&e["ccType"]) as i32,
        loop_count: num(&e["loopCount"]) as i32,
        active: is(&e["active"]),
        resume_condition: is(&e["resumeCondition"]),
    };
    VcdScene {
        events: list(&s["events"]).iter().map(event).collect(),
        actors: list(&s["actors"]).iter().map(string).collect(),
        duration: num(&s["duration"]),
    }
}

impl FakeAssets {
    pub fn new(game: SpGame, files: &Value) -> Self {
        let mut surfaces = SurfacePropsTable::default();
        surfaces.add_file(text(&files["surfaces"]));
        let all = |k: &str| files[k].as_object().unwrap().clone();
        FakeAssets {
            game,
            surfaces,
            models: all("models").iter().map(|(k, m)| (k.clone(), Arc::new(model(k, m)))).collect(),
            materials: all("materials")
                .iter()
                .map(|(k, m)| {
                    let info = SpMaterialInfo {
                        surface_prop: string(&m["surfaceProp"]),
                        noportal: is(&m["noportal"]),
                        ..SpMaterialInfo::default()
                    };
                    (k.clone(), info)
                })
                .collect(),
            scenes: all("scenes").iter().map(|(k, s)| (k.clone(), Arc::new(scene(s)))).collect(),
            captions: all("captions").iter().map(|(k, c)| (k.clone(), string(c))).collect(),
        }
    }
}

impl SpAssets for FakeAssets {
    fn game(&self) -> SpGame {
        self.game
    }
    fn surface_props(&self) -> &SurfacePropsTable {
        &self.surfaces
    }
    fn model(&self, path: &str) -> Option<Arc<SpModelInfo>> {
        let key = path.replace('\\', "/").to_lowercase();
        if key.contains("missing") || key.is_empty() {
            return None;
        }
        self.models.get(&key).or_else(|| self.models.get("models/actor.mdl")).cloned()
    }
    fn material(&self, name: &str) -> SpMaterialInfo {
        self.materials.get(&name.to_lowercase()).cloned().unwrap_or_default()
    }
    fn scene(&self, path: &str) -> Option<Arc<VcdScene>> {
        self.scenes.get(path).cloned()
    }
    fn caption(&self, token: &str) -> Option<String> {
        self.captions.get(token).cloned()
    }
}
