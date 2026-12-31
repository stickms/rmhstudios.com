//! `engine/interpolation.ts`. Render only: blends each thing between where it was before the last step and where it is.
//! The TypeScript keys by object; here by entity id, and hitboxes and auras, which have none, by place in their list.

use std::collections::HashMap;

use super::types::GameWorld;

/// A longer move in one step is a placing, not a move.
const TELEPORT_PX: f64 = 48.0;
/// Keys for what has no id lie above every id.
const HITBOX: u64 = 1 << 32;
const AURA: u64 = 2 << 32;

#[derive(Clone, Debug, Default)]
pub struct RenderInterpolator {
    /// Positions before the last step.
    pub previous: HashMap<u64, (f64, f64)>,
    /// The true positions of what is blended now.
    pub saved: Vec<(u64, f64, f64)>,
}

/// Every drawn position of the world, with its key.
fn each(world: &mut GameWorld, mut f: impl FnMut(u64, &mut f64, &mut f64)) {
    let p = &mut world.player;
    f(u64::from(p.id), &mut p.x, &mut p.y);
    for e in &mut world.enemies {
        f(u64::from(e.id), &mut e.x, &mut e.y);
    }
    for e in world.projectiles.iter_mut().chain(&mut world.pools) {
        f(u64::from(e.id), &mut e.x, &mut e.y);
    }
    for e in &mut world.pickups {
        f(u64::from(e.id), &mut e.x, &mut e.y);
    }
    for e in &mut world.particles {
        f(u64::from(e.id), &mut e.x, &mut e.y);
    }
    for (i, e) in world.melee_hitboxes.iter_mut().enumerate() {
        f(HITBOX + i as u64, &mut e.x, &mut e.y);
    }
    for (i, e) in world.auras.iter_mut().enumerate() {
        f(AURA + i as u64, &mut e.x, &mut e.y);
    }
    for e in &mut world.summons {
        f(u64::from(e.id), &mut e.x, &mut e.y);
    }
}

impl RenderInterpolator {
    /// Call before every fixed step. (`&GameWorld`, so the positions are read one list at a time.)
    pub fn capture(&mut self, world: &GameWorld) {
        self.previous.clear();
        let mut put = |key: u64, x: f64, y: f64| {
            self.previous.insert(key, (x, y));
        };
        put(u64::from(world.player.id), world.player.x, world.player.y);
        world.enemies.iter().for_each(|e| put(u64::from(e.id), e.x, e.y));
        world.projectiles.iter().chain(&world.pools).for_each(|e| put(u64::from(e.id), e.x, e.y));
        world.pickups.iter().for_each(|e| put(u64::from(e.id), e.x, e.y));
        world.particles.iter().for_each(|e| put(u64::from(e.id), e.x, e.y));
        world.melee_hitboxes.iter().enumerate().for_each(|(i, e)| put(HITBOX + i as u64, e.x, e.y));
        world.auras.iter().enumerate().for_each(|(i, e)| put(AURA + i as u64, e.x, e.y));
        world.summons.iter().for_each(|e| put(u64::from(e.id), e.x, e.y));
    }

    /// Must be paired with [`RenderInterpolator::restore`].
    pub fn apply(&mut self, world: &mut GameWorld, alpha: f64) {
        let a = alpha.clamp(0.0, 1.0);
        let (previous, saved) = (&self.previous, &mut self.saved);
        each(world, |key, x, y| {
            let Some(&(px, py)) = previous.get(&key) else { return };
            let (dx, dy) = (*x - px, *y - py);
            if (dx == 0.0 && dy == 0.0) || dx * dx + dy * dy > TELEPORT_PX * TELEPORT_PX {
                return;
            }
            saved.push((key, *x, *y));
            *x = px + dx * a;
            *y = py + dy * a;
        });
    }

    pub fn restore(&mut self, world: &mut GameWorld) {
        // Nothing is removed between `apply` and here, so the walk meets them in the same order.
        let saved = std::mem::take(&mut self.saved);
        let mut next = 0;
        each(world, |key, x, y| {
            if let Some(&(had, sx, sy)) = saved.get(next)
                && had == key
            {
                *x = sx;
                *y = sy;
                next += 1;
            }
        });
        self.saved = saved;
        self.saved.clear();
    }
}
