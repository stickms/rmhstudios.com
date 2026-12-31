//! What a panel file says of the model in one of its panels (`CModelPanel::ParseModelInfo`,
//! `CBaseModelPanel::ApplySettings`), and which panels the game draws something of its own into.

use super::files::Block;
use super::{Light, ModelSpec};
use crate::js::{self, Named, same};
use crate::props::{Props, Reading};
use crate::state::CLASSES;
use crate::tables::Class;

/// `m_nFOV` of a `CModelPanel`, and that of a `CBaseModelPanel`'s camera.
const FOV: f64 = 54.0;
const WIDE_FOV: f64 = 30.0;

fn is_one(control: &str, of: &[&str]) -> bool {
    of.iter().any(|name| control.eq_ignore_ascii_case(name))
}

/// Whether the panel takes its model from a `model` block.
pub(super) fn has_model(control: &str) -> bool {
    is_one(control, &["cmodelpanel", "cbasemodelpanel", "cmodelimagepanel", "ctfplayermodelpanel"])
}

/// What the game draws into a panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// A class.
    Player,
    /// An item, as a model.
    Item,
    /// An item's picture.
    Icon,
}

pub fn shows(control: &str) -> Option<Shows> {
    if is_one(control, &["ctfplayermodelpanel", "cmodelpanel", "cbasemodelpanel"]) {
        Some(Shows::Player)
    } else if is_one(control, &["citemmodelpanel", "cembeddeditemmodelpanel", "cstorepreviewitempanel"]) {
        Some(Shows::Item)
    } else if is_one(control, &["cstorepreviewitemicon", "cmodelimagepanel"]) {
        Some(Shows::Icon)
    } else {
        None
    }
}

/// The class a panel's name names: `scout_model`, `ClassModelPanel_Medic`.
pub fn class_hint(name: &str) -> Option<Class> {
    let name = name.to_lowercase();
    CLASSES.into_iter().find(|class| name.contains(class.word()))
}

fn triple(text: Option<&str>) -> [f64; 3] {
    let words = js::words(js::trim(text.unwrap_or_default()));
    [0, 1, 2].map(|at| words.get(at).and_then(|word| js::number(word)).unwrap_or(0.0))
}

/// `panel` is the panel's settings with those the game's code has set, which go before the file's.
pub(super) fn model(
    entry: &Block,
    control: &str,
    panel: &Props,
    reading: Reading,
    conditions: &[String],
) -> Option<ModelSpec> {
    let env = reading.env;
    let block = |name| entry.blocks(env).into_iter().find(|child| same(child.node.key(), name));
    let model = block("model")?;
    let own = model.props(reading);
    let inside = model.blocks(env);
    let applied: Vec<_> = inside
        .iter()
        .filter(|child| conditions.contains(&child.node.key().to_lowercase()))
        .map(|child| child.props(reading))
        .collect();
    let num = |key, otherwise| applied.iter().rfind(|props| props.has(key)).unwrap_or(&own).num(key, otherwise);
    let wide_fov = !same(control, "cmodelpanel");

    let animations: Vec<_> =
        inside.iter().filter(|child| same(child.node.key(), "animation")).map(|child| child.props(reading)).collect();
    let mut sequences = Named::default();
    for animation in &animations {
        if let Some(sequence) = animation.get("sequence").filter(|sequence| !sequence.is_empty()) {
            sequences.set(animation.get("name").unwrap_or(sequence).to_lowercase(), sequence.to_lowercase());
        }
    }
    let plays = animations.iter().find(|animation| animation.bool("default", false)).or(animations.first());

    let lights = block("lights").map(|lights| lights.blocks(env)).unwrap_or_default();
    let light = lights
        .iter()
        .map(|light| light.props(reading))
        .find(|light| light.get("name").is_some_and(|name| same(name, "directional")));
    Some(ModelSpec {
        model: panel.get("modelname").or(own.get("modelname")).unwrap_or_default().to_lowercase().replace('\\', "/"),
        fov: panel.num("fov", if wide_fov { WIDE_FOV } else { FOV }),
        wide_fov,
        origin: [num("origin_x", 110.0), num("origin_y", 5.0), num("origin_z", 5.0)],
        angles: ["angles_x", "angles_y", "angles_z"].map(|key| num(key, 0.0)),
        skin: panel.num("skin", num("skin", 0.0)).max(0.0),
        spotlight: num("spotlight", 0.0) == 1.0,
        light: light
            .map(|light| Light { direction: triple(light.get("direction")), color: triple(light.get("color")) }),
        sequences,
        plays: plays.and_then(|animation| animation.get("sequence")).map(str::to_lowercase),
    })
}
