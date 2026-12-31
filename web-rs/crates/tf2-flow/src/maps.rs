//! The maps there are, and the kinds of match on them (`lib/tf2-game/data/maps.ts`).

use serde::Serialize;
use tf2_hud::js::compare;

use crate::common::Common;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Control points that one side attacks.
    CpAd,
    Ctf,
    Cp,
    Koth,
    Pl,
    Arena,
}

/// The game's token for something, its English, and the picture of it.
pub struct About {
    token: &'static str,
    name: &'static str,
    about: &'static str,
    pub image: &'static str,
}

impl Mode {
    pub const ALL: [Self; 6] = [Self::CpAd, Self::Ctf, Self::Cp, Self::Koth, Self::Pl, Self::Arena];

    pub fn word(self) -> &'static str {
        match self {
            Self::CpAd => "cp_ad",
            Self::Ctf => "ctf",
            Self::Cp => "cp",
            Self::Koth => "koth",
            Self::Pl => "pl",
            Self::Arena => "arena",
        }
    }
    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.word() == word)
    }

    pub fn about(self) -> About {
        let (token, name, about, image) = match self {
            Self::CpAd => (
                "Gametype_AttackDefense",
                "Attack / Defense",
                "Take turns capturing enemy points and stopping the enemy from capturing yours.",
                "ad",
            ),
            Self::Ctf => (
                "Gametype_CTF",
                "Capture the Flag",
                "Steal the enemy's intelligence and get it back to your base!",
                "ctf",
            ),
            Self::Cp => (
                "Gametype_CP",
                "Control Points",
                "Capture and defend a series of control points. Capture them all to win!",
                "cp",
            ),
            Self::Koth => (
                "Gametype_Koth",
                "King of the Hill",
                "Show your enemies who is the boss while fighting over a single capture point.",
                "koth",
            ),
            Self::Pl => (
                "Gametype_Escort",
                "Payload",
                "Push a cart full of explosives to wreak havoc on your enemies!",
                "payload",
            ),
            Self::Arena => ("Gametype_Arena", "Arena", "One life each. The last team standing wins.", "arena"),
        };
        About { token, name, about, image }
    }

    /// Those of its maps that are played, by title.
    pub fn maps(self) -> Vec<&'static Map> {
        let mut out: Vec<_> = MAPS.iter().filter(|map| map.mode == self).collect();
        out.sort_by(|a, b| compare(a.title, b.title, false));
        out
    }
}

impl About {
    pub fn name(&self, common: &Common) -> String {
        common.text(self.token, self.name)
    }
    pub fn about(&self, common: &Common) -> String {
        common.text(&[self.token, "_Desc"].concat(), self.about)
    }
}

pub struct Map {
    /// Of its file.
    pub name: &'static str,
    pub mode: Mode,
    pub title: &'static str,
}

const fn map(name: &'static str, mode: Mode, title: &'static str) -> Map {
    Map { name, mode, title }
}
pub static MAPS: [Map; 9] = [
    map("ctf_2fort", Mode::Ctf, "2Fort"),
    map("ctf_turbine", Mode::Ctf, "Turbine"),
    map("cp_dustbowl", Mode::CpAd, "Dustbowl"),
    map("cp_granary", Mode::Cp, "Granary"),
    map("cp_badlands", Mode::Cp, "Badlands"),
    map("koth_viaduct", Mode::Koth, "Viaduct"),
    map("koth_harvest_final", Mode::Koth, "Harvest"),
    map("pl_badwater", Mode::Pl, "Badwater Basin"),
    map("pl_upward", Mode::Pl, "Upward"),
];

pub fn find(name: &str) -> Option<&'static Map> {
    MAPS.iter().find(|map| map.name == name)
}
