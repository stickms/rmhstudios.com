//! A loaded map as a match takes it (`sim/map-loader.ts`, and `loadMapPackage` of `server/tf2-match-host.ts`): from a
//! BSP alone, or from a map package (the index, the map's manifest, its BSP and prop hulls).

use source_formats::bsp::parse_bsp;
use source_formats::fs::AssetSource;
use source_formats::keyvalues::BspEntity;
use source_sim::Vec3;
use source_sim::collision::map::{MapCollision, MapCollisionOptions};
use source_sim::collision::prop::{PropCollisionModel, add_bsp_static_props};
use source_sim::game::world::Map;
use source_sim::net::pvs::PvsCuller;
use source_sim::net::snapshot::Pvs;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

pub struct Level {
    pub map: Map,
    pub entities: Vec<BspEntity>,
    /// `None`: everything is visible.
    pub pvs: Option<Box<dyn Pvs>>,
}

/// A BSP, its static props colliding as `resolve` says.
pub fn load_bsp(bytes: &[u8], resolve: impl FnMut(&str) -> Option<Arc<PropCollisionModel>>) -> Result<Level, String> {
    let bsp = Rc::new(parse_bsp(bytes).map_err(|e| format!("bad BSP: {e:?}"))?);
    let mut collision = MapCollision::new(&bsp, MapCollisionOptions::default());
    add_bsp_static_props(&mut collision, &bsp, resolve);
    Ok(Level {
        map: Map::Brushes(Box::new(collision)),
        entities: bsp.entities.clone(),
        pvs: PvsCuller::new(bsp).map(|p| Box::new(p) as Box<dyn Pvs>),
    })
}

/// `parseHullsBin`: per model its convex vertex sets. u32 count; per entry u32 convexes; per convex u32 vertices and
/// f32 xyz of each.
pub fn parse_hulls(bytes: &[u8]) -> Result<Vec<Vec<Vec<f64>>>, &'static str> {
    let mut at = 0;
    let mut word = || {
        let w: [u8; 4] = bytes.get(at..at + 4).and_then(|w| w.try_into().ok()).ok_or("hulls.bin: truncated")?;
        at += 4;
        Ok::<_, &'static str>(w)
    };
    let mut table = Vec::new();
    for _ in 0..u32::from_le_bytes(word()?) {
        let mut convexes = Vec::new();
        for _ in 0..u32::from_le_bytes(word()?) {
            let n = u32::from_le_bytes(word()?);
            let mut v = Vec::new();
            for _ in 0..u64::from(n) * 3 {
                v.push(f64::from(f32::from_le_bytes(word()?)));
            }
            convexes.push(v);
        }
        table.push(convexes);
    }
    Ok(table)
}

#[derive(serde::Deserialize)]
struct Index {
    v: u32,
    maps: HashMap<String, IndexEntry>,
}

#[derive(serde::Deserialize)]
struct IndexEntry {
    manifest: String,
}

#[derive(serde::Deserialize)]
struct Manifest {
    v: u32,
    bsp: String,
    hulls: Option<String>,
    props: HashMap<String, Prop>,
}

#[derive(serde::Deserialize)]
struct Prop {
    hull: Option<usize>,
}

/// `loadMapPackage`: `maps/index.json`, the manifest, the BSP and the prop hulls, from a game's asset tree.
pub fn load_package(assets: &dyn AssetSource, map: &str) -> Result<Level, String> {
    let get = |path: &str| assets.read(path).ok_or_else(|| format!("missing {path}"));
    let index: Index = serde_json::from_slice(&get("maps/index.json")?).map_err(|e| format!("map index: {e}"))?;
    let entry = index.maps.get(map).ok_or_else(|| format!("map \"{map}\" is not published"))?;
    let manifest: Manifest =
        serde_json::from_slice(&get(&entry.manifest)?).map_err(|e| format!("map manifest: {e}"))?;
    if index.v != 1 || manifest.v != 1 {
        return Err("a map package of another version".into());
    }
    let table = match &manifest.hulls {
        Some(path) => parse_hulls(&get(path)?)?,
        None => Vec::new(),
    };
    let props: HashMap<String, Option<usize>> =
        manifest.props.iter().map(|(k, p)| (k.to_lowercase(), p.hull)).collect();
    let mut cache: HashMap<String, Option<Arc<PropCollisionModel>>> = HashMap::new();
    load_bsp(&get(&manifest.bsp)?, |model| {
        cache
            .entry(model.to_lowercase())
            .or_insert_with_key(|key| {
                let hulls = table.get((*props.get(key)?)?).filter(|h| !h.is_empty())?;
                let mut mins = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
                let mut maxs = Vec3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
                for p in hulls.iter().flat_map(|c| c.as_chunks::<3>().0) {
                    mins = Vec3::new(mins.x.min(p[0]), mins.y.min(p[1]), mins.z.min(p[2]));
                    maxs = Vec3::new(maxs.x.max(p[0]), maxs.y.max(p[1]), maxs.z.max(p[2]));
                }
                mins.x.is_finite().then(|| {
                    Arc::new(PropCollisionModel { hulls: hulls.clone(), mins, maxs, ..PropCollisionModel::default() })
                })
            })
            .clone()
    })
}
