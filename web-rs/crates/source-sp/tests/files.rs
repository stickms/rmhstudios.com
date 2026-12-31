//! What the simulation reads, against `traces/files.ts`: game files made up there, whole and with bytes changed;
//! saves; and numbers as text.

mod support;

use serde_json::{Value, json};
use source_formats::fs::AssetSource;
use source_formats::math::Vec3;
use source_sp::assets::{FsAssets, SpAssets, SpModelInfo, normalize_model_path, prop_data_health};
use source_sp::constants::SpGame;
use source_sp::entities::base::is_known_class;
use source_sp::formats::captions::strip_caption_tags;
use source_sp::formats::scene_image::VcdScene;
use source_sp::math::{js_number_to_string, js_to_fixed};
use source_sp::physics::surface_props::SurfaceData;
use source_sp::save::{SaveStorage, SpSave};
use std::collections::HashMap;
use std::sync::Arc;
use support::state::{canonical, hash_text};
use support::*;

struct Files(HashMap<String, Arc<[u8]>>);

impl AssetSource for Files {
    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        self.0.get(path).cloned()
    }
}

fn base64(s: &str) -> Vec<u8> {
    let six = |c: u8| match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };
    let mut out = Vec::new();
    for four in s.trim_end_matches('=').as_bytes().chunks(4) {
        let n = four.iter().fold(0u32, |n, &c| n << 6 | u32::from(six(c))) << (6 * (4 - four.len()));
        out.extend_from_slice(&n.to_be_bytes()[1..four.len()]);
    }
    out
}

fn point(v: Vec3) -> Value {
    json!({ "x": v.x, "y": v.y, "z": v.z })
}

fn model(i: &SpModelInfo) -> Value {
    let sequence = |s: &source_sp::formats::mdl_sequences::MdlSequence| {
        let events = s.events.iter();
        json!({
            "name": s.name, "activity": s.activity, "flags": s.flags, "looping": s.looping, "fps": s.fps,
            "frames": s.frames, "duration": s.duration, "groundSpeed": s.ground_speed,
            "events": events.map(|e| json!({ "cycle": e.cycle, "event": e.event, "name": e.name, "options": e.options }))
                .collect::<Vec<_>>(),
        })
    };
    json!({
        "path": i.path, "mins": point(i.mins), "maxs": point(i.maxs), "surfaceProp": i.surface_prop,
        "sequences": i.sequences.iter().map(sequence).collect::<Vec<_>>(), "attachments": i.attachments,
        "keyValues": i.key_values,
        "physics": i.physics.as_ref().map(|p| json!({
            "hulls": p.hulls, "mass": p.mass, "damping": p.damping, "rotDamping": p.rot_damping,
            "inertia": p.inertia, "surfaceProp": p.surface_prop, "massCenter": point(p.mass_center),
        })),
    })
}

fn surface(s: &SurfaceData) -> Value {
    json!({
        "name": &*s.name, "friction": s.movement.friction, "jumpFactor": s.movement.jump_factor,
        "maxSpeedFactor": s.movement.max_speed_factor, "elasticity": s.elasticity, "density": s.density,
        "thickness": s.thickness, "dampening": s.dampening, "stepLeft": s.step_left, "stepRight": s.step_right,
        "impactHard": s.impact_hard, "impactSoft": s.impact_soft, "scrapeRough": s.scrape_rough,
        "scrapeSmooth": s.scrape_smooth, "bulletImpact": s.bullet_impact, "breakSound": s.break_sound,
        "gameMaterial": s.game_material, "climbable": s.climbable,
    })
}

fn scene(s: &VcdScene) -> Value {
    let events = s.events.iter().map(|e| {
        json!({
            "type": e.kind, "name": e.name, "start": e.start, "end": e.end, "param1": e.param1, "param2": e.param2,
            "param3": e.param3, "actor": e.actor, "channel": e.channel, "ccToken": e.cc_token, "ccType": e.cc_type,
            "loopCount": e.loop_count, "active": e.active, "resumeCondition": e.resume_condition,
        })
    });
    json!({ "events": events.collect::<Vec<_>>(), "actors": s.actors, "duration": s.duration })
}

fn dump(f: &Value, a: &FsAssets) -> String {
    let names = |k: &str| list(&f[k]).iter().map(text).collect::<Vec<_>>();
    let mut out = Vec::new();
    for m in names("models") {
        out.push(format!("{m} {}", canonical(&a.model(m).map_or(Value::Null, |i| model(&i)))));
    }
    for m in names("materials") {
        let i = a.material(m);
        let i = json!({ "surfaceProp": i.surface_prop, "noportal": i.noportal, "nodraw": i.nodraw, "sky": i.sky });
        out.push(format!("{m} {}", canonical(&i)));
    }
    for s in names("surfaces") {
        out.push(format!("{s} {}", canonical(&surface(&a.surface_props().get(s)))));
    }
    for s in names("scenes") {
        out.push(format!("{s} {}", canonical(&a.scene(s).map_or(Value::Null, |s| scene(&s)))));
    }
    for t in names("tokens") {
        out.push(format!("{t} {}", a.caption(t).unwrap_or_else(|| "null".into())));
    }
    out.join("\n")
}

fn captions(text: &str, kind: usize) -> Vec<u8> {
    let units = text.encode_utf16();
    match kind {
        0 => [0xff, 0xfe].into_iter().chain(units.flat_map(u16::to_le_bytes)).collect(),
        1 => [0xfe, 0xff].into_iter().chain(units.flat_map(u16::to_be_bytes)).collect(),
        _ => text.as_bytes().to_vec(),
    }
}

#[test]
fn game_files_read_as_the_typescript_reads_them() {
    let f = fixture("files");
    let whole: HashMap<String, Vec<u8>> =
        f["files"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), base64(text(v)))).collect();
    let mut wrong = Vec::new();
    let variants = list(&f["variants"]);
    for (i, v) in variants.iter().enumerate() {
        let mut files = whole.clone();
        for c in list(&v["changes"]) {
            let file = files.get_mut(text(&c[0])).unwrap();
            let at = num(&c[1]) as usize;
            match num(&c[2]) {
                -1.0 => file.truncate(at),
                b => file[at] = b as u8,
            }
        }
        let caption = captions(text(&f["captions"]), num(&v["caption"]) as usize);
        files.insert("resource/closecaption_english.txt".into(), caption);
        let files = Files(files.into_iter().map(|(k, b)| (k, b.into())).collect());
        let ours = dump(&f, &FsAssets::new(SpGame::Hl2, Arc::new(files), None));
        if f64::from(hash_text(&ours)) != num(&v["hash"]) {
            let theirs = f["texts"][i].as_str().unwrap_or("");
            let line = ours.lines().zip(theirs.lines()).find(|(a, b)| a != b);
            wrong.push(format!("variant {i} {}: {line:#?}", v["changes"]));
        }
    }
    println!("{} of {} sets of files equal", variants.len() - wrong.len(), variants.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[derive(Default)]
struct Store(HashMap<String, String>);

impl SaveStorage for Store {
    fn get_item(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_item(&mut self, key: &str, value: &str) -> bool {
        self.0.insert(key.into(), value.into());
        true
    }
    fn remove_item(&mut self, key: &str) {
        self.0.remove(key);
    }
}

/// What React saved reads here, and what is written here is what React writes. With `SP_WRITE_SAVES` naming a file,
/// the saves go there for `READ=<file> traces/run.sh files` to read back.
#[test]
fn saves_go_both_ways() {
    let f = fixture("files");
    let maps: Vec<&str> = list(&f["published"]).iter().map(text).collect();
    let mut lines = String::new();
    for s in list(&f["saves"]) {
        let raw: Value = serde_json::from_str(text(&s["raw"])).unwrap();
        let read = SpSave::parse(&raw, SpGame::Portal, &maps);
        let Some(theirs) = s["written"].as_str() else {
            assert_eq!(read, None, "{raw}");
            continue;
        };
        let read = read.unwrap_or_else(|| panic!("{raw} does not read"));
        let mut store = Store::default();
        assert!(read.write(Some(&mut store)));
        let ours = &store.0["rmh:sp-game:save:portal"];
        assert_eq!(serde_json::from_str::<Value>(ours).unwrap(), serde_json::from_str::<Value>(theirs).unwrap());
        assert_eq!(SpSave::load(SpGame::Portal, &maps, Some(&store)), Some(read));
        lines += ours;
        lines.push('\n');
        SpSave::clear(SpGame::Portal, Some(&mut store));
        assert_eq!(SpSave::load(SpGame::Portal, &maps, Some(&store)), None);
    }
    if let Ok(path) = std::env::var("SP_WRITE_SAVES") {
        std::fs::write(path, lines).unwrap();
    }
}

#[test]
fn text_and_names_are_the_typescripts() {
    let f = fixture("files");
    for n in list(&f["numbers"]) {
        let v = num(&n[0]);
        assert_eq!(js_number_to_string(v), text(&n[1]));
        assert_eq!(js_to_fixed(v, 6), text(&n[2]), "{v} to 6");
        assert_eq!(js_to_fixed(v, 1), text(&n[3]), "{v} to 1");
    }
    for s in list(&f["strips"]) {
        assert_eq!(strip_caption_tags(text(&s[0])), text(&s[1]));
    }
    for s in list(&f["healths"]) {
        assert_eq!(prop_data_health(text(&s[0])), num(&s[1]), "{}", s[0]);
    }
    for c in list(&f["classes"]) {
        assert!(is_known_class(text(c)), "{c}");
    }
    assert!(!is_known_class("info_nothing"));
    for p in list(&f["paths"]) {
        assert_eq!(normalize_model_path(text(&p[0])), text(&p[1]));
    }
}
