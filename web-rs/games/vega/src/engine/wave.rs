//! Composing a wave (`WaveManager.ts`), the same for a seed and a wave number.

use kit::js::mulberry32;
use serde::{Deserialize, Serialize};

use super::data::{EnemyType, RULES, enemy};

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Spawn {
    /// Seconds after the wave starts.
    pub at: f64,
    pub r#type: EnemyType,
    pub lane: usize,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Plan {
    pub wave: i32,
    pub spawns: Vec<Spawn>,
    /// Time of the last spawn, seconds.
    pub duration: f64,
    pub boss: Option<EnemyType>,
    /// Specimens catalogued for the first time in this wave.
    pub introduces: Vec<EnemyType>,
}

pub fn boss_for(wave: i32) -> Option<EnemyType> {
    if wave % RULES.boss_every != 0 {
        return None;
    }
    let cycle = RULES.boss_cycle.0;
    usize::try_from(wave / RULES.boss_every - 1).ok().map(|i| cycle[i % cycle.len()])
}

pub fn budget(wave: i32) -> f64 {
    (RULES.waves.budget_base + RULES.waves.budget_per_wave * f64::from(wave) + 0.5).floor()
}

fn introduced_at(of: EnemyType) -> Option<i32> {
    RULES.introduced.iter().find(|(t, _)| *t == of).map(|(_, at)| *at)
}

/// The regular specimens available by `wave`.
fn pool(wave: i32) -> Vec<EnemyType> {
    RULES
        .enemies
        .iter()
        .filter(|def| def.boss != Some(true) && def.threat > 0.0 && introduced_at(def.is).is_some_and(|at| at <= wave))
        .map(|def| def.is)
        .collect()
}

pub fn compose(wave: i32, lanes: usize, seed: i64) -> Plan {
    // `(seed * 7919 + wave * 104729) | 0`
    let mut dice = seed.wrapping_mul(7919).wrapping_add(i64::from(wave) * 104_729) as i32;
    let introduces: Vec<EnemyType> = RULES.introduced.iter().filter(|(_, at)| *at == wave).map(|(t, _)| *t).collect();
    let boss = boss_for(wave);
    let mut budget = budget(wave) * if boss.is_some() { 0.55 } else { 1.0 };
    let mut groups: Vec<(EnemyType, u32)> = Vec::new();

    if let Some(&lead) = introduces.iter().find(|&&t| enemy(t).boss != Some(true)) {
        let count = 3.0_f64.max(((budget * 0.5) / enemy(lead).threat).floor());
        groups.push((lead, count as u32));
        budget -= count * enemy(lead).threat;
    }

    let pool = pool(wave);
    // Newer specimens weigh more, so each wave leans on what the player has just met.
    let weight = |t: EnemyType| 1.0 + f64::from(introduced_at(t).unwrap_or(1)) / 8.0;
    let total = pool.iter().fold(0.0, |s, &t| s + weight(t));
    let mut guard = 0;
    while budget >= 1.0 && guard < 200 {
        guard += 1;
        let mut r = mulberry32(&mut dice) * total;
        let mut kind = pool[0];
        for &t in &pool {
            r -= weight(t);
            if r <= 0.0 {
                kind = t;
                break;
            }
        }
        let threat = enemy(kind).threat;
        if threat > budget {
            // What is left is too little for this pick: spend it on Anxiety and stop.
            if budget >= 1.0 {
                groups.push((EnemyType::Anxiety, budget.floor() as u32));
            }
            break;
        }
        let max = 1.0_f64.max((budget / threat).floor());
        let count = max.min(2.0 + (mulberry32(&mut dice) * 6.0).floor());
        groups.push((kind, count as u32));
        budget -= count * threat;
    }

    let mut spawns = Vec::new();
    let mut t = 0.0;
    for (gi, &(kind, count)) in groups.iter().enumerate() {
        let lane = if lanes > 1 { gi % lanes } else { 0 };
        let gap = if enemy(kind).speed >= 1.6 { RULES.waves.gap * 0.7 } else { RULES.waves.gap };
        for _ in 0..count {
            spawns.push(Spawn { at: t, r#type: kind, lane });
            t += gap;
        }
        t += RULES.waves.group_gap - gap;
    }

    if let Some(boss) = boss {
        // The boss walks in after its escort.
        let bosses = if wave > RULES.waves.goal + 5 { 2 } else { 1 };
        for i in 0..bosses {
            spawns.push(Spawn {
                at: t + 1.0 + (i * 4) as f64,
                r#type: boss,
                lane: if lanes > 1 { i % lanes } else { 0 },
            });
        }
    }

    // Already in order but for nothing: a stable sort by time, as the TypeScript's.
    for i in 1..spawns.len() {
        let mut at = i;
        while at > 0 && spawns[at - 1].at > spawns[at].at {
            spawns.swap(at - 1, at);
            at -= 1;
        }
    }
    let duration = spawns.last().map_or(0.0, |s| s.at);
    Plan { wave, spawns, duration, boss, introduces }
}
