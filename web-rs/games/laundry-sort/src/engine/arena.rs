//! The room: a shallow slab with a floor, four walls and four open bins, all of them boxes along the axes. The one in
//! front cannot be seen, and is what makes a finger on a flat screen a place in the room.

use super::data::{RULES, bin_center_x};

#[derive(Clone, Copy, Debug)]
pub struct Box3 {
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// How much of its speed along the surface a thing keeps at a touch.
    pub friction: f64,
}

impl Box3 {
    /// Whether a point is inside, with `pad` more on every side.
    pub fn holds(&self, x: f64, y: f64, z: f64, pad: f64) -> bool {
        x >= self.min[0] - pad
            && x <= self.max[0] + pad
            && y >= self.min[1] - pad
            && y <= self.max[1] + pad
            && z >= self.min[2] - pad
            && z <= self.max[2] + pad
    }
}

const WALL: f64 = 0.86;
/// It holds on, so that what lands there stays.
const FLOOR: f64 = 0.55;
/// Slippery, so that a garment slides in and does not hang on the rim.
const BIN: f64 = 0.92;
/// Of the walls nobody sees; only their inner side counts.
const SHELL: f64 = 1.5;
/// How high a bin's front is, of its height: the pile inside is to be seen.
pub const FRONT_LIP: f64 = 0.55;

pub struct Arena {
    pub boxes: Vec<Box3>,
    /// The inside of each bin, where a garment counts as sorted.
    pub bins: Vec<Box3>,
}

impl Arena {
    pub fn new() -> Self {
        let room = &RULES.arena;
        let (w, d, floor) = (room.half_width, room.half_depth, room.floor_y);
        let block = |x0, y0, z0, x1, y1, z1, friction| Box3 { min: [x0, y0, z0], max: [x1, y1, z1], friction };
        let mut boxes = vec![
            block(-w - SHELL, floor - SHELL, -d - SHELL, w + SHELL, floor, d + SHELL, FLOOR),
            block(-w - SHELL, floor - SHELL, -d - SHELL, -w, 20.0, d + SHELL, WALL),
            block(w, floor - SHELL, -d - SHELL, w + SHELL, 20.0, d + SHELL, WALL),
            block(-w - SHELL, floor - SHELL, -d - SHELL, w + SHELL, 20.0, -d, WALL),
            block(-w - SHELL, floor - SHELL, d, w + SHELL, 20.0, d + SHELL, WALL),
        ];
        let bin = &RULES.bin;
        let t = bin.wall_thickness;
        let mut bins = Vec::new();
        for i in 0..bin.count {
            let cx = bin_center_x(i);
            let (x0, x1) = (cx - bin.outer_width / 2.0, cx + bin.outer_width / 2.0);
            let (z0, z1) = (-(bin.depth / 2.0), bin.depth / 2.0);
            let y1 = floor + bin.height;
            boxes.push(block(x0, floor, z0, x1, floor + t, z1, BIN));
            boxes.push(block(x0, floor, z0, x0 + t, y1, z1, BIN));
            boxes.push(block(x1 - t, floor, z0, x1, y1, z1, BIN));
            boxes.push(block(x0, floor, z0, x1, y1, z0 + t, BIN));
            boxes.push(block(x0, floor, z1 - t, x1, floor + bin.height * FRONT_LIP, z1, BIN));
            bins.push(block(x0 + t, floor + t, z0 + t, x1 - t, y1, z1 - t, BIN));
        }
        Self { boxes, bins }
    }
}

impl Default for Arena {
    fn default() -> Self {
        Self::new()
    }
}
