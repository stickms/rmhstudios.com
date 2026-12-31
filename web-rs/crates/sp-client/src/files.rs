//! What the world reads of the game besides the map (`client/sp-assets.ts`), from the published files: of each model
//! that the map's entities name, the JSON of its GLB (hulls, sequences with their events, attachments, mass); its
//! solid pieces from the map's own table; scenes and captions from the sounds' lists. All of it is read before the
//! world is made, for the world does not wait.
//!
//! The manifest has no `$surfaceprop`, so every surface sounds like the default one, and Portal refuses its portals
//! by the names of materials.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use serde_json::Value;
use source_formats::bsp::BspFile;
use source_formats::math::{Vec3, vec3};
use source_play::files::Fetch;
use source_play::package::Package;
use source_sp::assets::{SpAssets, SpMaterialInfo, SpModelInfo, SpModelPhysics, normalize_model_path};
use source_sp::constants::SpGame;
use source_sp::formats::mdl_sequences::{MdlEvent, MdlSequence};
use source_sp::formats::scene_image::{VcdEvent, VcdScene, vcd_event};
use source_sp::physics::surface_props::SurfacePropsTable;

const INDEX: &str = "mdl/index.json";
const SCENES: &str = "snd/scenes.json";
const CAPTIONS: &str = "snd/captions.json";

/// The JSON chunk of a GLB.
pub fn glb_json(bytes: &[u8]) -> Option<Value> {
    let word = |at: usize| Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?));
    if word(0)? != 0x4654_6c67 || word(16)? != 0x4e4f_534a {
        return None;
    }
    let end = 20usize.checked_add(word(12)? as usize)?;
    serde_json::from_slice(bytes.get(20..end)?).ok()
}

/// What the converter wrote beside the scene.
fn extras(bytes: &[u8]) -> Option<Value> {
    let mut json = glb_json(bytes)?;
    let at = json["scene"].as_u64().unwrap_or(0) as usize;
    Some(json.get_mut("scenes")?.get_mut(at)?.get_mut("extras")?.take())
}

fn text(of: &Value) -> String {
    of.as_str().unwrap_or_default().to_owned()
}

fn above_zero(of: &Value) -> Option<f64> {
    of.as_f64().filter(|n| *n > 0.0)
}

fn corner(of: &Value) -> Option<Vec3> {
    let of = of.as_array()?;
    let one = |at: usize| of.get(at).and_then(Value::as_f64).unwrap_or(0.0);
    Some(vec3(one(0), one(1), one(2)))
}

pub fn sequence(of: &Value) -> MdlSequence {
    let fps = above_zero(&of["fps"]).unwrap_or(30.0);
    let frames = above_zero(&of["frames"]).unwrap_or(1.0);
    let looping = of["looping"].as_bool().unwrap_or(false);
    let event = |e: &Value| MdlEvent {
        cycle: e["cycle"]
            .as_f64()
            .or_else(|| e["frame"].as_f64().filter(|_| frames > 1.0).map(|frame| frame / (frames - 1.0)))
            .unwrap_or(0.0),
        event: e["event"].as_f64().unwrap_or(0.0) as i32,
        name: text(&e["name"]),
        options: text(&e["options"]),
    };
    MdlSequence {
        name: text(&of["name"]),
        activity: text(&of["activity"]),
        flags: of["flags"].as_f64().map_or(i32::from(looping), |n| n as i32),
        looping,
        fps,
        frames: frames as i32,
        duration: ((frames - 1.0) / fps).max(0.015),
        events: of["events"].as_array().into_iter().flatten().map(event).collect(),
        ground_speed: 0.0,
    }
}

fn bounds(hulls: &[Vec<f32>]) -> Option<(Vec3, Vec3)> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for corner in hulls.iter().flat_map(|piece| piece.as_chunks::<3>().0) {
        for k in 0..3 {
            lo[k] = lo[k].min(f64::from(corner[k]));
            hi[k] = hi[k].max(f64::from(corner[k]));
        }
    }
    lo[0].is_finite().then(|| (vec3(lo[0], lo[1], lo[2]), vec3(hi[0], hi[1], hi[2])))
}

/// Every model that the map's entities name.
pub fn entity_models(bsp: &BspFile) -> BTreeSet<String> {
    let named = bsp.entities.iter().filter_map(|entity| entity.get("model"));
    named.filter(|model| model.to_ascii_lowercase().ends_with(".mdl")).map(normalize_model_path).collect()
}

/// The files on their way.
pub struct FilesLoad {
    game: SpGame,
    models: BTreeSet<String>,
    hulls: HashMap<String, Vec<Vec<f32>>>,
    materials: HashMap<String, SpMaterialInfo>,
    /// Of each model, its own GLB and that of its animations.
    glbs: HashMap<String, [Option<String>; 2]>,
    extras: HashMap<String, Option<Value>>,
    scenes: Option<Value>,
    captions: Option<Value>,
    waits: BTreeSet<String>,
}

impl FilesLoad {
    pub fn start(game: SpGame, package: &Package, fetch: &mut dyn Fetch) -> Self {
        let hulls = package.hulls_by_model();
        let materials = package.manifest.materials.iter().map(|(name, of)| {
            let refused = game == SpGame::Portal && (refuses_portals(name) || of.nodraw);
            let info =
                SpMaterialInfo { surface_prop: String::new(), noportal: refused, nodraw: of.nodraw, sky: of.sky };
            (name.clone(), info)
        });
        let mut it = Self {
            game,
            models: entity_models(&package.bsp),
            hulls: hulls.into_iter().map(|(model, hulls)| (normalize_model_path(&model), hulls.clone())).collect(),
            materials: materials.collect(),
            glbs: HashMap::new(),
            extras: HashMap::new(),
            scenes: None,
            captions: None,
            waits: BTreeSet::new(),
        };
        for path in [INDEX, SCENES, CAPTIONS] {
            it.ask(path.to_owned(), fetch);
        }
        it
    }

    fn ask(&mut self, path: String, fetch: &mut dyn Fetch) {
        if self.waits.insert(path.clone()) {
            fetch.fetch(&path);
        }
    }

    /// Models read, and all there are.
    pub fn models(&self) -> (usize, usize) {
        let here = |files: &[Option<String>; 2]| files.iter().flatten().all(|file| self.extras.contains_key(file));
        let there = if self.waits.contains(INDEX) { 0 } else { self.glbs.values().filter(|files| here(files)).count() };
        (there, self.models.len())
    }

    pub fn arrived(&mut self, path: &str, bytes: Option<&[u8]>, fetch: &mut dyn Fetch) {
        if !self.waits.remove(path) {
            return;
        }
        let json = || bytes.and_then(|bytes| serde_json::from_slice::<Value>(bytes).ok());
        match path {
            SCENES => self.scenes = json(),
            CAPTIONS => self.captions = json(),
            INDEX => {
                let index = json().unwrap_or_default();
                for model in self.models.clone() {
                    let file = |name: &str| {
                        let file = index.get(&model)?.get(name)?.as_str()?;
                        Some(if file.starts_with("mdl/") { file.to_owned() } else { ["mdl/", file].concat() })
                    };
                    let files = [file("glb"), file("anims")];
                    for file in files.iter().flatten() {
                        self.ask(file.clone(), fetch);
                    }
                    self.glbs.insert(model, files);
                }
            }
            glb => _ = self.extras.insert(glb.to_owned(), bytes.and_then(extras)),
        }
    }

    pub fn is_done(&self) -> bool {
        self.waits.is_empty()
    }

    pub fn finish(self) -> Files {
        let mut models: HashMap<String, Arc<SpModelInfo>> = HashMap::new();
        let nothing = Value::Null;
        for path in &self.models {
            let of = |which: usize| {
                let file = self.glbs.get(path)?[which].as_ref()?;
                self.extras.get(file)?.as_ref()
            };
            let (own, pack) = (of(0).unwrap_or(&nothing), of(1).unwrap_or(&nothing));
            let hulls = self.hulls.get(path).cloned().unwrap_or_default();
            let box_ = bounds(&hulls);
            let source = &own["source"];
            let surface_prop = text(&own["surfaceprop"]);
            let sequences = [own, pack].into_iter().flat_map(|of| of["sequences"].as_array().into_iter().flatten());
            let physics = (!hulls.is_empty()).then(|| SpModelPhysics {
                mass: above_zero(&own["mass"]).unwrap_or(20.0),
                mass_center: box_.map_or(Vec3::ZERO, |(lo, hi)| (lo + hi) * 0.5),
                surface_prop: surface_prop.clone(),
                ..still(hulls)
            });
            let info = SpModelInfo {
                path: path.clone(),
                mins: corner(&source["hullMin"]).or(box_.map(|b| b.0)).unwrap_or(vec3(-8.0, -8.0, 0.0)),
                maxs: corner(&source["hullMax"]).or(box_.map(|b| b.1)).unwrap_or(vec3(8.0, 8.0, 16.0)),
                surface_prop,
                sequences: sequences.map(sequence).collect(),
                attachments: own["attachments"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .map(|one| text(&one["name"]))
                    .collect(),
                physics,
                key_values: text(&own["keyvalues"]),
            };
            models.insert(path.clone(), Arc::new(info));
        }
        // Props that only have a shape.
        for (path, hulls) in self.hulls {
            let Some((mins, maxs)) = bounds(&hulls).filter(|_| !models.contains_key(&path)) else { continue };
            let physics = Some(still(hulls));
            let info = SpModelInfo { path: path.clone(), mins, maxs, physics, ..SpModelInfo::default() };
            models.insert(path, Arc::new(info));
        }
        let scenes = self.scenes.as_ref().and_then(|all| all["scenes"].as_object());
        let captions = self.captions.as_ref().and_then(|all| all["captions"].as_object());
        let said = |(token, of): (&String, &Value)| Some((token.clone(), of["text"].as_str()?.to_owned()));
        Files {
            game: self.game,
            surfaces: SurfacePropsTable::default(),
            models,
            materials: self.materials,
            scenes: scenes.into_iter().flatten().map(|(path, of)| (path.clone(), Arc::new(scene(of)))).collect(),
            captions: captions.into_iter().flatten().filter_map(said).collect(),
        }
    }
}

fn still(hulls: Vec<Vec<f32>>) -> SpModelPhysics {
    SpModelPhysics { hulls, mass: 20.0, inertia: 1.0, ..SpModelPhysics::default() }
}

fn scene(of: &Value) -> VcdScene {
    let number = |of: &Value| of.as_f64().unwrap_or(0.0);
    let mut actors: Vec<String> = Vec::new();
    let mut events = Vec::new();
    for one in of["speak"].as_array().into_iter().flatten() {
        let (actor, sound) = (text(&one["actor"]), text(&one["sound"]));
        if !actors.contains(&actor) {
            actors.push(actor.clone());
        }
        events.push(VcdEvent {
            kind: vcd_event::SPEAK,
            name: sound.clone(),
            start: number(&one["start"]),
            end: number(&one["end"]),
            param1: sound,
            actor,
            channel: "audio".into(),
            cc_token: text(&one["cc"]),
            cc_type: number(&one["ccType"]) as i32,
            active: true,
            ..VcdEvent::default()
        });
    }
    VcdScene { events, actors, duration: number(&of["duration"]) }
}

/// Materials that Portal's walls of metal, glass and the like are made of.
fn refuses_portals(name: &str) -> bool {
    let names = ["metal", "glass", "grate", "grating", "tools/", "black_", "elevator", "fizzler", "observation"];
    names.iter().any(|part| name.contains(part))
}

pub struct Files {
    game: SpGame,
    surfaces: SurfacePropsTable,
    models: HashMap<String, Arc<SpModelInfo>>,
    materials: HashMap<String, SpMaterialInfo>,
    scenes: HashMap<String, Arc<VcdScene>>,
    captions: HashMap<String, String>,
}

impl SpAssets for Files {
    fn game(&self) -> SpGame {
        self.game
    }
    fn surface_props(&self) -> &SurfacePropsTable {
        &self.surfaces
    }
    fn model(&self, path: &str) -> Option<Arc<SpModelInfo>> {
        self.models.get(&normalize_model_path(path)).cloned()
    }
    fn material(&self, name: &str) -> SpMaterialInfo {
        let key = name.to_lowercase().replace('\\', "/");
        let key = key.strip_prefix("materials/").unwrap_or(&key);
        let key = key.strip_suffix(".vmt").unwrap_or(key);
        self.materials.get(key).cloned().unwrap_or_else(|| SpMaterialInfo {
            noportal: self.game == SpGame::Portal && refuses_portals(key),
            ..SpMaterialInfo::default()
        })
    }
    fn scene(&self, path: &str) -> Option<Arc<VcdScene>> {
        self.scenes.get(&path.to_lowercase().replace('\\', "/")).cloned()
    }
    fn caption(&self, token: &str) -> Option<String> {
        self.captions.get(&token.to_lowercase()).or_else(|| self.captions.get(token)).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_json_of_a_glb_is_read_and_a_cut_one_is_not() {
        let json = br#"{"scene":0,"scenes":[{"extras":{"mass":5}}]} "#;
        let mut glb: Vec<u8> =
            [0x4654_6c67, 2, 0, json.len() as u32, 0x4e4f_534a].iter().flat_map(|n: &u32| n.to_le_bytes()).collect();
        glb.extend(json);
        assert_eq!(extras(&glb), Some(json!({"mass": 5})));
        assert_eq!(extras(&glb[..glb.len() - 1]), None);
        assert_eq!(extras(b"glTF"), None);
    }

    #[test]
    fn a_sequence_lasts_from_its_first_frame_to_its_last() {
        let it = sequence(&json!({"name": "open", "fps": 10, "frames": 21, "looping": true, "events": [{"frame": 5}]}));
        assert_eq!((it.duration, it.flags, it.events[0].cycle), (2.0, 1, 0.25));
        assert_eq!(sequence(&json!({"name": "idle"})).duration, 0.015);
    }
}
