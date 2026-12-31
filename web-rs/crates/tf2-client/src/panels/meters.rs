//! The meters of items on the screen (`tf_hud_itemeffectmeter.cpp`, `tf_hud_demomanpipes.cpp` and their kin): the file
//! of each, its words, count, bar and colour, and how they share the corner.
//!
//! Each meter that is on is a panel of its own, all named `HudItemEffectMeter` and all placed by their own files. Two of
//! them may have one file; the second is read through a folder that is not there (`resource/ui/~1/…`, [`real_file`]), so
//! that each has its own words.
//!
//! [`real_file`]: super::scene::real_file

use source_sim::constants::{TF_CLASS_DEMOMAN, TF_CLASS_MEDIC, TF_CLASS_SPY};
use tf2_hud::js::show;

use super::files::{moved, own, ui};
use super::{Live, Over, Part, bar_color, label};
use crate::hud::state::{ItemMeter, Local};

const PIPES: &str = "resource/ui/huddemomanpipes.res";
const CHARGE: &str = "resource/ui/huddemomancharge.res";
const BOW: &str = "resource/ui/hudbowcharge.res";

/// The file of each kind (`CreateHudElementsForClass`).
const KINDS: [(&str, &str); 25] = [
    ("cloak", "huditemeffectmeter"),
    ("jarate", "huditemeffectmeter"),
    ("ball", "huditemeffectmeter"),
    ("crikey", "huditemeffectmeter"),
    ("razorback", "huditemeffectmeter"),
    ("gas-passer", "huditemeffectmeter"),
    ("sandvich", "huditemeffectmeter"),
    ("buff-banner", "huditemeffectmeter"),
    ("bonk", "huditemeffectmeter_scout"),
    ("sodapopper", "huditemeffectmeter_sodapopper"),
    ("cleaver", "huditemeffectmeter_cleaver"),
    ("phlog", "huditemeffectmeter_pyro"),
    ("mangler", "huditemeffectmeter_particlecannon"),
    ("raygun", "huditemeffectmeter_raygun"),
    ("pomson", "huditemeffectmeter_pomson"),
    ("eyelander", "huditemeffectmeter_demoman"),
    ("airstrike", "huditemeffectmeter_demoman"),
    ("bazaar", "huditemeffectmeter_sniper"),
    ("focus", "huditemeffectmeter_sniperfocus"),
    ("spycicle", "huditemeffectmeter_spyknife"),
    ("revolver", "huditemeffectmeter_spy"),
    ("crits", "huditemeffectmeter_engineer"),
    ("organs", "huditemeffectmeter_organs"),
    ("killstreak", "huditemeffectmeter_killstreak"),
    ("rocketpack", "hudrocketpack"),
];

/// Every file of a meter, to be fetched with the HUD.
pub fn files() -> Vec<String> {
    let mut out: Vec<String> = [PIPES, CHARGE, BOW].map(str::to_owned).to_vec();
    for (_, file) in KINDS {
        let file = ui(file);
        if !out.contains(&file) {
            out.push(file);
        }
    }
    out
}
pub fn is_meter(base: &str) -> bool {
    matches!(base, "huddemomanpipes" | "huddemomancharge" | "hudbowcharge")
        || KINDS.iter().any(|(_, file)| *file == base)
}

const MOST: usize = 64;

pub struct Meters<'a> {
    live: Live<'a>,
    /// Each with its file, in the order the game makes them.
    panels: Vec<(String, ItemMeter)>,
    /// Those of the panels, and then of the bars that are not of an item.
    pub on: Vec<String>,
}

impl<'a> Meters<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let mut out = Self { live, panels: Vec::new(), on: Vec::new() };
        let Some(local) = live.local().filter(|local| local.alive) else { return out };
        let mut items = local.meters.items.clone();
        items.truncate(MOST);
        if let Some(value) = local.meters.cloak.filter(|_| local.cls == TF_CLASS_SPY)
            && !items.iter().any(|item| item.kind == "cloak")
        {
            let [kind, label] = ["cloak", "#TF_CLOAK"].map(str::to_owned);
            items.push(ItemMeter { kind, label, value, ..ItemMeter::default() });
        }
        let has_bow = items.iter().any(|item| item.kind == "huntsman");
        for item in items {
            let Some((_, name)) = KINDS.iter().find(|(kind, _)| *kind == item.kind) else { continue };
            let mut file = ui(name);
            let mut at = 0;
            while out.panels.iter().any(|(had, _)| *had == file) {
                at += 1;
                file = ui(&["~", &at.to_string(), "/", name].concat());
            }
            out.on.push(file.clone());
            out.panels.push((file, item));
        }
        // Every Demoman has it, whatever he carries (`CHudDemomanPipes`).
        if local.cls == TF_CLASS_DEMOMAN {
            out.on.push(PIPES.to_owned());
        }
        if local.meters.charge_up.is_some() {
            out.on.push(CHARGE.to_owned());
        }
        if has_bow {
            out.on.push(BOW.to_owned());
        }
        out
    }

    fn local(&self) -> Option<&Local> {
        self.live.local()
    }
    fn of(&self, file: &str) -> Option<&ItemMeter> {
        self.panels.iter().find(|(had, _)| had == file).map(|(_, item)| item)
    }
    fn is_on(&self, file: &str) -> bool {
        self.on.iter().any(|on| on == file)
    }
    fn item(&self, kind: &str) -> Option<&ItemMeter> {
        self.local()?.meters.items.iter().find(|item| item.kind == kind)
    }
    fn bar(&self, item: &ItemMeter) -> Over {
        // From 160 to 250 in ten steps a second.
        let red = 160.0 + (self.live.state.now * 10.0).floor() % 10.0 * 10.0;
        let flash = item.flash.then(|| [show(red).as_str(), " 0 0 255"].concat());
        bar_color(flash.as_deref().or(item.color.as_deref()).unwrap_or("255 255 255 255"))
    }
}

impl Part for Meters<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        if !self.is_on(file) {
            return None;
        }
        if self.of(file).is_some() {
            return (name == "huditemeffectmeter").then_some(true);
        }
        if file == PIPES {
            let meters = &self.local()?.meters;
            // With a shield it is the charge that shows in the place of the bombs.
            let charges = meters.shield_equipped || self.item("shield").is_some();
            let some = meters.sticky_count.unwrap_or(0.0) > 0.0;
            match name {
                "huddemomanpipes" => return Some(true),
                "chargemeter" | "chargelabel" => return Some(charges),
                "pipespresentpanel" => return Some(!charges && some),
                "nopipespresentpanel" => return Some(!charges && !some),
                _ => {}
            }
        }
        matches!(name, "huddemomancharge" | "hudbowcharge").then_some(true)
    }

    fn progress(&self, file: &str, name: &str) -> Option<f64> {
        if !self.is_on(file) {
            return None;
        }
        if let Some(item) = self.of(file) {
            if item.kind != "rocketpack" {
                return name.starts_with("itemeffectmeter").then_some(item.value);
            }
            // Two bars with a half each.
            let second = f64::from(u8::from(name == "itemeffectmeter2"));
            return Some((item.value * 2.0 - second).clamp(0.0, 1.0));
        }
        if name != "chargemeter" {
            return None;
        }
        let of = |kind: &str| self.item(kind).map_or(0.0, |item| item.value);
        Some(match file {
            PIPES => of("shield"),
            BOW => of("huntsman"),
            _ => self.local()?.meters.charge_up.unwrap_or(0.0),
        })
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        if !self.is_on(file) {
            return None;
        }
        let Some(item) = self.of(file) else {
            let is_shield = name == "chargemeter" && file == PIPES;
            return is_shield.then(|| self.item("shield").map(|item| self.bar(item)))?;
        };
        match name {
            "itemeffectmeterlabel" => return Some(label(item.label.as_str())),
            "itemeffectmeter" | "itemeffectmeter2" => return Some(self.bar(item)),
            "huditemeffectmeter" => {}
            _ => return None,
        }
        let props = own(self.live.source, &super::scene::real_file(file), "HudItemEffectMeter")?;
        // With more than one, and a Medic has one more, each goes its own way to the side
        // (`CHudItemEffectMeter::PerformLayout`).
        let more = self.local().is_some_and(|local| local.cls == TF_CLASS_MEDIC);
        let crowded = self.panels.len() + usize::from(more) > 1 && item.kind != "rocketpack";
        let keys = ["xpos", "ypos", "wide", "tall"].into_iter();
        let place = keys.filter_map(|key| {
            let value = props.get(key)?;
            let moves = key == "xpos" && crowded && !value.is_empty();
            Some((key, if moves { moved(value, -props.num("x_offset", 0.0)) } else { value.to_owned() }))
        });
        Some(place.collect())
    }

    fn vars(&self, file: &str) -> Option<Vec<(&'static str, String)>> {
        let item = self.of(file)?;
        let count = item.count.map(|count| [show(count).as_str(), if item.percent { "%" } else { "" }].concat());
        Some(vec![("progresscount", count.unwrap_or_default())])
    }
}
