//! `solo/client.ts` and `solo/session.ts`, without their waits: what the server is asked and what it answers. The run
//! being played keeps the id the server gave it ([`super::play::Play`]).

use kit::json;
use serde::{Deserialize, Serialize};

use super::store::Obj;
use crate::engine::loadout::loadout_from_upgrades;
use crate::engine::solo_log::SoloLoadout;
use crate::engine::types::Rec;

pub const START: &str = "/api/altair/run/start";
pub const FINISH: &str = "/api/altair/run/finish";
pub const STATUS: &str = "/api/altair/run/status";
pub const SCORE: &str = "/api/altair/score";
/// How long the server is given to issue a run.
pub const START_MS: f64 = 5_000.0;
/// A log that goes as the page does.
pub const KEEPALIVE_MOST: usize = 60_000;
/// `MAX_ENCODED_LOG_CHARS`.
pub const LOG_MOST: usize = 900_000;
/// How long a verdict is waited for.
pub const VERDICT_MS: f64 = 300_000.0;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartBody<'a> {
    pub class_id: &'a str,
    pub double_time: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat: Option<f64>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct IssuedLoadout {
    rerolls: Option<f64>,
    banishes: Option<f64>,
    revival: Option<f64>,
    extra_choice: Option<bool>,
    catalyst_affinity: Option<f64>,
    greed: Option<f64>,
    stats: Option<Obj>,
    heat: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Issued {
    run_id: String,
    seed: f64,
    #[serde(default)]
    double_time: Option<bool>,
    #[serde(default)]
    loadout: IssuedLoadout,
}

pub struct Started {
    pub run_id: String,
    pub seed: u32,
    pub double_time: bool,
    pub loadout: SoloLoadout,
}

/// `startServerRun`'s answer. None where there is no server run.
pub fn started(text: &str, asked_double_time: bool) -> Option<Started> {
    let issued: Issued = json::read(text)?;
    let mut loadout = loadout_from_upgrades(&[]);
    let given = issued.loadout;
    let number = |to: &mut f64, from: Option<f64>| *to = from.unwrap_or(*to);
    number(&mut loadout.rerolls, given.rerolls);
    number(&mut loadout.banishes, given.banishes);
    number(&mut loadout.revival, given.revival);
    number(&mut loadout.catalyst_affinity, given.catalyst_affinity);
    number(&mut loadout.greed, given.greed);
    loadout.extra_choice = given.extra_choice.unwrap_or(loadout.extra_choice);
    loadout.heat = given.heat.or(loadout.heat);
    if let Some(stats) = given.stats {
        let mut all = Rec::default();
        for (key, value) in &stats.0 {
            if let Some(value) = json::read(&value.0) {
                all.set(key.clone(), value);
            }
        }
        loadout.stats = Some(all);
    }
    Some(Started {
        run_id: issued.run_id,
        seed: issued.seed as u32,
        double_time: issued.double_time.unwrap_or(asked_double_time),
        loadout,
    })
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Claim {
    pub victory: bool,
    pub kills: f64,
    pub level: f64,
    pub final_coins: f64,
}

/// The self-reported score of a run the server does not verify.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Score {
    pub time_survived: f64,
    pub kills: f64,
    #[serde(rename = "totalXP")]
    pub total_xp: f64,
    pub gold: f64,
}

#[derive(Serialize)]
pub struct Encoded<'a> {
    pub enc: &'static str,
    pub data: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinishBody<'a> {
    pub run_id: &'a str,
    pub log: Encoded<'a>,
    pub claim: &'a Claim,
}

/// A run handed in and not settled.
pub struct Pending {
    pub run_id: String,
    /// The log as JSON, until it has been sent.
    pub log: String,
    pub claim: Claim,
    pub score: Score,
    /// The class whose first clear this may be.
    pub cleared: Option<&'static str>,
    pub until: f64,
    pub delay: f64,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Status {
    pub status: Option<String>,
}
