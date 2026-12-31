//! How a menu model's materials are drawn, on top of what every model gets (render/panels/panel-look.ts):
//! `$color2`, which gives each of the medal's metals and enamels its colour over one shared texture; and while a
//! texture is not published, the model's shape in the colour of the thing it is.

use crate::entities::model_material::{MaterialDesc, srgb_to_linear};

enum Name {
    Has(&'static str),
    Ends(&'static str),
}
use Name::{Ends, Has};

type Colors = &'static [(&'static [Name], [u8; 3])];

/// By the material's name: TF2's brown rooms, team doors and film screen.
const SURFACES: Colors = &[
    (&[Has("wall")], [84, 73, 60]),
    (&[Has("blackboard")], [46, 44, 40]),
    (&[Has("filmscreen_dark")], [20, 19, 18]),
    (&[Has("filmscreen")], [196, 188, 170]),
    (&[Has("class_select")], [52, 45, 38]),
    (&[Has("tv_")], [150, 190, 200]),
    (&[Has("_blue")], [88, 133, 162]),
    (&[Has("_red")], [184, 56, 59]),
];
/// Then by the model's.
const MODELS: Colors = &[
    (&[Ends("_blue.mdl")], [88, 133, 162]),
    (&[Ends("_red.mdl")], [184, 56, 59]),
    (&[Ends("_random.mdl"), Has("arenadoor")], [150, 128, 92]),
    (&[Ends("_spectate.mdl")], [120, 106, 84]),
];
/// The Competitive medal's parts, whose colours are all in their textures.
const MEDAL: Colors = &[
    (&[Has("_bronze")], [158, 104, 62]),
    (&[Has("_silver")], [172, 178, 186]),
    (&[Has("_gold")], [208, 164, 66]),
    (&[Has("brassknuckles"), Has("skullcrown")], [190, 150, 70]),
    (&[Has("knife"), Has("pistol"), Has("rifles")], [150, 154, 160]),
    (&[Has("_box")], [54, 48, 44]),
    (&[Has("_logo")], [80, 86, 96]),
    (&[Has("_laurels")], [82, 118, 62]),
    (&[Has("_metal")], [98, 102, 110]),
];
/// The signs over the doors, which carry black words.
const OTHER: [u8; 3] = [160, 140, 110];

fn first(list: Colors, name: &str) -> Option<[u8; 3]> {
    let matches = |n: &Name| match n {
        Has(s) => name.contains(s),
        Ends(s) => name.ends_with(s),
    };
    list.iter().find(|(names, _)| names.iter().any(matches)).map(|r| r.1)
}

fn linear(c: [u8; 3]) -> [f32; 3] {
    c.map(|v| srgb_to_linear(f64::from(v) / 255.0) as f32)
}

/// The material a menu draws `m` with; `color2` is its glTF material's extra.
pub fn panel_look(model: &str, m: &MaterialDesc, color2: Option<[f64; 3]>) -> MaterialDesc {
    let metal = model.contains("badge");
    let plain = !m.has_map;
    let mut out = m.clone();
    if !plain && !metal {
        return out;
    }
    // The medal's glow is `$selfIllumFresnel`, which the model material has no notion of: its alpha is the shine's
    // mask, not a lamp.
    out.self_illum = false;
    if metal && let Some(tint) = color2 {
        out.color = tint.map(|c| srgb_to_linear(c) as f32);
    }
    if plain {
        let name = m.name.to_lowercase();
        if metal {
            if color2.is_none() {
                out.color = linear(first(MEDAL, &name).unwrap_or(OTHER));
            }
            out.phong = [18.0, 1.6, 0.0, 1.0];
            out.fresnel = [0.7, 0.8, 1.0];
        } else if m.additive {
            // A light's glow is all in its texture: without it, the card it is painted on adds nothing.
            out.color = [0.0; 3];
        } else {
            out.color = linear(first(SURFACES, &name).or_else(|| first(MODELS, model)).unwrap_or(OTHER));
        }
    }
    out
}
