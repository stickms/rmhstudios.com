//! A map's package (`loadMapPackageForClient`): the index, the manifest, then the BSP and the props' hulls together,
//! each asked for as soon as its name is known.

use std::collections::HashMap;
use std::sync::Arc;

use source_formats::bsp::{BspFile, parse_bsp};
use source_formats::math::vec3;
use source_render::manifest::MapManifest;
use source_sim::collision::map::{MapCollision, MapCollisionOptions};
use source_sim::collision::prop::{PropCollisionModel, add_bsp_static_props};
use tf2_client::Game;
use tf2_net::load::{ClientError, File, MapLoad, MapOut, Progress, Stage, Trouble};

use crate::files::{Fetch, Fetched};

/// For each entry its convex pieces, the corners of each as x, y, z after one another.
pub type Hulls = Vec<Vec<Vec<f32>>>;

/// `hulls.bin`: u32 entries; of each u32 pieces; of each u32 corners and f32 x, y, z of every one.
pub fn parse_hulls(bytes: &[u8]) -> Result<Hulls, &'static str> {
    let mut words = bytes.as_chunks::<4>().0.iter();
    let mut word = || words.next().copied().ok_or("hulls.bin: truncated");
    let mut all = Vec::new();
    for _ in 0..u32::from_le_bytes(word()?) {
        let mut pieces = Vec::new();
        for _ in 0..u32::from_le_bytes(word()?) {
            let mut corners = Vec::new();
            for _ in 0..u64::from(u32::from_le_bytes(word()?)) * 3 {
                corners.push(f32::from_le_bytes(word()?));
            }
            pieces.push(corners);
        }
        all.push(pieces);
    }
    Ok(all)
}

/// A map, read.
#[derive(Clone)]
pub struct Package {
    pub game: Game,
    pub name: String,
    pub title: String,
    pub manifest: Arc<MapManifest>,
    pub bsp: Arc<BspFile>,
    pub hulls: Hulls,
}

impl Package {
    /// The hulls of the static props, by the model's path in small letters.
    pub fn hulls_by_model(&self) -> HashMap<String, &Vec<Vec<f32>>> {
        let of = |(model, prop): (&String, &source_render::manifest::MapProp)| {
            let hulls = self.hulls.get(prop.hull? as usize).filter(|hulls| !hulls.is_empty())?;
            Some((model.to_lowercase(), hulls))
        };
        self.manifest.props.iter().filter_map(of).collect()
    }

    /// What a client of a match predicts its movement on: brushes and static props. A single player's world makes
    /// its own.
    pub fn collision(&self) -> MapCollision {
        let mut collision = MapCollision::new(&self.bsp, MapCollisionOptions::default());
        let hulls = self.hulls_by_model();
        let mut models: HashMap<String, Option<Arc<PropCollisionModel>>> = HashMap::new();
        add_bsp_static_props(&mut collision, &self.bsp, |model| {
            let make = |key: &String| {
                let hulls: Vec<Vec<f64>> =
                    hulls.get(key)?.iter().map(|piece| piece.iter().map(|v| f64::from(*v)).collect()).collect();
                let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
                for corner in hulls.iter().flat_map(|piece| piece.as_chunks::<3>().0) {
                    for k in 0..3 {
                        lo[k] = lo[k].min(corner[k]);
                        hi[k] = hi[k].max(corner[k]);
                    }
                }
                let (mins, maxs) = (vec3(lo[0], lo[1], lo[2]), vec3(hi[0], hi[1], hi[2]));
                mins.x
                    .is_finite()
                    .then(|| Arc::new(PropCollisionModel { hulls, mins, maxs, ..PropCollisionModel::default() }))
            };
            models.entry(model.to_lowercase()).or_insert_with_key(make).clone()
        });
        collision
    }
}

fn failed(detail: String) -> ClientError {
    ClientError { code: Trouble::MapFailed, detail, retryable: false }
}

/// A package on its way.
#[derive(Debug)]
pub struct PackageLoad {
    game: Game,
    map: String,
    load: MapLoad,
    asked: Vec<(File, String)>,
    manifest: Option<Arc<MapManifest>>,
}

impl PackageLoad {
    pub fn start(game: Game, map: &str, progress: &mut Progress, fetch: &mut dyn Fetch) -> Self {
        let (load, out) = MapLoad::start(game.word(), map, progress);
        let mut it = Self { game, map: map.to_owned(), load, asked: Vec::new(), manifest: None };
        // The first step only asks.
        let _ = it.carry(out, progress, fetch);
        it
    }

    /// Takes a file. It answers when that was the last one, or a wrong one. A path that is not the package's is left.
    pub fn arrived(
        &mut self,
        path: &str,
        got: Fetched,
        progress: &mut Progress,
        fetch: &mut dyn Fetch,
    ) -> Option<Result<Package, ClientError>> {
        let at = self.asked.iter().position(|(_, asked)| asked == path)?;
        let (file, _) = self.asked.remove(at);
        let out = self.load.fetched(file, got, progress);
        self.carry(out, progress, fetch)
    }

    pub fn has_asked(&self, path: &str) -> bool {
        self.asked.iter().any(|(_, asked)| asked == path)
    }

    /// How much of the geometry is here.
    pub fn arriving(&self, path: &str, bytes: f64, total: f64, progress: &mut Progress) {
        if self.asked.iter().any(|(file, asked)| *file == File::Bsp && asked == path) {
            self.load.arriving(bytes, total, progress);
        }
    }

    fn carry(
        &mut self,
        out: Vec<MapOut>,
        progress: &mut Progress,
        fetch: &mut dyn Fetch,
    ) -> Option<Result<Package, ClientError>> {
        for step in out {
            match step {
                MapOut::Fetch(file, path) => {
                    fetch.fetch(&path);
                    self.asked.push((file, path));
                }
                MapOut::Manifest(bytes) => match MapManifest::parse(&bytes) {
                    Ok(manifest) => self.manifest = Some(Arc::new(manifest)),
                    Err(why) => return Some(Err(failed(why))),
                },
                MapOut::Ready { bsp, hulls } => return Some(self.read(&bsp, hulls.as_deref(), progress)),
                MapOut::Failed(error) => return Some(Err(error)),
            }
        }
        None
    }

    fn read(&mut self, bsp: &[u8], hulls: Option<&[u8]>, progress: &mut Progress) -> Result<Package, ClientError> {
        let bsp = parse_bsp(bsp).map_err(|why| MapLoad::broken(&format!("{why:?}")))?;
        let hulls = hulls.map_or(Ok(Vec::new()), parse_hulls).map_err(|why| failed(why.to_owned()))?;
        let manifest = self.manifest.take().ok_or_else(|| failed("no manifest".to_owned()))?;
        progress.finish(Stage::Map);
        Ok(Package {
            game: self.game,
            name: self.map.clone(),
            title: progress.title.clone(),
            manifest,
            bsp: Arc::new(bsp),
            hulls,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::Memory;

    #[test]
    fn hulls_are_read_and_a_cut_file_is_not() {
        let mut bytes: Vec<u8> = [2u32, 1, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
        bytes.extend([1.0f32, 2.0, 3.0].iter().flat_map(|n| n.to_le_bytes()));
        bytes.extend(0u32.to_le_bytes());
        assert_eq!(parse_hulls(&bytes).unwrap(), vec![vec![vec![1.0, 2.0, 3.0]], vec![]]);
        assert!(parse_hulls(&bytes[..bytes.len() - 1]).is_err());
        assert!(parse_hulls(&[255; 12]).is_err());
    }

    #[test]
    fn a_map_that_is_not_published_says_so() {
        let (mut progress, mut files) = (Progress::new(&[]), Memory::default());
        files.files.insert("maps/index.json".into(), br#"{"v":1,"maps":{}}"#.to_vec());
        let mut load = PackageLoad::start(Game::Hl2, "nowhere", &mut progress, &mut files);
        let (path, got) = files.arrived().remove(0);
        let Some(Err(error)) = load.arrived(&path, got, &mut progress, &mut files) else { panic!("it is there") };
        assert_eq!((error.code, error.retryable), (Trouble::MapMissing, false));
    }
}
