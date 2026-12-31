//! `game/ai.ts`: the computer's command for one fighter and one tick.

use super::fighter::{FIGHTER_RADIUS, Fighter, Input, RANGE_SCALE, State};
use super::maths::hypot;
use super::{Punch, punch_def};

/// What the computer remembers of a fighter.
#[derive(Clone, Debug)]
pub struct Memory {
    attack_cd: i32,
    decision_cd: i32,
    strafe: f64,
    block_cd: i32,
    combo: Vec<Punch>,
}

const STARTERS: [&[Punch]; 6] = [
    &[Punch::Jab, Punch::Cross],
    &[Punch::Jab, Punch::Jab, Punch::Cross],
    &[Punch::Jab, Punch::Cross, Punch::Hook],
    &[Punch::Cross, Punch::Hook, Punch::Uppercut],
    &[Punch::Hook],
    &[Punch::Uppercut],
];

/// `target` is what the other fighter is now: its place and what it does.
pub fn command(f: &mut Fighter, target: Option<(f64, f64, State)>, diff: f64, rand: &mut dyn FnMut() -> f64) -> Input {
    let jab_reach = punch_def(Punch::Jab).range * RANGE_SCALE + FIGHTER_RADIUS * 2.0;
    let mut cmd = Input::default();
    let (x, z, state, stamina) = (f.x, f.z, f.state, f.stamina);
    let m = f.memory.get_or_insert_with(|| Memory {
        attack_cd: 30,
        decision_cd: 0,
        strafe: 0.0,
        block_cd: 0,
        combo: Vec::new(),
    });
    m.attack_cd -= i32::from(m.attack_cd > 0);
    m.decision_cd -= i32::from(m.decision_cd > 0);
    m.block_cd -= i32::from(m.block_cd > 0);
    let Some((tx, tz, doing)) = target else { return cmd };

    let (dx, dz) = (tx - x, tz - z);
    let dist = hypot(dx, dz);
    let dist = if dist == 0.0 { 1.0 } else { dist };
    let (nx, nz) = (dx / dist, dz / dist);
    let (px, pz) = (-nz, nx);

    // Block a punch that is coming.
    let threatened = doing == State::Punching && dist < jab_reach * 1.25;
    if m.block_cd > 0 || (threatened && rand() < 0.25 + diff * 0.55) {
        if m.block_cd <= 0 {
            m.block_cd = 8 + (diff * 14.0).floor() as i32;
        }
        cmd.block = true;
        cmd.move_x = -nx * 0.5;
        cmd.move_z = -nz * 0.5;
        return cmd;
    }

    if m.decision_cd <= 0 {
        m.decision_cd = 24 + (rand() * 36.0).floor() as i32;
        m.strafe = if rand() < 0.5 {
            0.0
        } else if rand() < 0.5 {
            -1.0
        } else {
            1.0
        };
    }

    let engage = jab_reach * 0.85;
    if dist > engage * 1.1 {
        let approach = 0.7 + diff * 0.3;
        cmd.move_x = nx * approach + px * m.strafe * 0.4;
        cmd.move_z = nz * approach + pz * m.strafe * 0.4;
    } else if dist < engage * 0.6 {
        cmd.move_x = -nx * 0.4 + px * m.strafe * 0.5;
        cmd.move_z = -nz * 0.4 + pz * m.strafe * 0.5;
    } else {
        cmd.move_x = px * m.strafe * 0.6;
        cmd.move_z = pz * m.strafe * 0.6;
    }

    let can_attack = matches!(state, State::Idle | State::Walking) && m.attack_cd <= 0;
    if dist <= jab_reach && can_attack && stamina > punch_def(Punch::Cross).stamina_cost {
        let punch = if !m.combo.is_empty() {
            m.combo.remove(0)
        } else if rand() < 0.55 + diff * 0.3 {
            let starter = STARTERS[(rand() * STARTERS.len() as f64).floor() as usize];
            m.combo = starter[1..].to_vec();
            starter[0]
        } else {
            Punch::Jab
        };
        cmd.move_x = 0.0;
        cmd.move_z = 0.0;
        cmd.punch = Some(punch);
        m.attack_cd = if m.combo.is_empty() { 18 + ((1.0 - diff) * 28.0).floor() as i32 } else { 8 };
    }
    cmd
}
