//! The mixer against what lib/tf2-game/audio did (scripts/web-rs/audio-fixtures.ts).

mod audio_support;

use audio_support::Fake;
use serde_json::Value;
use source_client::audio::SoundGroup;
use source_client::audio::attenuation::*;
use source_client::audio::captions::{parse_captions_txt, reduce_caption};
use source_client::audio::crc32::crc32;
use source_client::audio::engine::{AudioEmit, AudioEngine, AudioOptions, Foot, SceneActor};
use source_client::audio::index::{parse_captions_json, parse_index, parse_scenes_json, parse_soundscapes_json};
use source_client::audio::scene_image::scene_crc;
use source_client::audio::soundscapes::{SoundscapeEntity, normalize_sound_path, parse_soundscapes, soundscape_wave};
use source_sim::Vec3;

fn fixtures() -> Value {
    serde_json::from_str(include_str!("data/audio_fixtures.json")).expect("fixtures")
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or_else(|| panic!("not a number: {v}"))
}

fn list(v: &Value) -> &[Value] {
    v.as_array().expect("an array")
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a string")
}

/// Equal but for the last places, where libm and V8 differ.
#[track_caller]
fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{what}: {a} is not {b}");
}

fn point(v: &Value) -> Option<Vec3> {
    v.is_object().then(|| Vec3::new(num(&v["x"]), num(&v["y"]), num(&v["z"])))
}

#[test]
fn attenuation() {
    let finite = |n: f64| if n.is_finite() { n } else { -1.0 };
    let f = fixtures();
    for row in list(&f["attenuation"]) {
        let level = num(&row["level"]);
        close(sndlvl_to_attn(level), num(&row["attn"]), "attn");
        close(attn_to_sndlvl(sndlvl_to_attn(level)), num(&row["back"]), "back");
        close(finite(full_volume_radius(level)), num(&row["full"]), "full");
        close(finite(audible_radius(level)), num(&row["audible"]), "audible");
        close(finite(profile_audible_radius(CSGO_FALLOFF, level)), num(&row["csgoAudible"]), "csgo audible");
        for g in list(&row["gains"]) {
            let d = num(&g[0]);
            close(distance_gain(level, d), num(&g[1]), "gain");
            close(profile_distance_gain(CSGO_FALLOFF, level, d), num(&g[2]), "csgo gain");
        }
    }
    for r in list(&f["radii"]) {
        assert_eq!(soundlevel_for_radius(num(&r[0]), false), num(&r[1]), "radius {}", r[0]);
    }
}

#[test]
fn names_keys_and_captions() {
    let f = fixtures();
    for c in list(&f["crcs"]) {
        assert_eq!(f64::from(crc32(text(&c[0]))), num(&c[1]), "crc {}", c[0]);
    }
    for c in list(&f["sceneCrcs"]) {
        assert_eq!(f64::from(scene_crc(text(&c[0]))), num(&c[1]), "scene {}", c[0]);
    }
    for p in list(&f["paths"]) {
        assert_eq!(normalize_sound_path(text(&p[0])), text(&p[1]));
        assert_eq!(soundscape_wave(text(&p[0])), text(&p[2]));
    }
    for c in list(&f["captions"]) {
        let (got, want) = (reduce_caption(text(&c[0])), &c[1]);
        assert_eq!(got.text, text(&want["text"]), "{}", c[0]);
        assert_eq!(got.color.as_deref(), want["color"].as_str(), "{}", c[0]);
        assert_eq!(got.sfx, want["sfx"].as_bool().unwrap_or(false), "{}", c[0]);
        assert_eq!(got.len, want["len"].as_f64(), "{}", c[0]);
        assert_eq!(got.delay, want["delay"].as_f64(), "{}", c[0]);
        assert_eq!(got.norepeat, want["norepeat"].as_f64(), "{}", c[0]);
    }
}

#[test]
fn the_text_files() {
    let f = fixtures();
    let mut got = parse_soundscapes(text(&f["scapesText"]));
    let names: Vec<&str> = got.iter().map(|(n, _)| n.as_str()).collect();
    let wanted: Vec<&str> = list(&f["soundscapes"]).iter().map(|s| text(&s[0])).collect();
    assert_eq!(names, wanted);
    got.sort_by(|a, b| a.0.cmp(&b.0));
    // Both sorted: whether a JSON object keeps its order is a feature another crate of the workspace may turn on.
    let mut json = parse_soundscapes_json(&f["soundscapesJson"].to_string()).expect("json");
    json.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(got, json);
    for file in list(&f["captionsTxt"]) {
        let bytes: Vec<u8> = list(&file["bytes"]).iter().map(|b| num(b) as u8).collect();
        let got = parse_captions_txt(&bytes);
        let wanted = list(&file["tokens"]);
        assert_eq!(got.len(), wanted.len(), "{got:?}");
        for t in wanted {
            assert_eq!(got.get(text(&t[0])).map(String::as_str), Some(text(&t[1])));
        }
    }
}

fn emit_of(v: &Value) -> AudioEmit {
    AudioEmit {
        entity: v["entity"].as_i64().unwrap_or(0) as i32,
        pos: point(&v["pos"]),
        volume: v["volume"].as_f64(),
        pitch: v["pitch"].as_f64(),
        channel: v["channel"].as_i64().map(|c| c as i32),
        soundlevel: v["soundlevel"].as_f64(),
        stop: v["stop"].as_bool().unwrap_or(false),
        ..AudioEmit::new(text(&v["name"]))
    }
}

fn envs_of(v: &Value) -> Vec<SoundscapeEntity> {
    list(v)
        .iter()
        .map(|e| SoundscapeEntity {
            id: num(&e["id"]) as i32,
            soundscape: text(&e["soundscape"]).to_owned(),
            origin: point(&e["origin"]).expect("an origin"),
            radius: num(&e["radius"]),
            disabled: false,
            positions: list(&e["positions"]).iter().map(point).collect(),
        })
        .collect()
}

fn group_name(g: SoundGroup) -> &'static str {
    match g {
        SoundGroup::Sfx => "sfx",
        SoundGroup::Voice => "voice",
        SoundGroup::Music => "music",
        SoundGroup::Ui => "ui",
    }
}

#[test]
fn the_mixer_does_what_the_typescript_one_did() {
    let f = fixtures();
    let envs = envs_of(&f["envs"]);
    for run in list(&f["runs"]) {
        let game = text(&run["game"]).to_owned();
        let mut x = num(&run["seed"]) as u64;
        let mut options = AudioOptions::new(&game, move || {
            x = x * 48271 % 2_147_483_647;
            x as f64 / 2_147_483_647.0
        });
        options.max_voices = Some(7);
        let mut audio = AudioEngine::new(Fake::new(), options);
        let positions = std::rc::Rc::new(std::cell::RefCell::new(std::collections::HashMap::new()));
        let at = positions.clone();
        audio.set_entity_position(move |id| at.borrow().get(&id).copied());
        audio.set_occlusion(|_, to| to.x > 500.0);
        audio.set_index(parse_index(&f["index"].to_string()).expect("index"));
        audio.set_captions(parse_captions_json(&f["captionsJson"].to_string()).expect("captions"));
        audio.set_scenes(parse_scenes_json(&f["scenesJson"].to_string()).expect("scenes"));
        audio.set_soundscapes(parse_soundscapes_json(&f["soundscapesJson"].to_string()).expect("soundscapes"));
        audio.want_captions(true);
        audio.set_listener(Vec3::ZERO, Vec3::ZERO);
        audio.set_local_entity(Some(1));

        for (step, op) in list(&run["ops"]).iter().enumerate() {
            let name = text(&op["op"]);
            let here = format!("{game} step {step} ({name} {})", op["ev"]);
            match name {
                "emit" => {
                    let played = audio.emit(emit_of(&op["ev"])).is_some();
                    assert_eq!(played, op["played"].as_bool().expect("played"), "{here}");
                }
                "update" => {
                    audio.backend.time = num(&op["time"]);
                    audio.update();
                }
                "move" => {
                    let id = num(&op["id"]) as i32;
                    match point(&op["pos"]) {
                        Some(p) => positions.borrow_mut().insert(id, p),
                        None => positions.borrow_mut().remove(&id),
                    };
                }
                "listener" => {
                    audio.set_listener(point(&op["pos"]).expect("pos"), point(&op["angles"]).expect("angles"))
                }
                "finish" => {
                    let id = *audio
                        .backend
                        .voices
                        .iter()
                        .filter(|(_, v)| !v.1.looped)
                        .nth(num(&op["which"]) as usize)
                        .unwrap_or_else(|| panic!("{here}: nothing to finish"))
                        .0;
                    audio.backend.finished.push(id);
                    audio.reap();
                }
                "footstep" => {
                    let foot = if op["foot"] == "left" { Foot::Left } else { Foot::Right };
                    let entity = num(&op["entity"]) as i32;
                    audio.footstep(text(&op["surface"]), foot, entity, point(&op["pos"]), None);
                }
                "scene" => {
                    audio.play_scene("Scenes\\A.vcd", |actor| {
                        (actor == "one").then_some(SceneActor { entity: 2, pos: Some(Vec3::new(100.0, 0.0, 0.0)) })
                    });
                }
                "soundscape" => {
                    let time = audio.backend.time;
                    audio.update_soundscape(&envs, &mut |from, _| from.x != 800.0 || time % 3.0 < 2.0);
                }
                "stopAll" => audio.stop_all(),
                other => panic!("unknown op {other}"),
            }

            let want = list(&op["voices"]);
            let got: Vec<_> = audio.backend.voices.values().collect();
            assert_eq!(got.len(), want.len(), "{here}: voices {got:?} are not {want:?}");
            for ((file, v), w) in got.into_iter().zip(want) {
                assert_eq!(&file[..1], text(&w[0]), "{here}: file");
                close(v.gain, num(&w[1]), &format!("{here}: gain"));
                close(v.rate, num(&w[2]), &format!("{here}: rate"));
                assert_eq!(v.looped, w[3].as_bool().expect("loop"), "{here}: loop");
                if let Some((start, end)) = v.loop_region {
                    close(start, num(&w[4]), &format!("{here}: loop start"));
                    close(end.unwrap_or(1.0), num(&w[5]), &format!("{here}: loop end"));
                }
                assert_eq!(v.position.is_some(), !w[7].is_null(), "{here}: spatial");
                if let Some(p) = v.position {
                    close(v.lowpass, num(&w[6]), &format!("{here}: low-pass"));
                    for (axis, value) in [p.x, p.y, p.z].into_iter().enumerate() {
                        close(value, num(&w[7][axis]), &format!("{here}: position"));
                    }
                }
                assert_eq!(group_name(v.group), text(&w[8]), "{here}: group");
            }
            let stats = audio.stats();
            assert_eq!(stats.playing as f64, num(&op["stats"][0]), "{here}: playing");
            assert_eq!(stats.missing as f64, num(&op["stats"][1]), "{here}: missing");
            close(audio.backend.ducked, num(&op["duck"]), &format!("{here}: duck"));
            let captions = audio.drain_captions();
            let wanted = list(&op["captions"]);
            assert_eq!(captions.len(), wanted.len(), "{here}: captions {captions:?}");
            for (c, w) in captions.iter().zip(wanted) {
                assert_eq!((c.token.as_str(), c.text.as_str()), (text(&w["token"]), text(&w["text"])), "{here}");
                assert_eq!((c.color.as_deref(), c.sfx), (w["color"].as_str(), w["sfx"] == true), "{here}");
                close(c.duration, num(&w["duration"]), &format!("{here}: duration"));
                close(c.delay, num(&w["delay"]), &format!("{here}: delay"));
            }
        }
    }
}
