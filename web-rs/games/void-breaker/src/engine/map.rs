//! Obstacles and what runs into them (`engine/mapSystem.ts`).

use super::tables::{MapDef, ObstacleDef, ObstacleKind};

#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub def: &'static ObstacleDef,
    pub id: usize,
    pub hp: f64,
    pub active: bool,
}

impl Obstacle {
    fn solid(&self) -> bool {
        self.active && !matches!(self.def.kind, ObstacleKind::Hazard | ObstacleKind::Billboard)
    }

    pub fn overlaps(&self, cx: f64, cy: f64, cr: f64) -> bool {
        let ObstacleDef { x, y, w, h, .. } = *self.def;
        circle_overlaps(cx, cy, cr, x, y, w, h)
    }
}

pub fn build(map: &'static MapDef) -> Vec<Obstacle> {
    map.obstacles.iter().enumerate().map(|(id, def)| Obstacle { def, id, hp: def.hp, active: true }).collect()
}

pub fn circle_overlaps(cx: f64, cy: f64, cr: f64, ox: f64, oy: f64, ow: f64, oh: f64) -> bool {
    let near_x = ox.max((ox + ow).min(cx));
    let near_y = oy.max((oy + oh).min(cy));
    let (dx, dy) = (cx - near_x, cy - near_y);
    dx * dx + dy * dy < cr * cr
}

/// Pushes a circle out of everything solid.
pub fn resolve(cx: f64, cy: f64, cr: f64, obstacles: &[Obstacle]) -> (f64, f64) {
    let (mut x, mut y) = (cx, cy);
    for o in obstacles.iter().filter(|o| o.solid()) {
        if !o.overlaps(x, y, cr) {
            continue;
        }
        let def = o.def;
        let near_x = def.x.max((def.x + def.w).min(x));
        let near_y = def.y.max((def.y + def.h).min(y));
        let (dx, dy) = (x - near_x, y - near_y);
        let dist = (dx * dx + dy * dy).sqrt();
        if dist < 0.001 {
            x = def.x + def.w + cr;
            continue;
        }
        let overlap = cr - dist;
        x += (dx / dist) * overlap;
        y += (dy / dist) * overlap;
    }
    (x, y)
}

/// The way to a target, turned aside from what stands before it.
pub fn steer(ex: f64, ey: f64, er: f64, tx: f64, ty: f64, obstacles: &[Obstacle]) -> (f64, f64) {
    let (dx, dy) = (tx - ex, ty - ey);
    let len = (dx * dx + dy * dy).sqrt();
    if len == 0.0 {
        return (0.0, 0.0);
    }
    let (mut nx, mut ny) = (dx / len, dy / len);
    let lookahead = 70.0;
    let (lx, ly) = (ex + nx * lookahead, ey + ny * lookahead);
    for o in obstacles.iter().filter(|o| o.solid()) {
        if !o.overlaps(lx, ly, er + 12.0) {
            continue;
        }
        let left = (-ny, nx);
        let right = (ny, -nx);
        let test = (ex + left.0 * lookahead, ey + left.1 * lookahead);
        let clear = !obstacles.iter().any(|oo| oo.solid() && oo.overlaps(test.0, test.1, er + 12.0));
        let perp = if clear { left } else { right };
        nx = nx * 0.3 + perp.0 * 0.7;
        ny = ny * 0.3 + perp.1 * 0.7;
        break;
    }
    (nx, ny)
}
