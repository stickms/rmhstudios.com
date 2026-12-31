//! An effect's file: the graphs of the game's PCF files and the materials they are drawn with, by their own names. Read
//! with `kit::json`: a value here may be a number, a text, a flag or a list.

use kit::json::{self, Raw};
use serde::{Deserialize, Deserializer};

use super::sheet::Sheet;
use crate::math::V3;
use crate::named::Named;

pub const PARTICLES_URL: &str = "/api/tf2-loadout/particles/";
pub const MANIFEST: &str = "manifest.json";

/// Which file each effect is.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Manifest {
    pub effects: Named<String>,
}

impl Manifest {
    /// The file of an effect, or of a weapon's own variant of it. None when there is none that may be asked for.
    pub fn path(&self, id: i32, suffix: Option<&str>) -> Option<&str> {
        let mut name = id.to_string();
        if let Some(suffix) = suffix.filter(|suffix| !suffix.is_empty()) {
            name.extend([":", suffix]);
        }
        self.effects.get(name.as_str()).map(String::as_str).filter(|path| is_safe(path))
    }
}

/// The only names there are: the manifest, and files called by the hash of what is in them.
pub fn is_safe(path: &str) -> bool {
    let hashed = |start: &str, end: &str| {
        let hash = path.strip_prefix(start).and_then(|rest| rest.strip_suffix(end));
        hash.is_some_and(|hash| hash.len() == 64 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    };
    path == MANIFEST || hashed("effects/", ".json") || hashed("tex/", ".webp")
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
    List(Vec<f64>),
    /// Something else, which reads as if it were not there.
    Other,
}

impl<'de> Deserialize<'de> for Value {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let Raw(raw) = Raw::deserialize(from)?;
        Ok(match raw.as_bytes().first() {
            Some(b'"') => json::read(&raw).map(Self::Text),
            Some(b'[') => json::read(&raw).map(Self::List),
            Some(b't') => Some(Self::Number(1.0)),
            Some(b'f') => Some(Self::Number(0.0)),
            _ => json::read(&raw).map(Self::Number),
        }
        .unwrap_or(Self::Other))
    }
}

/// `Number(text)`, None where that is no number. Nothing at all is 0 to script, and is None here.
pub fn number(text: &str) -> Option<f64> {
    let text = text.trim();
    let (sign, digits) = match text.as_bytes().first()? {
        b'-' => ("-", &text[1..]),
        b'+' => ("", &text[1..]),
        _ => ("", text),
    };
    // JSON has no number that starts with its point, and a material's file has many.
    let zero = if digits.starts_with('.') && digits.len() > 1 { "0" } else { "" };
    json::read([sign, zero, digits].concat().as_str())
}

/// What an operator or a material says, by the names the game's files have.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Params(pub Named<Value>);

impl Params {
    pub fn has(&self, name: &str) -> bool {
        self.0.get(name).is_some()
    }
    pub fn number(&self, name: &str, or: f64) -> f64 {
        match self.0.get(name) {
            Some(Value::Number(n)) => *n,
            Some(Value::Text(text)) => number(text).unwrap_or(or),
            _ => or,
        }
    }
    /// 0 when it is not there.
    pub fn n(&self, name: &str) -> f64 {
        self.number(name, 0.0)
    }
    pub fn yes(&self, name: &str) -> bool {
        self.n(name) != 0.0
    }
    /// The number of a control point, of a field.
    pub fn index(&self, name: &str, or: i32) -> i32 {
        self.number(name, f64::from(or)) as i32
    }
    pub fn vector(&self, name: &str, or: V3) -> V3 {
        let all = match self.0.get(name) {
            Some(Value::List(all)) => all.clone(),
            Some(Value::Text(text)) => {
                let bare = text.replace(['[', ']', '{', '}'], "");
                let all: Option<Vec<f64>> = bare.split_whitespace().map(number).collect();
                match all.filter(|all| all.len() >= 3) {
                    Some(all) => all,
                    None => return or,
                }
            }
            _ => return or,
        };
        // A list that is too short has parts that are no numbers, and what moves by it is gone after the step.
        V3::from(std::array::from_fn(|i| all.get(i).copied().unwrap_or(f64::NAN)))
    }
    pub fn v(&self, name: &str) -> V3 {
        self.vector(name, V3::ZERO)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Operator {
    pub function: String,
    pub params: Params,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Child {
    pub system: String,
    /// Seconds.
    pub delay: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Definition {
    pub options: Params,
    /// The name of its material in the bundle.
    pub material: Option<String>,
    pub renderers: Vec<Operator>,
    pub initializers: Vec<Operator>,
    pub operators: Vec<Operator>,
    pub emitters: Vec<Operator>,
    pub forces: Vec<Operator>,
    pub constraints: Vec<Operator>,
    pub children: Vec<Child>,
}

/// Bits of a texture's flags, as the game's VTF files have them.
const POINT: u32 = 1;
const CLAMP_S: u32 = 4;
const CLAMP_T: u32 = 8;
const NO_MIPS: u32 = 0x100;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Texture {
    pub width: f64,
    pub height: f64,
    pub flags: u32,
    /// A picture for each frame.
    pub frames: Vec<String>,
    pub sequences: Sheet,
}

impl Texture {
    /// The picture of a frame. They go round, both ways.
    pub fn frame(&self, at: f64) -> Option<&str> {
        let at = at.floor().rem_euclid(self.frames.len() as f64);
        self.frames.get(at as usize).map(String::as_str)
    }

    /// Texels as they are, with nothing between them.
    pub fn nearest(&self) -> bool {
        self.flags & POINT != 0
    }
    pub fn mipmaps(&self) -> bool {
        self.flags & (POINT | NO_MIPS) == 0
    }
    /// Whether it goes on past its edges, across and down.
    pub fn repeats(&self) -> [bool; 2] {
        [self.flags & CLAMP_S == 0, self.flags & CLAMP_T == 0]
    }
}

/// One of the game's material proxies: what moves in a material by itself.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Proxy {
    pub key: String,
    value: Raw,
}

impl Proxy {
    /// What it is told, None for one that is only a word. What has more inside is left out.
    pub fn args(&self) -> Option<Vec<(String, String)>> {
        let all: Vec<Self> = json::read(&self.value.0)?;
        Some(all.into_iter().filter_map(|arg| Some((arg.key, json::read(&arg.value.0)?))).collect())
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Material {
    pub shader: String,
    pub params: Params,
    pub proxies: Vec<Proxy>,
    pub textures: Named<Texture>,
}

impl Material {
    /// Whether the picture of a parameter holds numbers and no colours.
    pub fn is_data(&self, param: &str) -> bool {
        let green = matches!(self.params.0.get("$extractgreenalpha"), Some(Value::Text(text)) if text == "1");
        green || param.contains("normalmap") || param.contains("bumpmap")
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Bundle {
    pub id: f64,
    /// The one that is played.
    pub system: String,
    /// What the game's item schema says of the effect: `attachment`, `control_point_1`, `refire_time`.
    pub schema: Named<String>,
    pub systems: Named<Definition>,
    pub materials: Named<Material>,
}

impl Bundle {
    pub fn said(&self, name: &str) -> Option<&str> {
        self.schema.get(name).map(String::as_str)
    }
}
