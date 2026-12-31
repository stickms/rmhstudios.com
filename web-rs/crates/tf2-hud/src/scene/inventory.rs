//! Where the cells of a backpack page stand. The game makes them as it runs: the file has one to take the size from
//! (`modelpanels_kv`), where they begin and how far apart they are. It is near to the game's own sums, not the same.

use super::Scene;
use super::files::{Read, read_cached};
use crate::cond::Env;
use crate::js::same;
use crate::layout::{Rect, scaled};
use crate::props::{Props, Reading};

pub const BACKPACK_COLUMNS: usize = 10;
pub const BACKPACK_ROWS: usize = 5;

/// Row by row, or none on a page without a backpack.
pub fn backpack_cells(scene: &Scene, read: Read, env: Env) -> Vec<Rect> {
    cells(scene, read, env).unwrap_or_default()
}

fn cells(scene: &Scene, read: Read, env: Env) -> Option<Vec<Rect>> {
    let is_file = |path: &str| path.rsplit('/').next().is_some_and(|name| same(name, "backpackpanel.res"));
    let panel = scene
        .nodes
        .iter()
        .find(|panel| panel.key_path.last().is_some_and(|key| key == "backpack_panel") && is_file(&panel.file))?;
    let doc = read_cached(read(&panel.file)?);
    let entry = doc.at(&panel.key_path)?;
    let reading = Reading { env, minmode: false };
    let props = Props::of(entry, reading);
    let cell = Props::of(entry.child("modelpanels_kv")?, reading);

    let scale = scene.screen.scale();
    let sized = |props: &Props, key, usual| scaled(props.num(key, usual), scale);
    let (w, h) = (sized(&cell, "wide", 54.0), sized(&cell, "tall", 42.0));
    let x = panel.rect.x + (panel.rect.w / 2.0).trunc() + sized(&props, "item_backpack_offcenter_x", -288.0);
    let y = panel.rect.y + sized(&props, "item_ypos", 60.0);
    let (dx, dy) = (w + sized(&props, "item_backpack_xdelta", 4.0), h + sized(&props, "item_backpack_ydelta", 3.0));
    let at =
        |i: usize| Rect { x: x + (i % BACKPACK_COLUMNS) as f64 * dx, y: y + (i / BACKPACK_COLUMNS) as f64 * dy, w, h };
    Some((0..BACKPACK_COLUMNS * BACKPACK_ROWS).map(at).collect())
}
