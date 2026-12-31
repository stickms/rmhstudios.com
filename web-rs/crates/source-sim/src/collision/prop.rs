//! Static prop collision inputs (world/prop-collision.ts): a model's convex hulls (from its .phy) and hull box (from
//! its .mdl), and the glue that adds every static prop of a BSP to a [`MapCollision`]. SOLID_NONE is skipped,
//! SOLID_BBOX takes the model's hull box, SOLID_VPHYSICS its collision model.

use super::map::{MapCollision, SOLID_NONE, StaticPropOptions};
use source_formats::bsp::BspFile;
use source_formats::fs::{AssetSource, normalize_game_path};
use source_formats::math::Vec3;
use source_formats::mdl::parse_mdl_header;
use source_formats::phy::parse_phy;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, Default)]
pub struct PropCollisionModel {
    /// Convex vertex sets in model space, xyz triples. Empty when the model has no .phy.
    pub hulls: Vec<Vec<f64>>,
    /// studiohdr_t hull_min and hull_max.
    pub mins: Vec3,
    pub maxs: Vec3,
    pub surface_prop: String,
    pub contents: u32,
}

/// A prop's collision data, or `None` when the .mdl is missing or unreadable.
pub fn load_prop_collision_model(fs: &dyn AssetSource, model_path: &str) -> Option<PropCollisionModel> {
    let path = normalize_game_path(model_path);
    let header = parse_mdl_header(&fs.read(&path)?).ok()?;
    let mut hulls = Vec::new();
    let phy_path = path.strip_suffix(".mdl").map_or_else(|| path.clone(), |stem| format!("{stem}.phy"));
    // A .phy that does not read leaves the hull box.
    if let Some(phy) = fs.read(&phy_path).and_then(|bytes| parse_phy(&bytes).ok()) {
        // Static props collide with the first solid (the static prop's vcollide solid 0).
        for convex in phy.solids.first().map(|s| s.convexes.as_slice()).unwrap_or_default() {
            hulls.push(convex.vertices.iter().flat_map(|v| [v.x, v.y, v.z]).collect());
        }
    }
    Some(PropCollisionModel {
        hulls,
        mins: header.hull_min,
        maxs: header.hull_max,
        surface_prop: header.surface_prop.clone(),
        contents: header.contents as u32,
    })
}

/// Adds every solid static prop of `bsp` to `collision`. `resolve` gives the collision model for a model path (cache
/// it: props repeat). Returns how many were added.
pub fn add_bsp_static_props(
    collision: &mut MapCollision,
    bsp: &BspFile,
    mut resolve: impl FnMut(&str) -> Option<Arc<PropCollisionModel>>,
) -> usize {
    let Some(lump) = &bsp.static_props else { return 0 };
    let mut added = 0;
    for p in &lump.props {
        if p.solid == SOLID_NONE {
            continue;
        }
        let Some(m) = resolve(&p.model) else { continue };
        let options = StaticPropOptions {
            mins: Some(m.mins),
            maxs: Some(m.maxs),
            surface_name: Some(m.surface_prop.clone()),
            // MDL contents of 0 means the default (CONTENTS_SOLID).
            contents: (m.contents != 0).then_some(m.contents),
        };
        if collision.add_static_prop(Some(&m.hulls), p.origin, p.angles, p.solid, &options).is_some() {
            added += 1;
        }
    }
    added
}

/// A resolver over a file source that reads each model once.
pub struct PropResolver<'a> {
    fs: &'a dyn AssetSource,
    cache: HashMap<String, Option<Arc<PropCollisionModel>>>,
}

impl<'a> PropResolver<'a> {
    pub fn new(fs: &'a dyn AssetSource) -> Self {
        PropResolver { fs, cache: HashMap::new() }
    }

    pub fn resolve(&mut self, model: &str) -> Option<Arc<PropCollisionModel>> {
        let fs = self.fs;
        let key = model.to_lowercase();
        self.cache.entry(key).or_insert_with_key(|k| load_prop_collision_model(fs, k).map(Arc::new)).clone()
    }
}
