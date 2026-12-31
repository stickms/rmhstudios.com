//! Which files a player and an item are shown with, which clip plays, and how a file's materials are dressed: the team,
//! the paint, the festive lights. The asset sync makes the files (`scripts/tf2-assets`) and notes on each material what
//! can be changed on it (`extras`), which the scene reads as [`MaterialExtras`].

use std::cmp::Ordering;

use kit::names;
use serde::Deserialize;

use crate::catalog::{Held, LISTS, TfClass};
use crate::named::Named;

// ── Files ───────────────────────────────────────────────────────────────────────────────────────────────────────────

pub const MODELS_URL: &str = "/api/tf2-loadout/models";

/// What `/api/tf2-loadout/models` answers.
#[derive(Deserialize)]
struct Names {
    ids: Vec<String>,
}

/// The names of the models there are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModelIds(Vec<String>);

impl<'de> Deserialize<'de> for ModelIds {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Names::deserialize(from).map(|names| Self::new(names.ids))
    }
}

impl ModelIds {
    pub fn new(mut ids: Vec<String>) -> Self {
        ids.sort_unstable();
        Self(ids)
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.binary_search_by(|had| had.as_str().cmp(name)).is_ok()
    }

    /// The model of an item as `class` wears it in `style`: the style's own file, the class's own, or the one for all.
    pub fn pick(&self, item: i32, class: Option<TfClass>, style: Option<i32>) -> Option<String> {
        let stem = item.to_string();
        let class = class.map_or_else(String::new, |class| ["_", class.word()].concat());
        let style = style.filter(|style| *style > 0).map_or_else(String::new, |n| ["_s", &n.to_string()].concat());
        // With no class or no style some of these are the same name twice, which changes nothing.
        [[class.as_str(), style.as_str()], ["", &style], [&class, ""], ["", ""]]
            .into_iter()
            .map(|[class, style]| [&stem, class, style].concat())
            .find(|name| self.has(name))
    }

    /// The body of a class.
    pub fn class(&self, class: TfClass) -> Option<String> {
        let name = ["class_", class.word()].concat();
        self.has(&name).then_some(name)
    }
}

fn file_url(name: &str, end: &str) -> String {
    [MODELS_URL, "/", name, end, "?v=", &LISTS.builder.to_string()].concat()
}
pub fn model_url(name: &str) -> String {
    file_url(name, ".glb")
}
pub fn anim_url(class: TfClass, clip: &str) -> String {
    model_url(&["anim_", class.word(), "_", clip].concat())
}
pub fn anims_url() -> String {
    file_url("anims", ".json")
}

// ── Clips ───────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Which clips each class has, and the one a taunt plays. A server the files were not made for yet has none, and the
/// player stands still.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct AnimIndex {
    /// The clip in the body's own file, played whenever nothing else is.
    pub idle: String,
    pub clips: Named<Vec<String>>,
    /// By the taunt's item, then by class.
    pub taunts: Named<Named<String>>,
}

impl AnimIndex {
    fn has(&self, class: TfClass, clip: &str) -> bool {
        self.clips.get(class.word()).is_some_and(|all| all.iter().any(|had| had == clip))
    }

    /// The clip a taunt plays for `class`.
    pub fn taunt(&self, item: i32, class: TfClass) -> Option<&str> {
        let clip = self.taunts.get(item.to_string().as_str())?.get(class.word())?;
        self.has(class, clip).then_some(clip)
    }

    /// Every clip of `class`: the taunts, then the rest, each in the order of the alphabet.
    pub fn of(&self, class: TfClass) -> Vec<&str> {
        let mut all: Vec<&str> =
            self.clips.get(class.word()).map_or(&[][..], Vec::as_slice).iter().map(String::as_str).collect();
        let taunt = |clip: &str| clip.starts_with("taunt") || clip.contains("_taunt");
        all.sort_by(|a, b| taunt(b).cmp(&taunt(a)).then_with(|| compare(a, b)));
        all
    }

    /// The clip to stand with a weapon in, or None when the idle does. The idle is the pose of the loadout screen: with
    /// a primary, but for the Medic, who has his medigun.
    pub fn stance(&self, class: TfClass, stance: Option<Held>) -> Option<String> {
        let idle = if class == TfClass::Medic { Held::Secondary } else { Held::Primary };
        let clip = ["stand_", stance.filter(|stance| *stance != idle)?.word()].concat();
        self.has(class, &clip).then_some(clip)
    }

    /// What the player does: the clip picked from the list, else the taunt, else a stance.
    pub fn playing(
        &self,
        class: TfClass,
        picked: Option<&str>,
        taunt: Option<i32>,
        stance: Option<Held>,
    ) -> Option<String> {
        let picked = picked.filter(|clip| self.has(class, clip));
        picked
            .or_else(|| self.taunt(taunt?, class))
            .map(str::to_owned)
            .or_else(|| self.stance(class, stance))
    }
}

/// `localeCompare` for the names of clips, which are small letters, digits and signs: signs go before digits.
fn compare(a: &str, b: &str) -> Ordering {
    let key = |b: u8| (b.is_ascii_alphanumeric(), b != b'_', b);
    a.bytes().map(key).cmp(b.bytes().map(key))
}

/// `taunt_rps_start` as "Taunt rps start".
pub fn clip_label(clip: &str) -> String {
    let words: Vec<&str> = clip.split(['_', ' ']).filter(|word| !word.is_empty()).collect();
    let words = words.join(" ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| first.to_uppercase().chain(chars).collect())
}

// ── Teams and paint ─────────────────────────────────────────────────────────────────────────────────────────────────

names!(Team { Red = "red", Blu = "blu" });

impl Team {
    /// Of the game's own numbers: 3 is BLU, and all others wear RED.
    pub fn of(number: i32) -> Self {
        if number == 3 { Self::Blu } else { Self::Red }
    }
}

/// What BLU changes on a material. The pictures are numbers of the file's textures: they are read when BLU is first
/// shown, so that a player on RED never waits for them.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TeamVariant {
    pub base_color_texture: Option<usize>,
    pub emissive_texture: Option<usize>,
    /// sRGB, 0 to 1.
    pub tint_default: Option<Vec<f64>>,
    pub tint_replace: Option<f64>,
    /// Linear, 0 to 1.
    pub base_color: Option<Vec<f64>>,
}

/// What the converter notes on a material.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MaterialExtras {
    /// Paint goes on it.
    pub tint: bool,
    /// The colour it has with no paint, sRGB, 0 to 1.
    pub tint_default: Option<Vec<f64>>,
    /// How much the paint takes the place of the material's own colour, and not only tints it.
    pub tint_replace: Option<f64>,
    /// Paint goes on all of it, not where its picture's alpha says.
    pub tint_whole: bool,
    /// Shown on a festive weapon alone.
    pub festive: bool,
    /// Something hung on a weapon, which a war paint leaves as it is.
    pub attachment: bool,
    pub blu: Option<TeamVariant>,
}

/// The textures of a file BLU needs, in the order they are first named.
pub fn team_textures<'a>(materials: impl IntoIterator<Item = &'a MaterialExtras>) -> Vec<usize> {
    let mut out = Vec::new();
    for blu in materials.into_iter().filter_map(|extras| extras.blu.as_ref()) {
        for at in [blu.base_color_texture, blu.emissive_texture].into_iter().flatten() {
            if !out.contains(&at) {
                out.push(at);
            }
        }
    }
    out
}

/// What the shader mixes a painted material with: `mix(own * color, color, replace)`, by the picture's alpha when
/// `masked`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    /// Linear.
    pub color: [f64; 3],
    pub replace: f64,
    pub masked: bool,
}

/// How a material is drawn. `None` is what the file has.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Dress {
    pub map: Option<usize>,
    pub emissive: Option<usize>,
    /// Linear.
    pub color: Option<[f64; 3]>,
    pub paint: Option<Paint>,
}

impl MaterialExtras {
    /// The material on `team`, painted `tint` (`#rrggbb`). One of BLU's pictures that is not `ready` is RED's for now.
    pub fn dress(&self, team: Team, tint: Option<&str>, ready: impl Fn(usize) -> bool) -> Dress {
        let blu = self.blu.as_ref().filter(|_| team == Team::Blu);
        let own = self.tint_default.as_deref();
        let fallback = blu.and_then(|blu| blu.tint_default.as_deref()).or(own).and_then(rgb);
        let paint = self.tint.then(|| Paint {
            color: tint.and_then(hex).or(fallback).unwrap_or([1.0; 3]).map(linear),
            replace: blu.and_then(|blu| blu.tint_replace).or(self.tint_replace).unwrap_or(0.0),
            masked: !self.tint_whole,
        });
        let picture = |at: Option<usize>| at.filter(|at| ready(*at));
        Dress {
            map: blu.and_then(|blu| picture(blu.base_color_texture)),
            emissive: blu.and_then(|blu| picture(blu.emissive_texture)),
            color: blu.and_then(|blu| rgb(blu.base_color.as_deref()?)),
            paint,
        }
    }

    /// Whether it is seen at all on a weapon with its lights on, or off.
    pub fn seen(&self, festive: bool) -> bool {
        festive || !self.festive
    }
}

/// The one material of a weapon a war paint's picture goes on: the first with a picture that is the weapon's own. The
/// game's weapons have one texture.
pub fn war_paint_material<'a>(materials: impl IntoIterator<Item = (&'a MaterialExtras, bool)>) -> Option<usize> {
    materials.into_iter().position(|(extras, map)| map && !extras.attachment)
}

fn rgb(parts: &[f64]) -> Option<[f64; 3]> {
    parts.try_into().ok()
}

/// `#rrggbb`, 0 to 1.
fn hex(text: &str) -> Option<[f64; 3]> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let all = u32::from_str_radix(digits, 16).ok()?;
    Some([all >> 16, all >> 8 & 255, all & 255].map(|part| f64::from(part) / 255.0))
}

fn linear(c: f64) -> f64 {
    if c < 0.04045 { c * 0.077_399_380_8 } else { (c * 0.947_867_298_6 + 0.052_132_701_4).powf(2.4) }
}
