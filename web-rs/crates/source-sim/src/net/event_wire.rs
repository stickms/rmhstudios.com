//! A [`SimEvent`] as the wire has it: the TypeScript object's type and keys.

use super::event_codec::{Value, WireEvent};
use crate::events::*;

struct Build(WireEvent);

impl Build {
    fn new(kind: &str) -> Self {
        Self(WireEvent::new(kind))
    }
    fn put(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.0.fields.push((key.to_owned(), value.into()));
        self
    }
    fn opt<T: Into<Value>>(self, key: &str, value: Option<T>) -> Self {
        match value {
            Some(v) => self.put(key, v),
            None => self,
        }
    }
    fn to(self, r: Recipients) -> Self {
        self.opt("to", r.to).opt("notTo", r.not_to).opt("team", r.team)
    }
}

fn ints(list: &[i32]) -> Value {
    Value::Array(list.iter().map(|&n| Value::from(n)).collect())
}

fn kind_name(kind: EffectKind) -> &'static str {
    match kind {
        EffectKind::Particle => "particle",
        EffectKind::Tracer => "tracer",
        EffectKind::Explosion => "explosion",
        EffectKind::Impact => "impact",
        EffectKind::Blood => "blood",
        EffectKind::Decal => "decal",
        EffectKind::MuzzleFlash => "muzzleflash",
        EffectKind::Ragdoll => "ragdoll",
        EffectKind::Gibs => "gibs",
        EffectKind::CritText => "crittext",
        EffectKind::Beam => "beam",
        EffectKind::Shake => "shake",
        EffectKind::Spark => "spark",
        EffectKind::Fade => "fade",
    }
}

impl From<&SimEvent> for WireEvent {
    fn from(event: &SimEvent) -> WireEvent {
        let b = match event {
            SimEvent::Sound(e) => Build::new("sound")
                .put("name", e.name.as_str())
                // A sound of no entity goes without the key, as `emitSound` leaves it out.
                .opt("entity", (e.entity != 0).then_some(e.entity))
                .opt("pos", e.pos)
                .opt("volume", e.volume)
                .opt("pitch", e.pitch)
                .put("channel", e.channel)
                .opt("stop", e.stop.then_some(true))
                .opt("soundlevel", e.soundlevel)
                .to(e.recipients),
            SimEvent::Effect(e) => Build::new("effect")
                .put("kind", kind_name(e.kind))
                .opt("system", e.system.as_deref())
                .put("pos", e.pos)
                .opt("normal", e.normal)
                .opt("start", e.start)
                .opt("end", e.end)
                .opt("angles", e.angles)
                .opt("entity", e.entity)
                .opt("attachment", e.attachment.as_deref())
                // `team` is data for an effect, so a recipient's team has nowhere to go.
                .opt("team", e.team)
                .opt("value", e.value)
                .opt("material", e.material.as_deref())
                .opt("force", e.force)
                .opt("to", e.recipients.to)
                .opt("notTo", e.recipients.not_to),
            SimEvent::Death(e) => Build::new("death")
                .put("victim", e.victim)
                .put("attacker", e.attacker)
                .put("assister", e.assister)
                .put("inflictor", e.inflictor)
                .put("weapon", e.weapon.as_str())
                .put("weaponDefIndex", e.weapon_def_index)
                .put("crit", e.crit)
                .put("customKill", e.custom_kill)
                .put("damageType", f64::from(e.damage_type))
                .put("deathFlags", f64::from(e.death_flags))
                .put("victimClass", e.victim_class)
                .put("gib", e.gib)
                .put("burning", e.burning),
            SimEvent::Damage(e) => Build::new("damage")
                .put("victim", e.victim)
                .put("attacker", e.attacker)
                .put("amount", e.amount)
                .put("health", e.health)
                .put("crit", e.crit)
                .put("customKill", e.custom_kill)
                .put("pos", e.pos)
                .to(e.recipients),
            &SimEvent::Healed { patient, healer, amount } => {
                Build::new("healed").put("patient", patient).put("healer", healer).put("amount", amount)
            }
            SimEvent::Hud(e) => Build::new("hud")
                .put("kind", e.kind)
                .put("key", e.key.as_str())
                .opt(
                    "params",
                    (!e.params.is_empty())
                        .then(|| Value::Array(e.params.iter().map(|p| Value::from(p.as_str())).collect())),
                )
                .opt("holdTime", e.hold_time)
                .to(e.recipients),
            SimEvent::Chat(e) => Build::new("chat").put("from", e.from).put("text", e.text.as_str()).to(e.recipients),
            SimEvent::Capture(e) => Build::new("capture")
                .put("kind", e.kind)
                .put("point", e.point)
                .put("pointName", e.point_name.as_str())
                .put("team", e.team)
                .put("cappers", ints(&e.cappers)),
            SimEvent::Flag(e) => {
                Build::new("flag").put("kind", e.kind).put("player", e.player).put("team", e.team).put("flag", e.flag)
            }
            SimEvent::Round(e) => Build::new("round")
                .put("kind", e.kind)
                .put("state", e.state)
                .opt("team", e.team)
                .opt("reason", e.reason)
                .opt("fullRound", e.full_round)
                .opt("time", e.time),
            SimEvent::Voice { player, line } => Build::new("voice").put("player", *player).put("line", line.as_str()),
            &SimEvent::Spawn { player, team, class } => {
                Build::new("spawn").put("player", player).put("team", team).put("cls", class)
            }
            &SimEvent::Team { player, team, old_team } => {
                Build::new("team").put("player", player).put("team", team).put("oldTeam", old_team)
            }
            SimEvent::Object(e) => Build::new("object")
                .put("kind", e.kind)
                .put("object", e.object)
                .put("objectType", e.object_type)
                .put("owner", e.owner)
                .opt("attacker", e.attacker)
                .opt("assister", e.assister)
                .opt("weapon", e.weapon.as_deref()),
            &SimEvent::Teleport { player, yaw } => Build::new("teleport").put("player", player).opt("yaw", yaw),
            SimEvent::Pickup { player, item } => Build::new("pickup").put("player", *player).put("item", item.as_str()),
            SimEvent::Loadout(e) => Build::new("loadout")
                .put("player", e.player)
                .put("cls", e.class)
                .put("status", e.status)
                .opt("reason", e.reason.as_deref())
                .to(e.recipients),
            SimEvent::Console(e) => Build::new("console")
                .put("text", e.text.as_str())
                .put("level", e.level)
                .opt("setang", e.setang)
                .to(e.recipients),
            SimEvent::Cvar { name, value } => {
                Build::new("cvar").put("name", name.as_str()).put("value", value.as_str())
            }
            SimEvent::Other(e) => return (**e).clone(),
        };
        b.0
    }
}
