//! The contract board beside a free drive (`ContractDock.tsx`, `lib/velum2099/contracts.ts`).

use serde::{Deserialize, Serialize};

use crate::engine::At;
use crate::engine::mission::Contract;

pub const PATH: &str = "/api/velum2099/contracts";

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Holder {
    pub name: Option<String>,
    pub username: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Posted {
    pub id: String,
    pub pickup_x: i32,
    pub pickup_z: i32,
    pub drop_x: i32,
    pub drop_z: i32,
    pub best_seconds: f64,
    pub runs: i64,
    pub holder: Option<Holder>,
    pub mine: bool,
}

impl Posted {
    pub fn contract(&self) -> Contract {
        let at = |x: i32, z: i32| At { x: f64::from(x), z: f64::from(z) };
        Contract { pickup: at(self.pickup_x, self.pickup_z), drop: at(self.drop_x, self.drop_z) }
    }
    pub fn metres(&self) -> i32 {
        let c = self.contract();
        kit::js::round(crate::engine::hypot(c.drop.x - c.pickup.x, c.drop.z - c.pickup.z))
    }
}

#[derive(Deserialize)]
pub struct Board {
    pub contracts: Vec<Posted>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Result {
    pub result: String,
    #[serde(default)]
    pub previous_seconds: Option<f64>,
}

/// A finished run, as the board takes it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub pickup_x: i32,
    pub pickup_z: i32,
    pub drop_x: i32,
    pub drop_z: i32,
    pub seconds: f64,
}

/// `m:ss.ss`
pub fn time(seconds: f64) -> String {
    let hundredths = (seconds * 100.0).round() as i64;
    format!("{}:{:02}.{:02}", hundredths / 6000, hundredths / 100 % 60, hundredths % 100)
}
