//! An event off the wire as the simulation says it, for those kinds that Counter-Strike sends and the page hears. What
//! is of another kind, or has not what it needs, stays as it came.

use source_play::client::PrintLevel;
use source_sim::events::*;
use source_sim::net::event_codec::{Value, WireEvent};

struct Of<'a>(&'a WireEvent);

impl Of<'_> {
    fn num(&self, key: &str) -> Option<f64> {
        match self.0.get(key)? {
            Value::Num(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
    fn int(&self, key: &str) -> Option<i32> {
        self.num(key).map(|n| n as i32)
    }
    fn whole(&self, key: &str) -> i32 {
        self.int(key).unwrap_or(0)
    }
    fn is(&self, key: &str) -> bool {
        self.0.get(key) == Some(&Value::Bool(true))
    }
    fn text(&self, key: &str) -> Option<String> {
        match self.0.get(key)? {
            Value::Str(s) => Some(s.clone()),
            _ => None,
        }
    }
    fn vec(&self, key: &str) -> Option<source_sim::Vec3> {
        match self.0.get(key)? {
            Value::Vec(v) => Some(*v),
            _ => None,
        }
    }
}

fn effect_kind(word: &str) -> Option<EffectKind> {
    Some(match word {
        "particle" => EffectKind::Particle,
        "tracer" => EffectKind::Tracer,
        "explosion" => EffectKind::Explosion,
        "impact" => EffectKind::Impact,
        "blood" => EffectKind::Blood,
        "decal" => EffectKind::Decal,
        "muzzleflash" => EffectKind::MuzzleFlash,
        "ragdoll" => EffectKind::Ragdoll,
        "gibs" => EffectKind::Gibs,
        "crittext" => EffectKind::CritText,
        "beam" => EffectKind::Beam,
        "shake" => EffectKind::Shake,
        "spark" => EffectKind::Spark,
        "fade" => EffectKind::Fade,
        _ => return None,
    })
}

fn known(it: &Of) -> Option<SimEvent> {
    let none = Recipients::default;
    Some(match it.0.kind.as_str() {
        "sound" => SimEvent::Sound(SoundEvent {
            recipients: none(),
            name: it.text("name")?,
            entity: it.whole("entity"),
            pos: it.vec("pos"),
            volume: it.num("volume"),
            pitch: it.num("pitch"),
            channel: it.whole("channel"),
            stop: it.is("stop"),
            soundlevel: it.num("soundlevel"),
        }),
        "effect" => SimEvent::Effect(EffectEvent {
            recipients: none(),
            kind: effect_kind(&it.text("kind")?)?,
            system: it.text("system"),
            pos: it.vec("pos")?,
            normal: it.vec("normal"),
            start: it.vec("start"),
            end: it.vec("end"),
            angles: it.vec("angles"),
            entity: it.int("entity"),
            attachment: it.text("attachment"),
            team: it.int("team"),
            value: it.num("value"),
            material: it.text("material"),
            force: it.vec("force"),
        }),
        "death" => SimEvent::Death(DeathEvent {
            victim: it.int("victim")?,
            attacker: it.whole("attacker"),
            assister: it.whole("assister"),
            inflictor: it.whole("inflictor"),
            weapon: it.text("weapon").unwrap_or_default(),
            weapon_def_index: it.int("weaponDefIndex").unwrap_or(-1),
            crit: it.whole("crit"),
            custom_kill: it.whole("customKill"),
            damage_type: it.num("damageType").unwrap_or(0.0) as u32,
            death_flags: it.num("deathFlags").unwrap_or(0.0) as u32,
            victim_class: it.whole("victimClass"),
            gib: it.is("gib"),
            burning: it.is("burning"),
        }),
        "damage" => SimEvent::Damage(DamageEvent {
            recipients: none(),
            victim: it.int("victim")?,
            attacker: it.whole("attacker"),
            amount: it.num("amount")?,
            health: it.num("health")?,
            crit: it.whole("crit"),
            custom_kill: it.whole("customKill"),
            pos: it.vec("pos")?,
        }),
        "spawn" => SimEvent::Spawn { player: it.int("player")?, team: it.whole("team"), class: it.whole("cls") },
        "team" => SimEvent::Team { player: it.int("player")?, team: it.whole("team"), old_team: it.whole("oldTeam") },
        "teleport" => SimEvent::Teleport { player: it.int("player")?, yaw: it.num("yaw") },
        "cvar" => SimEvent::Cvar { name: it.text("name")?, value: it.text("value")? },
        "round" => {
            let kind = it.text("kind")?;
            let all =
                ["state", "start", "active", "setup_finished", "win", "stalemate", "overtime", "game_over", "timer"];
            SimEvent::Round(RoundEvent {
                kind: all.into_iter().find(|one| *one == kind)?,
                state: it.whole("state"),
                team: it.int("team"),
                reason: it.int("reason"),
                full_round: it.0.get("fullRound").map(|full| *full == Value::Bool(true)),
                time: it.num("time"),
            })
        }
        _ => return None,
    })
}

/// A line of the match's console, and where it turns the view.
pub fn printed(event: &WireEvent) -> Option<(String, PrintLevel, Option<source_sim::Vec3>)> {
    let it = Of(event);
    let level = match it.whole("level") {
        1 => PrintLevel::Warn,
        2 => PrintLevel::Error,
        3 => PrintLevel::Success,
        _ => PrintLevel::Info,
    };
    (event.kind == "console").then(|| (it.text("text").unwrap_or_default(), level, it.vec("setang")))
}

pub fn read(event: &WireEvent) -> SimEvent {
    known(&Of(event)).unwrap_or_else(|| SimEvent::Other(Box::new(event.clone())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use source_sim::Vec3;

    #[test]
    fn what_is_sent_is_read_again() {
        let sound = SoundEvent { name: "Weapon_AK47.Single".into(), entity: 3, channel: 1, ..SoundEvent::default() };
        let effect = EffectEvent {
            kind: EffectKind::Tracer,
            start: Some(Vec3::new(1.0, 2.0, 3.0)),
            entity: Some(2),
            ..EffectEvent::default()
        };
        let death = DeathEvent { victim: 2, attacker: 1, weapon: "ak47".into(), ..DeathEvent::default() };
        for event in [
            SimEvent::Sound(sound),
            SimEvent::Effect(effect),
            SimEvent::Death(death),
            SimEvent::Teleport { player: 1, yaw: Some(90.0) },
            SimEvent::Other(Box::new(WireEvent::new("cs_round").with("kind", "live"))),
        ] {
            assert_eq!(read(&WireEvent::from(&event)), event);
        }
        // One that lacks what it needs is nobody's.
        assert!(matches!(read(&WireEvent::new("death")), SimEvent::Other(_)));
    }
}
