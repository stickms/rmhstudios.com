//! The shapes of `data/*.json`, which `tables.ts` takes from the TypeScript.

use kit::data::{List, Text};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub title: Text,
    pub speakers: List<Speaker>,
    pub factions: List<Faction>,
    pub evidence: List<Evidence>,
    pub endings: List<Ending>,
    pub missions: List<Mission>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaker {
    pub id: Text,
    pub name: Text,
    pub tag: Text,
    pub color: Text,
    pub glitch: bool,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Faction {
    pub id: Text,
    pub name: Text,
    pub color: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub id: Text,
    pub title: Text,
    pub body: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub speaker: Text,
    pub text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Ending {
    pub id: Text,
    pub title: Text,
    pub tone: Text,
    pub outcome: Text,
    #[serde(default)]
    pub palette: Option<Text>,
    #[serde(default)]
    pub skin: Option<Text>,
    pub final_text: List<Said>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mission {
    pub id: Text,
    pub act: i32,
    pub title: Text,
    pub subtitle: Text,
    pub briefing: Text,
    pub objectives: List<Objective>,
    pub dialogue: List<Line>,
    pub rewards: Rewards,
    pub failure: Failure,
    pub unlocks: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Objective {
    pub id: Text,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub label: Text,
    #[serde(default)]
    pub target: Option<Text>,
    #[serde(default)]
    pub distance_min: Option<f64>,
    #[serde(default)]
    pub distance_max: Option<f64>,
    #[serde(default)]
    pub time_limit_sec: Option<f64>,
    #[serde(default)]
    pub fail_on_timeout: bool,
    #[serde(default)]
    pub fail_on_bust: bool,
    #[serde(default)]
    pub wanted_level: Option<i32>,
    #[serde(default)]
    pub required_count: Option<i32>,
    #[serde(default)]
    pub hold_sec: Option<f64>,
    #[serde(default)]
    pub choices: List<Choice>,
}

kit::names!(Kind {
    Choice = "choice",
    Ending = "ending",
    EscapePolice = "escapePolice",
    SurviveTimer = "surviveTimer",
    DestroyTargets = "destroyTargets",
    PickupCargo = "pickupCargo",
    DriveToPoint = "driveToPoint",
    DeliverCargo = "deliverCargo",
    HoldSignal = "holdSignal",
    CollectFragments = "collectFragments",
    ScanArea = "scanArea",
    AnomalyGates = "anomalyGates",
    RaceRival = "raceRival",
    AvoidPrediction = "avoidPrediction",
});

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub id: Text,
    pub label: Text,
    pub desc: Text,
    pub result: Outcome,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Outcome {
    #[serde(default)]
    pub key: Option<Text>,
    /// As it is written: `true` or `"sell"`.
    #[serde(default, deserialize_with = "written")]
    pub value: Option<Text>,
    #[serde(default)]
    pub credits: Option<i64>,
    #[serde(default)]
    pub vela_integrity_delta: Option<i32>,
    #[serde(default)]
    pub neurodrive_alert_delta: Option<i32>,
    #[serde(default)]
    pub faction_rep_delta: Option<Reps>,
    #[serde(default)]
    pub evidence: List<Text>,
    #[serde(default)]
    pub toast: Option<Text>,
    #[serde(default)]
    pub toast_kind: Option<Text>,
}

fn written<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<Text>, D::Error> {
    struct Any;
    impl serde::de::Visitor<'_> for Any {
        type Value = Text;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a flag or a word")
        }
        fn visit_bool<E>(self, flag: bool) -> Result<Text, E> {
            Ok(Text(if flag { "true" } else { "false" }))
        }
        fn visit_str<E>(self, word: &str) -> Result<Text, E> {
            Ok(Text(word.to_owned().leak()))
        }
    }
    from.deserialize_any(Any).map(Some)
}

/// In the order of the save's factions.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
#[derive(Default)]
pub struct Reps {
    pub static_saints: i32,
    pub morrow_syn: i32,
    pub redline_choir: i32,
    pub police_grid: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Line {
    pub speaker: Text,
    pub text: Text,
    pub trigger: Text,
    #[serde(default)]
    pub objective_id: Option<Text>,
    #[serde(default)]
    pub glitch: bool,
    #[serde(default)]
    pub delay_ms: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rewards {
    #[serde(default)]
    pub credits: Option<i64>,
    #[serde(default)]
    pub evidence: List<Text>,
    #[serde(default)]
    pub vela_integrity_delta: Option<i32>,
    #[serde(default)]
    pub neurodrive_alert_delta: Option<i32>,
    #[serde(default)]
    pub faction_rep_delta: Option<Reps>,
    #[serde(default)]
    pub palette: Option<Text>,
    #[serde(default)]
    pub skin: Option<Text>,
    #[serde(default)]
    pub unlocks: List<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Failure {
    pub retry_allowed: bool,
    pub penalty_credits: i64,
    pub fail_text: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Screens {
    pub banner: Text,
    pub boot: List<Boot>,
    pub menu: List<Item>,
    pub palette_names: List<Text>,
    pub phrases: List<Text>,
    pub css: Text,
    pub palettes: List<Palette>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boot {
    pub text: Text,
    pub delay: f64,
    pub cls: Text,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub label: Text,
    pub action: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Palette {
    pub neons: List<u32>,
    pub fog: u32,
    pub rain: u32,
    pub vehicle_light: u32,
    pub fill_light: u32,
    pub sky_lo: List<f64>,
    pub sky_hi: List<f64>,
    pub sky_glow: List<f64>,
    pub dark: bool,
}
