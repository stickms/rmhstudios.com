//! Pictures and fonts of a HUD: what of its files they need, and what comes out. Nothing here fetches.

pub mod distance_field;
pub mod fonts;
pub mod ttf;
pub mod vmt;
pub mod vtf;

use crate::project::{Overlay, Sha1};
use distance_field::Field;
use vmt::{Look, Material, Params};

/// RGBA, the top row first.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// As a `Uint8ClampedArray` keeps a number: a half goes to the even one.
fn byte(n: f64) -> u8 {
    n.round_ties_even() as u8
}

/// What there is of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum File<'a> {
    Here(&'a [u8]),
    /// There is none, or it has shown to be no picture.
    Absent,
    /// It was not looked for yet.
    Unread,
}

/// What a material makes of its texture.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub pixels: Pixels,
    /// Of the texture itself, which panels go by. The pixels of a distance field are finer.
    pub width: u32,
    pub height: u32,
    /// It is added to what is behind it.
    pub additive: bool,
    /// To 1.
    pub alpha: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    /// Read this file (or learn that it is not there), and ask again.
    Read(String),
    /// A material, and its texture as it draws it.
    Drawn(Box<Drawn>),
    /// A PNG or a JPEG, which the browser reads by itself. It is drawn as it is. When it cannot be read, ask again with
    /// this path absent: there may be another.
    Encoded {
        path: String,
        png: bool,
    },
    Missing,
}

/// A patch of a patch of a patch is followed no further than this.
const DEEPEST_PATCH: usize = 4;

type Files<'f, 'a> = &'f dyn Fn(&str) -> File<'a>;

/// The engine does not mind capitals, and the game's own files have none. `Err` is the file to read first.
fn read<'a>(files: Files<'_, 'a>, path: &str) -> Result<Option<&'a [u8]>, Found> {
    let small = path.to_lowercase();
    let mut unread = None;
    for path in [path, &small] {
        match files(path) {
            File::Here(bytes) => return Ok(Some(bytes)),
            File::Unread => unread = unread.or_else(|| Some(path.to_owned())),
            File::Absent => {}
        }
    }
    unread.map_or(Ok(None), |path| Err(Found::Read(path)))
}

/// The parameters of the material at `materials/<path>.vmt`, with those of the materials it is a patch of.
fn material(files: Files, mut path: String) -> Result<Option<Params>, Found> {
    let mut layers: Vec<Params> = Vec::new();
    for _ in 0..=DEEPEST_PATCH {
        let bytes = read(files, &["materials/", &path, ".vmt"].concat())?;
        let Some(had) = bytes.and_then(|bytes| Material::read(&String::from_utf8_lossy(bytes))) else { break };
        layers.push(had.params);
        let Some(next) = had.include else { break };
        path = next;
    }
    // Of two that say the same the last counts, so the patch comes after what it changes.
    Ok((!layers.is_empty()).then(|| Params(layers.into_iter().rev().flat_map(|layer| layer.0).collect())))
}

/// The picture a scene names, `materials/hud/health_bg`, as the game comes to it: through the material of that name to
/// its texture. Without a material it is a picture lying at the path itself. Call it again after each file it asks for.
pub fn picture(path: &str, files: Files) -> Found {
    look_for(path, files).unwrap_or_else(|unread| unread)
}

fn look_for(path: &str, files: Files) -> Result<Found, Found> {
    if let Some(params) = material(files, vmt::below_materials(path))? {
        let look = Look::of(&params);
        let texture = |name: &str| read(files, &["materials/", name, ".vtf"].concat());
        let Some(base) = look.base_texture.as_deref().filter(|name| !name.is_empty()) else {
            return Ok(Found::Missing);
        };
        let Some(base) = texture(base)? else { return Ok(Found::Missing) };
        let field = Field::of(&params);
        let mask = field.as_ref().and_then(|field| field.mask.as_deref()).map(texture).transpose()?;
        let Some(mut base) = vtf::decode(base, look.frame).map(|vtf| vtf.pixels) else { return Ok(Found::Missing) };
        look.bake(&mut base.data);
        let (width, height) = (base.width, base.height);
        let pixels = match (field, mask) {
            (Some(field), None) => field.bake(&base, &base),
            (Some(field), Some(mask)) => match mask.and_then(|mask| vtf::decode(mask, 0)) {
                Some(mask) => field.bake(&base, &mask.pixels),
                None => base,
            },
            (None, _) => base,
        };
        let (additive, alpha) = (look.additive, look.alpha);
        return Ok(Found::Drawn(Box::new(Drawn { pixels, width, height, additive, alpha })));
    }
    for ending in [".png", ".jpg", ".jpeg"] {
        let path = [path, ending].concat();
        if read(files, &path)?.is_some() {
            let path = if let File::Here(_) = files(&path) { path } else { path.to_lowercase() };
            return Ok(Found::Encoded { path, png: ending == ".png" });
        }
    }
    let bare = read(files, &[path, ".vtf"].concat())?.and_then(|bytes| vtf::decode(bytes, 0));
    Ok(bare.map_or(Found::Missing, |vtf| {
        let (width, height) = (vtf.pixels.width, vtf.pixels.height);
        Found::Drawn(Box::new(Drawn { pixels: vtf.pixels, width, height, additive: false, alpha: 1.0 }))
    }))
}

/// Whether two sets of files differ in one that a picture may come from.
pub fn materials_changed(a: &Overlay, b: &Overlay) -> bool {
    fn of(from: &Overlay) -> Vec<(&str, Option<Sha1>)> {
        let all = from.iter().map(|(path, file)| (&**path, file.map(|file| file.sha1)));
        let mut all: Vec<_> = all.filter(|(path, _)| path.starts_with("materials/")).collect();
        kit::js::sort_by(&mut all, Ord::cmp);
        all
    }
    !a.is(b) && of(a) != of(b)
}
