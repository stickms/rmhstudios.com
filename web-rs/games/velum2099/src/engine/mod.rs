//! The rules of VELUM 2099, function for function from `components/velum2099/game/`, with no page in them.

pub mod data;
pub mod mission;
pub mod online;
pub mod save;
pub mod settings;
pub mod sim;
pub mod story;
pub mod tables;
pub mod vehicle;
pub mod weapon;
pub mod world;

use serde::{Deserialize, Serialize};

/// The campaign, compiled in.
pub static STORY: tables::Story = {
    use kit::data::{List, Text};
    use tables::*;
    kit::table!("story")
};

/// The words and colours of the screens.
pub static SCREENS: tables::Screens = {
    use kit::data::{List, Text};
    use tables::*;
    kit::table!("screens")
};

pub fn mission_by(id: &str) -> Option<&'static tables::Mission> {
    STORY.missions.into_iter().find(|m| &*m.id == id)
}

/// `Math.random`, handed in: a trace gives the TypeScript's own draws.
pub type Dice<'a> = &'a mut dyn FnMut() -> f64;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct At {
    pub x: f64,
    pub z: f64,
}

kit::names!(ToastKind { Info = "info", Good = "good", Bad = "bad" });

/// What a step says to the screens and the server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    Toast(String, ToastKind),
    /// A courier run that counts (`velum2099:delivered`).
    #[serde(rename_all = "camelCase")]
    Delivered {
        pickup_x: i32,
        pickup_z: i32,
        drop_x: i32,
        drop_z: i32,
        seconds: f64,
        contract: bool,
    },
    ContractFailed,
    /// Speaker, text, and whether it is drawn torn.
    Dialogue(String, String, bool),
}

/// `Math.hypot` as V8 sums it.
pub fn hypot(x: f64, y: f64) -> f64 {
    let (x, y) = (x.abs(), y.abs());
    let max = x.max(y);
    if max == 0.0 {
        return 0.0;
    }
    let (mut sum, mut compensation) = (0.0_f64, 0.0_f64);
    for value in [x, y] {
        let n = value / max;
        let summand = n * n - compensation;
        let preliminary = sum + summand;
        compensation = (preliminary - sum) - summand;
        sum = preliminary;
    }
    sum.sqrt() * max
}
