//! What the sound exporter writes beside the files (scripts/tf2-game/sounds.py): `snd/index.json` and, for HL2 and
//! Portal, `soundscapes.json`, `scenes.json` and `captions.json`. It writes keys sorted, so the order of a sorted map
//! is the order the TypeScript reads them in.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::captions::Caption;
use super::soundscapes::{
    Interval, LoopingRule, RandomPosition, RandomRule, SoundscapeDef, SoundscapeRule, Soundscapes, SubSoundscapeRule,
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundEntry {
    pub waves: Vec<String>,
    pub volume: Interval,
    pub pitch: Interval,
    pub soundlevel: f64,
    pub channel: i32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundIndex {
    pub entries: BTreeMap<String, SoundEntry>,
    /// `sound/<path>.wav|mp3` (lowercase, forward slashes) → `<sha>.mp3`.
    pub files: BTreeMap<String, String>,
    /// `<sha>.mp3` → loop region in seconds; no end loops to the end.
    pub loops: HashMap<String, (f64, Option<f64>)>,
}

/// A speak event of a choreographed scene.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneSpeakEvent {
    pub actor: String,
    /// Sound script entry played (on the actor, CHAN_VOICE).
    pub sound: String,
    /// Seconds from the scene's start.
    pub start: f64,
    pub end: f64,
    /// Caption token when it differs from `sound`.
    pub cc: Option<String>,
    /// 0 master (default), 1 slave (no caption), 2 disabled.
    pub cc_type: Option<i32>,
}

/// Lowercase `scenes/…/x.vcd` → its speak events.
pub type Scenes = HashMap<String, Vec<SceneSpeakEvent>>;

fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_owned()
}

fn number(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

fn pair(v: &Value) -> Interval {
    [number(&v[0]), number(&v[1])]
}

fn entries(v: &Value) -> impl Iterator<Item = (&String, &Value)> {
    v.as_object().into_iter().flatten()
}

fn items(v: &Value) -> impl Iterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}

pub fn parse_index(json: &str) -> Result<SoundIndex, serde_json::Error> {
    let doc: Value = serde_json::from_str(json)?;
    let entry = |e: &Value| SoundEntry {
        waves: items(&e["waves"]).map(text).collect(),
        volume: pair(&e["volume"]),
        pitch: pair(&e["pitch"]),
        soundlevel: number(&e["soundlevel"]),
        channel: number(&e["channel"]) as i32,
    };
    Ok(SoundIndex {
        entries: entries(&doc["entries"]).map(|(k, e)| (k.clone(), entry(e))).collect(),
        files: entries(&doc["files"]).map(|(k, f)| (k.clone(), text(f))).collect(),
        loops: entries(&doc["loops"]).map(|(k, l)| (k.clone(), (number(&l["start"]), l["end"].as_f64()))).collect(),
    })
}

pub fn parse_soundscapes_json(json: &str) -> Result<Soundscapes, serde_json::Error> {
    let doc: Value = serde_json::from_str(json)?;
    let span = |v: &Value| v.is_array().then(|| pair(v));
    let index = |v: &Value| v.as_f64().map(|n| n as i32);
    let rule = |r: &Value| match r["type"].as_str()? {
        "looping" => Some(SoundscapeRule::Looping(LoopingRule {
            wave: text(&r["wave"]),
            volume: span(&r["volume"]),
            pitch: span(&r["pitch"]),
            soundlevel: span(&r["soundlevel"]),
            position: index(&r["position"]),
        })),
        "random" => Some(SoundscapeRule::Random(RandomRule {
            waves: items(&r["waves"]).map(text).collect(),
            time: span(&r["time"]),
            volume: span(&r["volume"]),
            pitch: span(&r["pitch"]),
            soundlevel: span(&r["soundlevel"]),
            position: match &r["position"] {
                Value::String(s) if s == "random" => Some(RandomPosition::Random),
                v => index(v).map(RandomPosition::Target),
            },
        })),
        "soundscape" => Some(SoundscapeRule::Soundscape(SubSoundscapeRule {
            name: text(&r["name"]),
            volume: span(&r["volume"]),
            position: index(&r["position"]),
            position_override: index(&r["positionOverride"]),
            ambient_position_override: index(&r["ambientPositionOverride"]),
        })),
        _ => None,
    };
    Ok(entries(&doc["soundscapes"])
        .map(|(name, d)| {
            let def = SoundscapeDef { dsp: index(&d["dsp"]), rules: items(&d["rules"]).filter_map(rule).collect() };
            (name.clone(), def)
        })
        .collect())
}

pub fn parse_scenes_json(json: &str) -> Result<Scenes, serde_json::Error> {
    let doc: Value = serde_json::from_str(json)?;
    let speak = |e: &Value| SceneSpeakEvent {
        actor: text(&e["actor"]),
        sound: text(&e["sound"]),
        start: number(&e["start"]),
        end: number(&e["end"]),
        cc: e["cc"].as_str().map(str::to_owned),
        cc_type: e["ccType"].as_f64().map(|n| n as i32),
    };
    Ok(entries(&doc["scenes"]).map(|(k, s)| (k.clone(), items(&s["speak"]).map(speak).collect())).collect())
}

pub fn parse_captions_json(json: &str) -> Result<HashMap<String, Caption>, serde_json::Error> {
    let doc: Value = serde_json::from_str(json)?;
    let caption = |c: &Value| Caption {
        text: text(&c["text"]),
        color: c["color"].as_str().map(str::to_owned),
        sfx: c["sfx"].as_bool().unwrap_or(false),
        len: c["len"].as_f64(),
        delay: c["delay"].as_f64(),
        norepeat: c["norepeat"].as_f64(),
    };
    Ok(entries(&doc["captions"]).map(|(k, c)| (k.clone(), caption(c))).collect())
}
