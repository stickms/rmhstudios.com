//! Blocks that can be made at once. Each is only a rule, so it finds the panels of whatever HUD is open, or none.

use super::Rule;

#[derive(Debug)]
pub struct Preset {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    files: &'static [&'static str],
    controls: &'static [&'static str],
}

impl Preset {
    pub fn rule(&self) -> Rule {
        let own = |all: &[&str]| all.iter().map(|one| (*one).to_owned()).collect();
        Rule { files: own(self.files), controls: Some(own(self.controls)), name: None }
    }
}

const METERS: &[&str] = &[
    "resource/ui/hudmediccharge.res",
    "resource/ui/huddemomancharge.res",
    "resource/ui/hudbowcharge.res",
    "resource/ui/hudrocketpack.res",
    "resource/ui/huddemomanpipes.res",
    "resource/ui/hudpowerupeffectmeter.res",
    "resource/ui/huditemeffectmeter*.res",
];
const LABELS: &[&str] = &["cexlabel", "label"];

pub const PRESETS: [Preset; 4] = [
    Preset {
        id: "meter-bars",
        name: "Charge & effect meter bars",
        about: "The fill bars: Über, charge, rage, hype, stickies, the item effect meters.",
        files: METERS,
        controls: &["continuousprogressbar", "progressbar"],
    },
    Preset {
        id: "meter-labels",
        name: "Charge & effect meter labels",
        about: "The text beside the meters.",
        files: METERS,
        controls: LABELS,
    },
    Preset {
        id: "meter-backgrounds",
        name: "Charge & effect meter backgrounds",
        about: "The panels and images behind the meters.",
        files: METERS,
        controls: &["ctfimagepanel", "imagepanel", "scalableimagepanel"],
    },
    Preset {
        id: "health-ammo-text",
        name: "Health & ammo numbers",
        about: "The big numbers for the local player’s health and ammo.",
        files: &["resource/ui/hudplayerhealth.res", "resource/ui/hudammoweapons.res"],
        controls: LABELS,
    },
];

pub fn preset(id: &str) -> Option<&'static Preset> {
    const ALL: &[Preset] = &PRESETS;
    ALL.iter().find(|preset| preset.id == id)
}
