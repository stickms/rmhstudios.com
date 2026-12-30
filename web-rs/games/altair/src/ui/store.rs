//! `stores/meta-store.ts` and `stores/settings-store.ts`: what this device keeps, in the form zustand's `persist`
//! writes it (`{"state":{…},"version":0}`). Each is held as the JSON it is, so that nothing this page does not know is
//! lost on the way back.

use std::fmt;

use kit::json::{self, Raw};
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::engine::data::{self, META_UPGRADES};
use crate::engine::loadout::FIRST_CLEAR_BONUS;

pub const META_KEY: &str = "altair-meta";
pub const SETTINGS_KEY: &str = "altair-settings";

/// An object with its values as they were written, in their order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Obj(pub Vec<(String, Raw)>);

impl<'de> Deserialize<'de> for Obj {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct All;
        impl<'de> Visitor<'de> for All {
            type Value = Obj;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("an object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Obj, M::Error> {
                let mut all = Obj::default();
                while let Some((key, value)) = map.next_entry::<String, Raw>()? {
                    all.put(&key, value.0);
                }
                Ok(all)
            }
        }
        from.deserialize_map(All)
    }
}

impl Obj {
    pub fn parse(text: &str) -> Option<Self> {
        json::read(text)
    }
    pub fn raw(&self, key: &str) -> Option<&str> {
        self.0.iter().find(|(had, _)| had == key).map(|(_, value)| value.0.as_str())
    }
    /// None for what is not there and for what is not of this shape.
    pub fn get<T: serde::de::DeserializeOwned>(&self, key: &str) -> Option<T> {
        json::read(self.raw(key)?)
    }
    pub fn put(&mut self, key: &str, raw: String) {
        match self.0.iter_mut().find(|(had, _)| had == key) {
            Some(slot) => slot.1 = Raw(raw),
            None => self.0.push((key.to_owned(), Raw(raw))),
        }
    }
    pub fn set(&mut self, key: &str, value: &(impl Serialize + ?Sized)) {
        if let Some(raw) = json::write(value) {
            self.put(key, raw);
        }
    }
    pub fn num(&self, key: &str) -> f64 {
        self.get(key).unwrap_or(0.0)
    }
    pub fn flag(&self, key: &str) -> bool {
        self.get(key).unwrap_or(false)
    }
    pub fn object(&self, key: &str) -> Obj {
        self.get(key).unwrap_or_default()
    }
    /// The strings of an array.
    pub fn strings(&self, key: &str) -> Vec<String> {
        let all: Vec<Raw> = self.get(key).unwrap_or_default();
        all.iter().filter_map(|one| json::read(&one.0)).collect()
    }
    pub fn has_string(&self, key: &str, value: &str) -> bool {
        self.strings(key).iter().any(|one| one == value)
    }
    /// Adds to an array, keeping whatever else is in it.
    pub fn push_string(&mut self, key: &str, value: &str) {
        let mut all: Vec<String> = self.get::<Vec<Raw>>(key).unwrap_or_default().into_iter().map(|r| r.0).collect();
        all.extend(json::write(value));
        self.put(key, ["[", &all.join(","), "]"].concat());
    }
    pub fn write(&self) -> String {
        let pairs: Vec<String> = self
            .0
            .iter()
            .filter_map(|(key, value)| Some([&json::write(key.as_str())?, ":", &value.0].concat()))
            .collect();
        ["{", &pairs.join(","), "}"].concat()
    }
}

/// One persisted store.
#[derive(Clone, Debug)]
pub struct Persisted {
    /// What stands beside `state` in the storage.
    whole: Obj,
    pub state: Obj,
}

impl Persisted {
    /// `defaults` with what is stored laid over them (zustand's merge is one level deep).
    fn open(stored: Option<&str>, defaults: &str) -> Self {
        let mut whole = stored.and_then(Obj::parse).unwrap_or_default();
        let mut state = Obj::parse(defaults).unwrap_or_default();
        for (key, value) in whole.object("state").0 {
            state.put(&key, value.0);
        }
        if whole.raw("version").is_none() {
            whole.put("version", "0".into());
        }
        Self { whole, state }
    }

    pub fn write(&self) -> String {
        let mut whole = self.whole.clone();
        whole.put("state", self.state.write());
        whole.write()
    }
}

const META_DEFAULTS: &str = r#"{"coins":0,"upgrades":{},"unlockedClasses":["knight","arcanist","ranger"],"doubleTimeUnlocked":false,"classFirstClears":[],"totalRunsPlayed":0,"bestTimeSurvived":0,"bestKills":0,"bossesDefeated":[],"bestiary":{}}"#;

/// What is taken back when the server refuses a purchase.
pub type Before = [(&'static str, String); 2];

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Sighting {
    pub encountered: f64,
    pub killed: f64,
    pub killed_by: f64,
}

#[derive(Clone, Copy)]
pub enum Seen {
    Encounter,
    Kill,
    KilledBy,
}

#[derive(Clone, Debug)]
pub struct Meta(pub Persisted);

impl Meta {
    pub fn open(stored: Option<&str>) -> Self {
        Self(Persisted::open(stored, META_DEFAULTS))
    }
    pub fn state(&self) -> &Obj {
        &self.0.state
    }
    pub fn coins(&self) -> f64 {
        self.0.state.num("coins")
    }
    pub fn set_coins(&mut self, coins: f64) {
        self.0.state.set("coins", &coins);
    }
    pub fn add_coins(&mut self, amount: f64) {
        self.set_coins(self.coins() + amount);
    }
    pub fn level(&self, upgrade: &str) -> f64 {
        self.0.state.object("upgrades").num(upgrade)
    }
    /// (id, level), for a run's loadout.
    pub fn upgrades(&self) -> Vec<(String, f64)> {
        let all = self.0.state.object("upgrades");
        all.0.iter().filter_map(|(id, level)| Some((id.clone(), json::read(&level.0)?))).collect()
    }
    pub fn unlocked(&self, class: &str) -> bool {
        self.0.state.has_string("unlockedClasses", class)
    }
    pub fn double_time_unlocked(&self) -> bool {
        self.0.state.flag("doubleTimeUnlocked")
    }
    pub fn runs(&self) -> f64 {
        self.0.state.num("totalRunsPlayed")
    }

    fn before(&self, other: &'static str) -> Before {
        let of = |key: &str| self.0.state.raw(key).unwrap_or("null").to_owned();
        [("coins", of("coins")), (other, of(other))]
    }
    pub fn revert(&mut self, before: &Before) {
        for (key, raw) in before {
            self.0.state.put(key, raw.clone());
        }
    }

    pub fn purchase_upgrade(&mut self, id: &str) -> Option<Before> {
        let level = self.level(id);
        let def = META_UPGRADES.iter().find(|u| u.id.0 == id)?;
        if level >= def.max_level {
            return None;
        }
        let cost = *def.costs.get(level as usize)?;
        if self.coins() < cost {
            return None;
        }
        let before = self.before("upgrades");
        let mut upgrades = self.0.state.object("upgrades");
        upgrades.set(id, &(level + 1.0));
        self.set_coins(self.coins() - cost);
        self.0.state.put("upgrades", upgrades.write());
        Some(before)
    }

    pub fn purchase_class(&mut self, class: &str, cost: f64) -> Option<Before> {
        if self.unlocked(class) || self.coins() < cost {
            return None;
        }
        let before = self.before("unlockedClasses");
        self.set_coins(self.coins() - cost);
        self.0.state.push_string("unlockedClasses", class);
        Some(before)
    }

    pub fn unlock_double_time(&mut self) {
        self.0.state.set("doubleTimeUnlocked", &true);
    }

    /// The bonus for a class's first full clear, once.
    pub fn first_clear(&mut self, class: &str) -> f64 {
        if self.0.state.has_string("classFirstClears", class) {
            return 0.0;
        }
        self.0.state.push_string("classFirstClears", class);
        FIRST_CLEAR_BONUS
    }

    pub fn count_run(&mut self) {
        self.0.state.set("totalRunsPlayed", &(self.runs() + 1.0));
    }

    pub fn run_stats(&mut self, time: f64, kills: f64, bosses: &[&str]) {
        let state = &mut self.0.state;
        state.set("bestTimeSurvived", &state.num("bestTimeSurvived").max(time));
        state.set("bestKills", &state.num("bestKills").max(kills));
        for boss in bosses {
            if !state.has_string("bossesDefeated", boss) {
                state.push_string("bossesDefeated", boss);
            }
        }
    }

    /// `checkUnlocks`. True when something was unlocked.
    pub fn check_unlocks(&mut self) -> bool {
        let (time, kills) = (self.0.state.num("bestTimeSurvived"), self.0.state.num("bestKills"));
        let lich = self.0.state.has_string("bossesDefeated", "elder_lich_malachar");
        let mut any = false;
        for (met, class) in [
            (time >= 600.0, "plague_doctor"),
            (kills >= 3000.0, "berserker"),
            (lich, "chronomancer"),
            (time >= 1200.0, "hemomancer"),
        ] {
            if met && !self.unlocked(class) {
                self.0.state.push_string("unlockedClasses", class);
                any = true;
            }
        }
        any
    }

    pub fn bestiary(&self) -> Obj {
        self.0.state.object("bestiary")
    }

    /// Records a batch of sightings.
    pub fn see<'a>(&mut self, ids: impl IntoIterator<Item = (&'a str, Seen)>) {
        let mut all = self.bestiary();
        let mut any = false;
        for (id, what) in ids {
            any = true;
            let mut entry: Obj = all
                .get(id)
                .unwrap_or_else(|| Obj::parse(r#"{"encountered":0,"killed":0,"killedBy":0}"#).unwrap_or_default());
            match what {
                Seen::Encounter => entry.set("encountered", &(entry.num("encountered") + 1.0)),
                Seen::Kill => {
                    entry.set("encountered", &entry.num("encountered").max(1.0));
                    entry.set("killed", &(entry.num("killed") + 1.0));
                }
                Seen::KilledBy => {
                    entry.set("encountered", &entry.num("encountered").max(1.0));
                    entry.set("killedBy", &(entry.num("killedBy") + 1.0));
                }
            }
            all.put(id, entry.write());
        }
        if any {
            self.0.state.put("bestiary", all.write());
        }
    }

    /// `loadFromServer`: the account's copy takes the place of this device's.
    pub fn take_server(&mut self, data: &Obj) {
        for (key, _) in Obj::parse(META_DEFAULTS).unwrap_or_default().0 {
            let fallback = match key.as_str() {
                "upgrades" | "bestiary" => Some("{}"),
                "unlockedClasses" => Some(r#"["knight","arcanist","ranger"]"#),
                "classFirstClears" | "bossesDefeated" => Some("[]"),
                _ => None,
            };
            match (data.raw(&key), fallback) {
                (None | Some("null"), Some(fallback)) => self.0.state.put(&key, fallback.into()),
                (Some(value), _) => self.0.state.put(&key, value.to_owned()),
                (None, None) => {}
            }
        }
    }

    /// The body of a save: the ten fields `partialize` keeps.
    pub fn body(&self) -> String {
        let mut body = Obj::parse(META_DEFAULTS).unwrap_or_default();
        for (key, value) in &mut body.0 {
            if let Some(had) = self.0.state.raw(key) {
                *value = Raw(had.to_owned());
            }
        }
        body.write()
    }
}

pub fn sighting(bestiary: &Obj, id: &str) -> Sighting {
    let entry = bestiary.object(id);
    Sighting { encountered: entry.num("encountered"), killed: entry.num("killed"), killed_by: entry.num("killedBy") }
}

const SETTINGS_DEFAULTS: &str = r#"{"keybinds":{"up":"KeyW","down":"KeyS","left":"KeyA","right":"KeyD","pause":"Escape"},"doubleTime":false,"heat":0,"screenShake":true,"joystickSide":"left","zoomTiles":8,"masterVolume":0.7,"musicVolume":0.5,"sfxVolume":0.7}"#;

pub const BIND_ACTIONS: [&str; 5] = ["up", "down", "left", "right", "pause"];

#[derive(Clone, Debug)]
pub struct Settings(pub Persisted);

impl Settings {
    pub fn open(stored: Option<&str>) -> Self {
        Self(Persisted::open(stored, SETTINGS_DEFAULTS))
    }
    pub fn bind(&self, action: &str) -> String {
        self.0.state.object("keybinds").get(action).unwrap_or_default()
    }
    pub fn set_bind(&mut self, action: &str, key: &str) {
        let mut binds = self.0.state.object("keybinds");
        binds.set(action, key);
        self.0.state.put("keybinds", binds.write());
    }
    pub fn reset_binds(&mut self) {
        let fresh = Obj::parse(SETTINGS_DEFAULTS).unwrap_or_default();
        self.0.state.put("keybinds", fresh.raw("keybinds").unwrap_or("{}").to_owned());
    }
    pub fn double_time(&self) -> bool {
        self.0.state.flag("doubleTime")
    }
    pub fn heat(&self) -> f64 {
        self.0.state.num("heat")
    }
    pub fn set_heat(&mut self, heat: f64) {
        self.0.state.set("heat", &data::clamp_heat(heat));
    }
    pub fn screen_shake(&self) -> bool {
        self.0.state.flag("screenShake")
    }
    pub fn joystick_right(&self) -> bool {
        self.0.state.get::<String>("joystickSide").is_some_and(|side| side == "right")
    }
    pub fn zoom(&self) -> f64 {
        self.0.state.get("zoomTiles").unwrap_or(8.0)
    }
    pub fn set_zoom(&mut self, zoom: f64) {
        self.0.state.set("zoomTiles", &zoom.round().clamp(4.0, 20.0));
    }
    /// `master`, `music` or `sfx`.
    pub fn volume(&self, which: &str) -> f64 {
        self.0.state.num(&[which, "Volume"].concat())
    }
    pub fn set_volume(&mut self, which: &str, volume: f64) {
        self.0.state.set(&[which, "Volume"].concat(), &volume);
    }
}
