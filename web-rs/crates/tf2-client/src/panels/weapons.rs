//! The row of weapons down the right edge (`tf_hud_weaponselection.cpp`): the marked one is larger and on the team's
//! colour. Each has its picture, its name and the number of its key.

use source_sim::constants::TF_TEAM_BLUE;
use tf2_hud::js::{round, show};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{ImageOp, Nine, Op, Panel};

use super::brush::color;
use super::elements::{Element, Env, image_op, layout_block, node, picture_at, text_at};
use crate::hud::state::Slot;

/// The picture of an item, by its number.
pub fn item_icon(defindex: i32) -> String {
    ["materials/rmh/items/", &defindex.to_string()].concat()
}

struct Sizes {
    small: (f64, f64),
    large: (f64, f64),
    gap: f64,
    margin: f64,
}

/// `ComputeSlotLayout`, in pixels.
fn places(count: usize, marked: Option<usize>, w: f64, h: f64, sizes: &Sizes) -> Vec<Rect> {
    let Sizes { small, large, gap, margin } = sizes;
    let all = ((count as f64 - 1.0) * (small.1 + gap) + large.1).trunc();
    let mut y = ((h - all) / 2.0).trunc();
    let right = (w - gap - margin).trunc();
    let one = |at: usize| {
        let (w, h) = if Some(at) == marked { *large } else { *small };
        let place = Rect { x: (right - (w + gap)).trunc(), y, w: w.trunc(), h: h.trunc() };
        y = (y + h + gap).trunc();
        place
    };
    (0..count).map(one).collect()
}

pub fn element<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let all = env.live.state.weapon_selection.as_ref().filter(|all| !all.weapons.is_empty())?;
    let local = env.live.local().filter(|local| local.alive)?;
    let (own, _) = layout_block(&env.live, "HudWeaponSelection", &[]);
    let marked = all.weapons.iter().position(|slot| slot.slot == all.selected);
    let blue = local.team == TF_TEAM_BLUE;
    let has = move |slot: &Slot| env.has(&item_icon(slot.defindex));
    let mut key = format!("{}|{marked:?}|{}|{blue}", env.size(), all.demo);
    for slot in &all.weapons {
        key.push_str(&format!("|{}:{}:{}:{}:{}", slot.slot, slot.defindex, slot.name, slot.empty, has(slot)));
    }
    let z = own.num("zpos", 0.0);
    let build = move || {
        let scheme = env.live.source.scheme;
        let screen = env.live.screen;
        let u = |key: &str, otherwise| env.units(own.num(key, otherwise));
        let small = (u("smallboxwide", 72.0), u("smallboxtall", 54.0));
        let sizes = Sizes {
            small,
            large: (u("largeboxwide", 110.0), u("largeboxtall", 77.0)),
            gap: u("boxgap", 4.0),
            margin: u("rightmargin", 0.0),
        };
        let places = places(all.weapons.len(), marked, screen.w, screen.h, &sizes);
        let face = env.face(scheme, own.get("numberfont").unwrap_or("HudSelectionText"));
        let tan = color(251, 235, 202);
        let number = env.color(Some(own.get("numbercolor").unwrap_or("SelectionNumberFg")), tan);
        let (across, down) = (|n: f64| n * screen.w / 640.0, |n: f64| n * screen.h / 480.0);
        let one = |(at, (slot, place)): (usize, (&Slot, Rect))| {
            let on = Some(at) == marked;
            let mut ops = Vec::new();
            let border = match (on, blue) {
                (false, _) => "TFFatLineBorder",
                (true, true) => "TFFatLineBorderBlueBG",
                (true, false) => "TFFatLineBorderRedBG",
            };
            if let Some(art) = scheme.border(Some(border)).and_then(|border| border.image.as_ref()) {
                let name = art.name.strip_prefix("../").unwrap_or(&art.name);
                let nine = Nine { src: art.src_corner, draw: art.draw_corner.map(|n| env.units(n)) };
                let path = ["materials/", name].concat().to_lowercase();
                ops.push(image_op(ImageOp { nine: Some(nine), ..picture_at(place, path) }));
            }
            if has(slot) {
                let five = env.units(5.0);
                let rect = Rect { y: place.y + five - (five / 2.0).trunc(), ..place };
                ops.push(image_op(ImageOp { item: true, ..picture_at(rect, item_icon(slot.defindex)) }));
            }
            ops.extend(name(&env, &slot.name, place));
            if on && slot.empty {
                let words = env.live.say("TF_OUT_OF_AMMO", "OUT OF AMMO", &[]);
                let face = env.face(scheme, own.get("textfont").unwrap_or("HudSelectionText"));
                let wide = (env.width)(&words, &face);
                let x = (place.x + place.w / 2.0 - wide / 2.0).trunc();
                ops.push(text_at(x, place.y + u("errorypos", 48.0), wide, &words, &face, color(255, 0, 0)));
            }
            if !all.demo {
                let words = show(f64::from(slot.slot) + 1.0);
                let from = if on { place.x + place.w } else { place.x + small.0 };
                let x = (from - across(5.0) - u("selectionnumberxpos", 12.0)).trunc();
                let y = (place.y + down(5.0) + u("selectionnumberypos", 4.0)).trunc();
                ops.push(text_at(x, y, (env.width)(&words, &face), &words, &face, number));
            }
            let id = ["HudWeaponSelection/", &slot.slot.to_string()].concat();
            Panel { clip: Some(place), ..node(&id, place, ops) }
        };
        all.weapons.iter().zip(places).enumerate().map(one).collect()
    };
    Some(Element { clear: true, ..Element::new("HudWeaponSelection", z, key, build) })
}

/// The largest of three fonts that the name fits in, above the lower edge (`CItemModelPanel::ResizeLabels`).
fn name(env: &Env, name: &str, place: Rect) -> Vec<Op> {
    if name.is_empty() {
        return Vec::new();
    }
    let (w, h) = (env.live.screen.w, env.live.screen.h);
    // `ATTRIB_LABEL_INDENT` on each side.
    let room = place.w - (5.0 * w / 640.0).trunc() * 2.0;
    let fonts = ["ItemFontNameLarge", "ItemFontNameSmall", "ItemFontNameSmallest"];
    let mut face = env.face(env.live.source.scheme, fonts[0]);
    for font in &fonts[1..] {
        if (env.width)(name, &face) <= room {
            break;
        }
        face = env.face(env.live.source.scheme, font);
    }
    let mut lines: Vec<String> = Vec::new();
    for word in name.split(' ') {
        let joined = lines.last().map(|last| [last, " ", word].concat());
        match (lines.last_mut(), joined) {
            (Some(last), Some(joined)) if (env.width)(&joined, &face) <= room => *last = joined,
            _ => lines.push(word.to_owned()),
        }
    }
    let high = round(face.px);
    let top = place.y + place.h - lines.len() as f64 * high - (8.0 * h / 480.0).trunc();
    let one = |(at, line): (usize, &String)| {
        let wide = (env.width)(line, &face);
        let x = (place.x + (place.w - wide) / 2.0).trunc();
        text_at(x, top + at as f64 * high, wide, line, &face, color(251, 235, 202))
    };
    lines.iter().enumerate().map(one).collect()
}
