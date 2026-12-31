//! The map package's manifest (assets/map-manifest.ts), as far as drawing reads it: what
//! scripts/tf2-game/build-maps.ts writes under `<game>-game/maps/`. The BSP beside it has every lump decompressed, and
//! textures are content-addressed WebP files under `tex/`.

#![allow(clippy::neg_cmp_op_on_partial_ord)] // a NaN goes the way the TypeScript takes it

use serde::Deserialize;
use std::collections::BTreeMap;

pub const MAP_PACKAGE_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    #[default]
    Tf2,
    Hl2,
    Portal,
    Csgo,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lighting {
    Hdr,
    #[default]
    Ldr,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaterFog {
    pub fog_color: [f64; 3],
    pub fog_start: f64,
    pub fog_end: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MapMaterial {
    /// Lower case ("lightmappedgeneric", …; "missing" when no VMT was found).
    pub shader: String,
    /// `$basetexture` (a key of `textures`).
    pub base: Option<String>,
    /// `$basetexture2` (WorldVertexTransition) or `$texture2` (UnlitTwoTexture).
    pub base2: Option<String>,
    /// `$blendmodulatetexture`.
    pub blend_modulate: Option<String>,
    /// Reflectivity (gamma-encoded 0..1): the colour to draw when there is no texture.
    pub color: Option<[f64; 3]>,
    /// `$alphatest`: the cutoff.
    pub alphatest: Option<f64>,
    pub translucent: bool,
    pub additive: bool,
    pub nocull: bool,
    pub selfillum: bool,
    pub unlit: bool,
    pub nodraw: bool,
    pub sky: bool,
    pub noportal: bool,
    pub water: Option<WaterFog>,
    /// TextureScroll: texture-space offset per second.
    pub scroll: Option<[f64; 2]>,
    pub frames: Option<i64>,
    /// `$alpha` when below 1.
    pub alpha: Option<f64>,
    pub vertex_alpha: bool,
    pub decal: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MapTexture {
    /// `tex/<sha>.webp`, relative to the game's asset root.
    pub file: String,
    pub w: u32,
    pub h: u32,
    pub alpha: bool,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct SkyFaces {
    pub rt: Option<String>,
    pub lf: Option<String>,
    pub bk: Option<String>,
    pub ft: Option<String>,
    pub up: Option<String>,
    pub dn: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct SkyCamera {
    pub origin: [f64; 3],
    pub scale: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct MapSky {
    /// worldspawn `skyname`.
    pub name: String,
    pub faces: SkyFaces,
    pub camera: Option<SkyCamera>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize)]
pub struct MapProp {
    /// Index into the hulls table.
    pub hull: Option<u32>,
    pub solid: i32,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RadarSection {
    pub name: String,
    pub altitude_min: f64,
    pub altitude_max: f64,
    pub file: Option<String>,
}

/// CS:GO's map overview.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapRadar {
    pub file: String,
    pub w: u32,
    pub h: u32,
    pub pos_x: f64,
    pub pos_y: f64,
    pub scale: f64,
    pub size: u32,
    pub rotate: Option<bool>,
    pub zoom: Option<f64>,
    pub sections: Option<Vec<RadarSection>>,
}

impl MapRadar {
    /// A world position on the radar, in 0..1 of the image (u right, v down).
    pub fn world_to_radar(&self, x: f64, y: f64) -> (f64, f64) {
        let span = self.scale * f64::from(self.size);
        ((x - self.pos_x) / span, (self.pos_y - y) / span)
    }

    pub fn radar_to_world(&self, u: f64, v: f64) -> (f64, f64) {
        let span = self.scale * f64::from(self.size);
        (self.pos_x + u * span, self.pos_y - v * span)
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapManifest {
    pub v: u32,
    pub game: Game,
    pub map: String,
    pub bsp: String,
    pub bsp_bytes: u64,
    pub lighting: Lighting,
    /// By lower-cased material path without `materials/` and `.vmt`.
    pub materials: BTreeMap<String, MapMaterial>,
    pub textures: BTreeMap<String, MapTexture>,
    pub sky: Option<MapSky>,
    pub props: BTreeMap<String, MapProp>,
    pub hulls: Option<String>,
    pub nav: Option<String>,
    #[serde(default)]
    pub radar: Option<MapRadar>,
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn named(path: &str, dir: &str, len: usize, ext: &str) -> bool {
    path.strip_prefix(dir).and_then(|p| p.strip_suffix(ext)).is_some_and(|sha| hex(sha, len))
}

impl MapManifest {
    /// Reads and checks a manifest. A file name is only ever one the content addressing allows, as it goes into a URL.
    pub fn parse(json: &[u8]) -> Result<MapManifest, String> {
        let m: MapManifest = serde_json::from_slice(json).map_err(|e| format!("map manifest: {e}"))?;
        if m.v != MAP_PACKAGE_VERSION {
            return Err(format!("map manifest: version {}", m.v));
        }
        let map_file = |p: &str, ext: &str| named(p, "maps/", 64, ext);
        if !map_file(&m.bsp, ".bsp")
            || m.hulls.as_deref().is_some_and(|p| !map_file(p, ".hulls.bin"))
            || m.nav.as_deref().is_some_and(|p| !map_file(p, ".nav.bin"))
        {
            return Err("map manifest: bad map file name".into());
        }
        let tex = |f: &str| named(f, "tex/", 40, ".webp");
        if m.textures.values().any(|t| !tex(&t.file) || t.w == 0 || t.h == 0) {
            return Err("map manifest: bad texture".into());
        }
        if m.radar.as_ref().is_some_and(|r| !tex(&r.file) || !(r.scale > 0.0)) {
            return Err("map manifest: bad radar".into());
        }
        Ok(m)
    }
}
