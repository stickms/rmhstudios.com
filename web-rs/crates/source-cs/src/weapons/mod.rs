//! `weapons/{base,index}.ts`: one weapon for every item, whose numbers are its data and whose kind says how it is used.
//! What it holds is what a predicting client needs (`NET_CS_WEAPON`), its own reserve ammo included.
//!
//! A weapon belongs to its player's slot or to the one lying on the ground. While its frame runs it is out of the slot,
//! and goes back when the frame ends; what a frame wants done to the slot itself it answers with [`After`].

pub mod bullets;
pub mod c4;
pub mod grenades;
pub mod gun;
pub mod knife;

use crate::constants::*;
use crate::data::{Category, WeaponInfo, WeaponTable};
use crate::player::{self, cs_player, cs_player_mut};
use source_sim::events::{CHAN_WEAPON, SoundEvent};
use source_sim::game::rules::GameRules;
use source_sim::game::v::js;
use source_sim::game::world::World;
use source_sim::net::snapshot::NetValue;
use source_sim::types::UserCmd;
use std::sync::Arc;

pub use c4::C4_ENTITY;
pub use grenades::Pouch;
pub use gun::GunState;

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Kind {
    Gun(Box<GunState>),
    Knife,
    Grenades(Pouch),
    /// `arm_started_at` is −1 when it is not being planted.
    C4 {
        arm_started_at: f64,
    },
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct CsWeapon {
    #[serde(with = "crate::checkpoint::item")]
    pub info: Arc<WeaponInfo>,
    pub kind: Kind,
    pub clip: i32,
    pub reserve: i32,
    pub next_primary_attack: f64,
    pub next_secondary_attack: f64,
    pub time_weapon_idle: f64,
    pub last_fire_time: f64,
    pub deployed_at: f64,
    pub in_reload: bool,
    pub reload_mode: i32,
    /// Shots into the spray: its place in the pattern.
    pub recoil_index: f64,
    /// What firing and landing left (thousandths of a radian).
    pub accuracy_penalty: f64,
    /// 0 unscoped.
    pub zoom_level: i32,
    pub zoom_changed_at: f64,
    /// A bolt action scopes back to this after its cycle; 0 none.
    pub resume_zoom: i32,
    /// The knife's next slash is the follow-up.
    pub swing: i32,
    /// The trigger is still held from the last shot.
    pub fired: bool,
    pub vm_activity: i32,
    pub vm_activity_seq: i32,
}

/// What is left to do once the weapon is back in its slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    Nothing,
    /// The pouch ran out.
    SwitchAway,
    /// The bomb was planted: it leaves the hand.
    Planted,
}

impl CsWeapon {
    fn bare(info: Arc<WeaponInfo>, kind: Kind) -> Self {
        Self {
            clip: info.clip_size,
            reserve: info.reserve_max,
            info,
            kind,
            next_primary_attack: 0.0,
            next_secondary_attack: 0.0,
            time_weapon_idle: 0.0,
            last_fire_time: -1000.0,
            deployed_at: 0.0,
            in_reload: false,
            reload_mode: RELOAD_IDLE,
            recoil_index: 0.0,
            accuracy_penalty: 0.0,
            zoom_level: 0,
            zoom_changed_at: -1000.0,
            resume_zoom: 0,
            swing: 0,
            fired: false,
            vm_activity: VM_IDLE,
            vm_activity_seq: 0,
        }
    }

    /// `None` for what is not simulated: the Zeus, gear.
    pub fn from_info(table: &Arc<WeaponTable>, info: &Arc<WeaponInfo>) -> Option<Self> {
        let kind = match info.category {
            Category::Knife => Kind::Knife,
            Category::Grenade => Kind::Grenades(Pouch::new(table.clone(), info)),
            Category::C4 => Kind::C4 { arm_started_at: -1.0 },
            Category::Taser | Category::Equipment => return None,
            _ => Kind::Gun(Box::default()),
        };
        let mut x = Self::bare(info.clone(), kind);
        if x.is_pouch() {
            x.clip = -1;
            x.reserve = 0;
        }
        Some(x)
    }

    /// By name, loaded.
    pub fn new(table: &Arc<WeaponTable>, name: &str) -> Option<Self> {
        let mut x = Self::from_info(table, table.get(name)?)?;
        x.fill();
        Some(x)
    }

    pub fn is_gun(&self) -> bool {
        matches!(self.kind, Kind::Gun(_))
    }
    pub fn is_pouch(&self) -> bool {
        matches!(self.kind, Kind::Grenades(_))
    }
    pub fn is_c4(&self) -> bool {
        matches!(self.kind, Kind::C4 { .. })
    }
    pub fn pouch(&self) -> Option<&Pouch> {
        if let Kind::Grenades(p) = &self.kind { Some(p) } else { None }
    }
    pub fn pouch_mut(&mut self) -> Option<&mut Pouch> {
        if let Kind::Grenades(p) = &mut self.kind { Some(p) } else { None }
    }
    pub fn gun(&self) -> Option<&GunState> {
        if let Kind::Gun(g) = &self.kind { Some(g) } else { None }
    }
    pub fn planting(&self) -> bool {
        matches!(self.kind, Kind::C4 { arm_started_at } if arm_started_at >= 0.0)
    }

    /// The item out: for the pouch, the grenade's.
    pub fn shown(&self) -> &Arc<WeaponInfo> {
        self.pouch().and_then(Pouch::kind_info).unwrap_or(&self.info)
    }
    pub fn defindex(&self) -> i32 {
        self.shown().defindex
    }
    pub fn slot(&self) -> usize {
        self.info.slot as usize
    }
    pub fn classname(&self) -> String {
        self.pouch().map_or_else(|| self.info.name.clone(), |p| format!("weapon_{}", p.kind().name()))
    }

    pub fn max_speed(&self) -> f64 {
        if self.is_pouch() {
            self.shown().max_speed
        } else if self.zoom_level > 0 {
            self.info.max_speed_alt
        } else {
            self.info.max_speed
        }
    }

    /// A full clip and reserve.
    pub fn fill(&mut self) {
        self.clip = self.info.clip_size;
        self.reserve = self.info.reserve_max;
    }

    pub fn can_deploy(&self) -> bool {
        self.pouch().is_none_or(|p| p.total() > 0)
    }

    pub fn deploy(&mut self, t: f64) {
        let ready = t + self.info.deploy_time;
        if let Some(p) = self.pouch_mut() {
            p.idle();
        }
        self.next_primary_attack = js::max(self.next_primary_attack, ready);
        self.next_secondary_attack = js::max(self.next_secondary_attack, ready);
        self.time_weapon_idle = ready;
        self.deployed_at = t;
        self.put_away();
        self.fired = false;
        self.set_activity(VM_DRAW);
    }

    pub fn can_holster(&self) -> bool {
        self.pouch().is_none_or(|p| !p.pin_pulled())
    }

    pub fn holster(&mut self) {
        if let Kind::C4 { arm_started_at } = &mut self.kind {
            *arm_started_at = -1.0;
        }
        self.put_away();
    }

    pub fn on_owner_death(&mut self) {
        self.holster();
    }

    fn put_away(&mut self) {
        self.in_reload = false;
        self.reload_mode = RELOAD_IDLE;
        self.zoom_level = 0;
        self.resume_zoom = 0;
    }

    fn set_activity(&mut self, act: i32) {
        self.vm_activity = act;
        self.vm_activity_seq = (self.vm_activity_seq + 1) & 255;
    }

    /// One field of `NET_CS_WEAPON`; `owner` is −1 on the ground.
    pub fn net_field(&self, owner: i32, name: &str) -> NetValue {
        let n = NetValue::Num;
        let int = |v: i32| NetValue::Num(f64::from(v));
        match name {
            "defindex" => int(self.defindex()),
            "slot" => int(self.info.slot),
            "owner" => int(owner),
            "clip" => int(self.clip),
            "reserve" => int(self.reserve),
            "nextPrimaryAttack" => n(self.next_primary_attack),
            "nextSecondaryAttack" => n(self.next_secondary_attack),
            "timeWeaponIdle" => n(self.time_weapon_idle),
            "inReload" => NetValue::Bool(self.in_reload),
            "reloadMode" => int(self.reload_mode),
            "deployedAt" => n(self.deployed_at),
            "lastFireTime" => n(self.last_fire_time),
            "recoilIndex" => n(self.recoil_index),
            "accuracyPenalty" => n(self.accuracy_penalty),
            "zoomLevel" => int(self.zoom_level),
            "zoomChangedAt" => n(self.zoom_changed_at),
            "resumeZoom" => int(self.resume_zoom),
            "swing" => int(self.swing),
            "fired" => NetValue::Bool(self.fired),
            "vmActivity" => int(self.vm_activity),
            "vmActivitySeq" => int(self.vm_activity_seq),
            "aux0" => n(if let Kind::C4 { arm_started_at } = self.kind { arm_started_at } else { 0.0 }),
            _ => n(self.pouch().map_or(0.0, |p| p.net_field(name))),
        }
    }

    /// Takes a record's state back (a predicting client).
    pub fn read_net(&mut self, field: &dyn Fn(&str) -> NetValue) {
        let n = |k: &str| field(k).num();
        let int = |k: &str| field(k).num() as i32;
        let flag = |k: &str| field(k) == NetValue::Bool(true);
        self.clip = int("clip");
        self.reserve = int("reserve");
        self.next_primary_attack = n("nextPrimaryAttack");
        self.next_secondary_attack = n("nextSecondaryAttack");
        self.time_weapon_idle = n("timeWeaponIdle");
        self.in_reload = flag("inReload");
        self.reload_mode = int("reloadMode");
        self.deployed_at = n("deployedAt");
        self.last_fire_time = n("lastFireTime");
        self.recoil_index = n("recoilIndex");
        self.accuracy_penalty = n("accuracyPenalty");
        self.zoom_level = int("zoomLevel");
        self.zoom_changed_at = n("zoomChangedAt");
        self.resume_zoom = int("resumeZoom");
        self.swing = int("swing");
        self.fired = flag("fired");
        self.vm_activity = int("vmActivity");
        self.vm_activity_seq = int("vmActivitySeq");
        match &mut self.kind {
            Kind::Grenades(p) => p.read_net(&n),
            Kind::C4 { arm_started_at } => *arm_started_at = n("aux0"),
            _ => {}
        }
    }
}

/// Runs the active weapon for one command.
pub fn item_post_frame(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let Some(mut x) = cs_player_mut(w, id).and_then(|p| p.weapons[slot].take()) else { return };
    let after = match x.kind {
        Kind::Gun(_) => gun::frame(&mut x, w, rules, id, cmd),
        Kind::Knife => knife::frame(&mut x, w, rules, id, cmd),
        Kind::Grenades(_) => grenades::frame(&mut x, w, rules, id, cmd),
        Kind::C4 { .. } => c4::frame(&mut x, w, rules, id, cmd),
    };
    let Some(p) = cs_player_mut(w, id) else { return };
    if p.weapons[slot].is_none() {
        p.weapons[slot] = Some(x);
    }
    match after {
        After::Nothing => {}
        After::SwitchAway => player::switch_away_from_empty_slot(w, id),
        After::Planted => c4::leave_hand(w, rules, id, slot),
    }
}

/// A sound the owner's own client plays by itself, so it is not sent back to them.
fn owner_sound(w: &mut World, id: i32, name: &str, channel: i32) {
    if name.is_empty() {
        return;
    }
    let bot = cs_player(w, id).is_some_and(|p| p.is_bot);
    let mut sound = SoundEvent { name: name.to_string(), entity: id, channel, ..Default::default() };
    sound.recipients.not_to = (!bot).then_some(id);
    w.emit_sound(sound);
}

fn weapon_sound(w: &mut World, id: i32, name: &str) {
    owner_sound(w, id, name, CHAN_WEAPON);
}
