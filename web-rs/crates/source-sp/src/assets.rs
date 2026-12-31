//! `assets.ts`: what the simulation reads of the game besides the map: models (sequences, hulls, physics),
//! materials, surface properties, scenes and captions. [`SpAssets`] is the seam; [`FsAssets`] implements it
//! over any file source.

use crate::constants::SpGame;
use crate::formats::captions::{CaptionTable, parse_caption_file};
use crate::formats::mdl_sequences::{MdlSequence, parse_mdl_sequences};
use crate::formats::scene_image::{SceneImage, VcdScene};
use crate::physics::surface_props::{SurfacePropsTable, load_surface_props};
use source_formats::binary::latin1;
use source_formats::bsp::{BspFile, open_pakfile};
use source_formats::fs::{AssetSource, normalize_game_path};
use source_formats::keyvalues::KvNode;
use source_formats::math::{Vec3, js};
use source_formats::mdl::parse_mdl_header;
use source_formats::phy::{PhyFile, parse_phy};
use source_formats::vmt::{material_path, parse_vmt};
use source_formats::zip::ZipArchive;
use std::cell::{OnceCell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// A model's .phy: convex hulls in model space and the solid's parameters.
#[derive(Clone, Debug, Default)]
pub struct SpModelPhysics {
    /// xyz triples in Source units, of the first solid.
    pub hulls: Vec<Vec<f32>>,
    /// kg.
    pub mass: f64,
    pub damping: f64,
    pub rot_damping: f64,
    /// Multiplies the shape's inertia.
    pub inertia: f64,
    pub surface_prop: String,
    pub mass_center: Vec3,
}

#[derive(Clone, Debug, Default)]
pub struct SpModelInfo {
    pub path: String,
    pub mins: Vec3,
    pub maxs: Vec3,
    pub surface_prop: String,
    /// Its own sequences, then those of the models it includes.
    pub sequences: Vec<MdlSequence>,
    pub attachments: Vec<String>,
    pub physics: Option<SpModelPhysics>,
    /// The model's $keyvalues text.
    pub key_values: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpMaterialInfo {
    /// "" is the default.
    pub surface_prop: String,
    /// Portals can't be placed on it.
    pub noportal: bool,
    pub nodraw: bool,
    pub sky: bool,
}

pub trait SpAssets {
    fn game(&self) -> SpGame;
    fn surface_props(&self) -> &SurfacePropsTable;
    fn model(&self, path: &str) -> Option<Arc<SpModelInfo>>;
    fn material(&self, name: &str) -> SpMaterialInfo;
    fn scene(&self, path: &str) -> Option<Arc<VcdScene>>;
    /// The caption's text with its tags.
    fn caption(&self, token: &str) -> Option<String>;
}

/// A model path as the asset channels key it.
pub fn normalize_model_path(p: &str) -> String {
    let s = p.replace('\\', "/").to_lowercase();
    if s.starts_with("models/") { s } else { format!("models/{s}") }
}

fn physics_of(phy: &PhyFile, mdl_mass: f64, mdl_surface: &str) -> Option<SpModelPhysics> {
    let solid = phy.solids.first().filter(|s| !s.convexes.is_empty())?;
    let solids: Vec<&KvNode> = phy
        .key_values
        .children
        .iter()
        .filter(|n| n.key.eq_ignore_ascii_case("solid") && n.is_block())
        .collect();
    let mut mass = 0.0;
    for n in &solids {
        mass += n.get_number("mass", 0.0);
    }
    let of_first = |k: &str, d: f64| solids.first().map_or(d, |n| n.get_number(k, d));
    let edit = phy.key_values.children.iter().find(|c| c.key.eq_ignore_ascii_case("editparams"));
    let total = edit.map_or(0.0, |e| e.get_number("totalmass", 0.0));
    if total > 0.0 {
        mass = total;
    }
    let inertia = of_first("inertia", 1.0);
    let surface = solids.first().map_or("", |n| n.get_string("surfaceprop", ""));
    Some(SpModelPhysics {
        hulls: solid
            .convexes
            .iter()
            .map(|c| c.vertices.iter().flat_map(|v| [v.x as f32, v.y as f32, v.z as f32]).collect())
            .collect(),
        mass: if mass > 0.0 {
            mass
        } else if mdl_mass > 0.0 {
            mdl_mass
        } else {
            10.0
        },
        damping: of_first("damping", 0.0),
        rot_damping: of_first("rotdamping", 0.0),
        inertia: if inertia > 0.0 { inertia } else { 1.0 },
        surface_prop: if surface.is_empty() { mdl_surface } else { surface }.into(),
        mass_center: solid.mass_center,
    })
}

/// [`SpAssets`] over a file source, the map's own pakfile searched first.
pub struct FsAssets {
    game: SpGame,
    fs: Arc<dyn AssetSource>,
    pak: Option<ZipArchive>,
    surface_props: SurfacePropsTable,
    models: RefCell<HashMap<String, Option<Arc<SpModelInfo>>>>,
    materials: RefCell<HashMap<String, SpMaterialInfo>>,
    scenes: OnceCell<Option<SceneImage>>,
    captions: OnceCell<Option<CaptionTable>>,
}

impl FsAssets {
    pub fn new(game: SpGame, fs: Arc<dyn AssetSource>, bsp: Option<&BspFile>) -> Self {
        FsAssets {
            game,
            pak: bsp.filter(|b| !b.pakfile.is_empty()).and_then(|b| open_pakfile(b).ok()),
            surface_props: load_surface_props(&*fs),
            fs,
            models: RefCell::default(),
            materials: RefCell::default(),
            scenes: OnceCell::new(),
            captions: OnceCell::new(),
        }
    }

    fn read(&self, path: &str) -> Option<Arc<[u8]>> {
        let p = path.to_lowercase();
        if let Some(b) = self.pak.as_ref().and_then(|z| z.read(&p)) {
            return Some(b.into());
        }
        self.fs.read(&normalize_game_path(path))
    }

    fn read_text(&self, path: &str) -> Option<String> {
        self.read(path).map(|b| latin1(&b))
    }

    fn load_sequences(&self, path: &str, depth: usize, out: &mut SpModelInfo) {
        let Some(info) = self.read(path).and_then(|b| parse_mdl_sequences(&b).ok()) else { return };
        out.sequences.extend(info.sequences);
        if depth == 0 {
            out.attachments.extend(info.attachments);
        }
        if depth < 4 {
            for inc in &info.includes {
                self.load_sequences(&normalize_model_path(inc), depth + 1, out);
            }
        }
    }

    fn load_model(&self, key: &str) -> Option<SpModelInfo> {
        let h = parse_mdl_header(&self.read(key)?).ok()?;
        let phy = key.strip_suffix(".mdl").map_or_else(|| key.to_owned(), |stem| format!("{stem}.phy"));
        let mut out = SpModelInfo {
            path: key.into(),
            mins: h.hull_min,
            maxs: h.hull_max,
            physics: self
                .read(&phy)
                .and_then(|b| parse_phy(&b).ok())
                .and_then(|p| physics_of(&p, f64::from(h.mass), &h.surface_prop)),
            surface_prop: h.surface_prop,
            key_values: h.key_values,
            ..SpModelInfo::default()
        };
        self.load_sequences(key, 0, &mut out);
        Some(out)
    }

    fn load_material(&self, key: &str) -> SpMaterialInfo {
        let read = |p: &str| self.read_text(p);
        let vmt = self.read_text(&material_path(key)).filter(|t| !t.is_empty()).map(|t| parse_vmt(&t, Some(&read)));
        let surface = vmt.as_ref().and_then(|v| v.param("$surfaceprop")).unwrap_or("").to_owned();
        if key.starts_with("tools/") {
            return SpMaterialInfo {
                surface_prop: surface,
                noportal: true,
                nodraw: true,
                sky: key.contains("toolsskybox"),
            };
        }
        let flag = |name: &str| vmt.as_ref().is_some_and(|v| v.flag(name));
        let sky = flag("%compilesky") || flag("%compile2dsky");
        let nodraw = flag("%compilenodraw");
        SpMaterialInfo { surface_prop: surface, noportal: flag("%noportal") || sky || nodraw, nodraw, sky }
    }
}

impl SpAssets for FsAssets {
    fn game(&self) -> SpGame {
        self.game
    }

    fn surface_props(&self) -> &SurfacePropsTable {
        &self.surface_props
    }

    fn model(&self, path: &str) -> Option<Arc<SpModelInfo>> {
        let key = normalize_model_path(path);
        if let Some(hit) = self.models.borrow().get(&key) {
            return hit.clone();
        }
        let out = self.load_model(&key).map(Arc::new);
        self.models.borrow_mut().insert(key, out.clone());
        out
    }

    fn material(&self, name: &str) -> SpMaterialInfo {
        let key = name.to_lowercase().replace('\\', "/");
        if let Some(hit) = self.materials.borrow().get(&key) {
            return hit.clone();
        }
        let out = self.load_material(&key);
        self.materials.borrow_mut().insert(key, out.clone());
        out
    }

    fn scene(&self, path: &str) -> Option<Arc<VcdScene>> {
        let image = self.scenes.get_or_init(|| SceneImage::new(self.fs.read("scenes/scenes.image")?).ok());
        image.as_ref()?.scene(path)
    }

    fn caption(&self, token: &str) -> Option<String> {
        let table = self
            .captions
            .get_or_init(|| self.fs.read("resource/closecaption_english.txt").map(|b| parse_caption_file(&b)));
        table.as_ref()?.get(token).map(str::to_owned)
    }
}

/// The number in `"prop_data" { … "health" "n" … }` of a model's $keyvalues, 0 when there is none.
pub fn prop_data_health(kv: &str) -> f64 {
    let lower = kv.to_ascii_lowercase();
    let mut from = 0;
    // /"prop_data"\s*\{[^}]*"health"\s*"(\d+)"/i, whose [^}]* is greedy: the last health in the block.
    while let Some(at) = lower[from..].find("\"prop_data\"") {
        from += at + "\"prop_data\"".len();
        let Some(block) = lower[from..].trim_start().strip_prefix('{') else { continue };
        let block = &block[..block.find('}').unwrap_or(block.len())];
        let mut end = block.len();
        while let Some(h) = block[..end].rfind("\"health\"") {
            let value = block[h + "\"health\"".len()..].trim_start().strip_prefix('"');
            let digits = value.and_then(|v| v.split_once('"')).map(|(d, _)| d);
            if let Some(d) = digits.filter(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_digit())) {
                return js::max(0.0, d.parse().unwrap_or(0.0));
            }
            end = h;
        }
    }
    0.0
}

/// No game files: worlds made in tests.
pub struct EmptyAssets {
    game: SpGame,
    surface_props: SurfacePropsTable,
}

impl EmptyAssets {
    pub fn new(game: SpGame) -> Self {
        EmptyAssets { game, surface_props: SurfacePropsTable::default() }
    }
}

impl SpAssets for EmptyAssets {
    fn game(&self) -> SpGame {
        self.game
    }
    fn surface_props(&self) -> &SurfacePropsTable {
        &self.surface_props
    }
    fn model(&self, _path: &str) -> Option<Arc<SpModelInfo>> {
        None
    }
    fn material(&self, _name: &str) -> SpMaterialInfo {
        SpMaterialInfo::default()
    }
    fn scene(&self, _path: &str) -> Option<Arc<VcdScene>> {
        None
    }
    fn caption(&self, _token: &str) -> Option<String> {
        None
    }
}
