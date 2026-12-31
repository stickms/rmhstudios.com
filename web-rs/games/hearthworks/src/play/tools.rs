//! What the armed tool does to a tile (`tools.ts`).

use super::store::{Store, Tool, me};
use crate::engine::city_cells::{cell_at, cell_road, cell_utility, cell_zone};
use crate::engine::helpers::in_bounds;
use crate::engine::ids::*;
use crate::engine::math::round;
use crate::engine::types::Command;

/// What a press does from above, and what Use does on foot.
pub fn apply_tool_at(store: &mut Store, x: i64, z: i64) {
    let (fx, fz) = (x as f64, z as f64);
    let player_id = me();
    let command = match store.tool {
        Tool::Build { building } => {
            Command::Place { player_id, kind: building.word().to_owned(), x: fx, z: fz, rot: None }
        }
        // Takes whatever stands here: a building first, then a utility, a road, a zone.
        Tool::Remove => {
            let world = &store.world;
            let built = world.buildings.iter().any(|b| b.x == x && b.z == z);
            let cell = cell_at(world, x, z);
            if built {
                Command::Remove { player_id, x: fx, z: fz }
            } else if cell_utility(cell).is_some() {
                Command::RemoveUtility { player_id, x: fx, z: fz }
            } else if cell_road(cell) {
                Command::RemoveRoad { player_id, x: fx, z: fz, x2: None, z2: None }
            } else if cell_zone(cell).is_some() {
                Command::Unzone { player_id, x: fx, z: fz, x2: None, z2: None }
            } else {
                Command::Remove { player_id, x: fx, z: fz }
            }
        }
        Tool::Road => Command::PlaceRoad { player_id, x: fx, z: fz, x2: None, z2: None },
        Tool::Zone { zone } => Command::Zone { player_id, zone, x: fx, z: fz, x2: None, z2: None },
        Tool::Utility { utility } => Command::PlaceUtility { player_id, kind: utility.word().to_owned(), x: fx, z: fz },
        Tool::Plant { crop } => Command::Plant { player_id, crop: crop.word().to_owned(), x: fx, z: fz },
        Tool::Harvest => Command::Harvest { player_id, x: fx, z: fz },
        Tool::Inspect | Tool::Hire => return,
    };
    store.dispatch(command);
}

/// The tile just in front of the feet of someone at (x, z) facing `yaw`.
pub fn tile_in_front(x: f64, z: f64, yaw: f64) -> (i64, i64) {
    (round(x + libm::sin(yaw) * 0.85) as i64, round(z + libm::cos(yaw) * 0.85) as i64)
}

/// "Do something here": pick, serve, collect; or the armed tool's job.
pub fn interact_at(store: &mut Store, x: i64, z: i64) {
    let (fx, fz) = (x as f64, z as f64);
    let player_id = me();
    match store.tool {
        Tool::Inspect => {
            let world = &store.world;
            let npc = world.npcs.iter().find(|n| {
                n.mode != CustomerMode::Leaving && round(n.mover.x) as i64 == x && round(n.mover.z) as i64 == z
            });
            let command = if let Some(npc) = npc {
                Command::Serve { player_id, npc_id: npc.id }
            } else if world.buildings.iter().find(|b| b.x == x && b.z == z).map(|b| b.kind)
                == Some(BuildingId::Harvester)
            {
                Command::Collect { player_id, x: fx, z: fz }
            } else if in_bounds(world, x, z) && world.terrain[(z * world.size + x) as usize] == TerrainKind::Forest {
                Command::Forage { player_id, x: fx, z: fz }
            } else {
                return;
            };
            store.dispatch(command);
        }
        Tool::Hire => store.dispatch(Command::Hire { player_id, x: fx, z: fz }),
        _ => apply_tool_at(store, x, z),
    }
}
