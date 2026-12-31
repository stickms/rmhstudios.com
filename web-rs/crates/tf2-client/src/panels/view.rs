//! What is over the view itself, under all panels: the picture of a condition over the whole of it, the rifle's scope
//! and its charge, the crosshair, the wedges that point to whoever hit the player, the numbers that rise, and those who
//! call for a Medic. A picture that is not there yet is left out: none of it is worth something wrong over the view.

use source_formats::math::js;
use source_sim::game::conditions::tf_cond;
use tf2_hud::js::{round, show};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{ImageOp, Panel};
use tf2_hud::scheme::Rgba;

use super::brush::{BLACK, WHITE, color, fill};
use super::elements::{Element, Env, image_op, layout_block, node, picture_at, steps, text_at, whole};
use super::files::block;
use crate::settings::Crosshair;

pub const DAMAGE: &str = "resource/ui/huddamageaccount.res";
pub const ACCOUNT: &str = "resource/ui/hudaccountpanel.res";
pub const CALLER: &str = "resource/ui/mediccallerpanel.res";

// From below to above.
const OVERLAY_Z: f64 = -300.0;
const SCOPE_Z: f64 = -200.0;
const CHARGE_Z: f64 = -190.0;
const HURT_Z: f64 = -100.0;
const CROSS_Z: f64 = -90.0;

/// `TF_SCREEN_OVERLAY_MATERIAL_*`: one at a time, and the first of these that is so.
const OVERLAYS: [(usize, &str); 7] = [
    (tf_cond::BURNING, "materials/effects/imcookin"),
    (tf_cond::URINE, "materials/effects/jarate_overlay"),
    (tf_cond::MAD_MILK, "materials/effects/milk_screen"),
    (tf_cond::GAS, "materials/effects/gas_overlay"),
    (tf_cond::BLEEDING, "materials/effects/bleed_overlay"),
    (64, "materials/effects/stealth_overlay"), // TF_COND_STEALTHED_USER_BUFF
    (tf_cond::PHASE, "materials/effects/dodge_overlay"),
];

fn overlay<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let local = env.live.local().filter(|local| local.alive)?;
    let own = &local.conditions;
    let path = match (own.ubered, local.team) {
        (true, 3) => "materials/effects/invuln_overlay_blue",
        (true, _) => "materials/effects/invuln_overlay_red",
        _ => OVERLAYS.iter().find(|(condition, _)| own.active.contains(&(*condition as i32)))?.1,
    };
    let rect = whole(env.live.screen);
    let build = move || vec![node("ScreenOverlay", rect, vec![image_op(picture_at(rect, path))])];
    env.has(path).then(|| Element::new("ScreenOverlay", OVERLAY_Z, [path, &env.size()].concat(), build))
}

/// These two have a scope, or a meter, of their own.
const CLASSIC: i32 = 1098;
const SLEEPER: i32 = 230;

/// Four corners about the middle of the screen, as wide as it is high by four to three, and black outside
/// (`CHudScope::Paint`).
fn scope<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let local = env.live.local().filter(|local| local.alive && local.conditions.zoomed)?;
    let classic = local.active_weapon.as_ref().is_some_and(|slot| slot.defindex == CLASSIC);
    // Those for a card that cannot bend light, which are the same on a flat screen.
    let path = if classic { "materials/hud/scope_sniper_alt_ul_dx80" } else { "materials/hud/scope_sniper_ul_dx80" };
    let has = env.has(path);
    let build = move || {
        let (w, h) = (env.live.screen.w, env.live.screen.h);
        let (wide, tall) = if w > h { ((h * 4.0 / 3.0).trunc(), h) } else { (w, (w * 3.0 / 4.0).trunc()) };
        let [cx, cy, hw, hh] = [w, h, wide, tall].map(|n| (n / 2.0).trunc());
        let mut ops = Vec::new();
        if has {
            // One corner, turned: the glass is as round as it is wide.
            for (x, y, rotate) in
                [(cx - hw, cy - hh, None), (cx, cy - hh, Some(1)), (cx, cy, Some(3)), (cx - hw, cy, Some(2))]
            {
                let rect = Rect { x, y, w: hw, h: hh };
                ops.push(image_op(ImageOp { rotate, ..picture_at(rect, path) }));
            }
        } else {
            ops.push(fill(Rect { x: cx - hw, y: cy, w: wide, h: 1.0 }, BLACK, 0.0));
            ops.push(fill(Rect { x: cx, y: cy - hh, w: 1.0, h: tall }, BLACK, 0.0));
        }
        let outside = [
            Rect { x: 0.0, y: 0.0, w: cx - hw, h },
            Rect { x: cx + hw, y: 0.0, w: w - cx - hw, h },
            Rect { x: 0.0, y: 0.0, w, h: cy - hh },
            Rect { x: 0.0, y: cy + hh, w, h: h - cy - hh },
        ];
        ops.extend(outside.into_iter().filter(|rect| rect.w > 0.0 && rect.h > 0.0).map(|rect| fill(rect, BLACK, 0.0)));
        vec![node("HudScope", whole(env.live.screen), ops)]
    };
    Some(Element::new("HudScope", SCOPE_Z, format!("{path}|{has}|{}", env.size()), build))
}

/// The bars to the right of the scope, which light up with the charge (`CHudScopeCharge`).
fn charge<'a>(env: Env<'a>) -> Option<Element<'a>> {
    const LAYOUT: [(&str, &str); 4] = [("xpos", "c64"), ("ypos", "c-64"), ("wide", "64"), ("tall", "128")];
    /// The bars end here. What comes after them is lit only by all of it.
    const BARS_END: f64 = 0.56;
    /// The grey of what is not lit.
    const DIM: f64 = 99.0 / 255.0;
    let local = env.live.local().filter(|local| local.alive && local.conditions.zoomed)?;
    let charge = local.meters.sniper_charge?;
    let sleeper = local.active_weapon.as_ref().is_some_and(|slot| slot.defindex == SLEEPER);
    let path =
        if sleeper { "materials/hud/sniperscope_numbers3_lit" } else { "materials/hud/sniperscope_numbers2_lit" };
    if !env.has(path) {
        return None;
    }
    let (_, rect) = layout_block(&env.live, "HudScopeCharge", &LAYOUT);
    // The white edge of the picture.
    let share = (4.0 + 12.5 * charge.clamp(0.0, 1.0)) / 32.0;
    let edge = round(rect.w * if charge >= 1.0 { 1.0 } else { share });
    let build = move || {
        let part = |id: &str, from: f64, to: f64, alpha: f64| {
            let at = Rect { x: rect.x + from, w: to - from, ..rect };
            let ops = vec![image_op(picture_at(rect, path))];
            Panel { alpha: Some(alpha), clip: Some(at), ..node(id, at, ops) }
        };
        if charge >= 1.0 {
            return vec![part("HudScopeCharge/lit", 0.0, rect.w, 1.0)];
        }
        let end = round(rect.w * BARS_END);
        vec![part("HudScopeCharge/lit", 0.0, edge, 1.0), part("HudScopeCharge/dim", edge, end, DIM)]
    };
    Some(Element::new("HudScopeCharge", CHARGE_Z, format!("{path}|{rect:?}|{edge}"), build))
}

/// The first three numbers of a colour in CSS.
fn rgb(css: &str) -> Rgba {
    let numbers = css.split(|c: char| !c.is_ascii_digit()).filter(|part| !part.is_empty());
    let mut numbers = numbers.take(3).filter_map(|part| part.parse::<f64>().ok());
    match (numbers.next(), numbers.next(), numbers.next()) {
        (Some(r), Some(g), Some(b)) => Rgba { r, g, b, a: 255.0 },
        _ => color(200, 200, 200),
    }
}

/// The player's own, when it is one of the game's pictures.
fn cross<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let own = env.page.cross.as_ref().filter(|own| Crosshair::read(&own.style).is_some_and(Crosshair::is_picture))?;
    let local = env.live.local().filter(|local| local.alive)?;
    if local.conditions.zoomed || local.conditions.taunting {
        return None;
    }
    // The scale counts in pixels: at 32 the picture is as large as it is.
    let size = round(32.0 * own.scale).max(8.0);
    let usual = own.style == "default";
    let icon = env.icons.get("crosshair_default").filter(|_| usual);
    let path = icon.map_or_else(|| ["materials/vgui/crosshairs/", &own.style].concat(), |icon| icon.path.clone());
    let sheet = if usual && icon.is_none() { None } else { (env.images)(&path) };
    let [cx, cy] = [env.live.screen.w, env.live.screen.h].map(|n| (n / 2.0).trunc());
    let half = (size / 2.0).trunc();
    let rect = Rect { x: cx - half, y: cy - half, w: size, h: size };
    let key = format!("{path}|{}|{}|{rect:?}", sheet.is_some(), own.color);
    let build = move || {
        let tint = rgb(&own.color);
        let ops = match (sheet, icon) {
            (Some((w, h)), Some(icon)) => {
                let k = size / icon.w;
                let at = Rect { x: rect.x - icon.x * k, y: rect.y - icon.y * k, w: w * k, h: h * k };
                vec![image_op(ImageOp { tint: Some(tint), ..picture_at(at, path.clone()) })]
            }
            (Some(_), None) => vec![image_op(ImageOp { tint: Some(tint), ..picture_at(rect, path.clone()) })],
            // A plain cross, so that there is always something to aim with.
            _ => {
                let thick = round(size / 16.0).max(1.0);
                let arm = round(size / 4.0);
                let half = (thick / 2.0).trunc();
                let (across, down) =
                    (Rect { y: cy - half, w: arm, h: thick, ..rect }, Rect { x: cx - half, w: thick, h: arm, ..rect });
                let far = size - arm;
                [across, across.moved(far, 0.0), down, down.moved(0.0, far)].map(|line| fill(line, tint, 0.0)).to_vec()
            }
        };
        vec![Panel { clip: Some(rect), ..node("HudCrosshair", rect, ops) }]
    };
    Some(Element::new("HudCrosshair", CROSS_Z, key, build))
}

/// A wedge for each hit, larger and longer for a harder one (`CHudDamageIndicator::Paint`).
fn hurts<'a>(env: Env<'a>, out: &mut Vec<Element<'a>>) {
    const PATH: &str = "materials/vgui/damageindicator";
    let state = env.live.state;
    if state.hurts.is_empty() || !env.live.local().is_some_and(|local| local.alive) || !env.has(PATH) {
        return;
    }
    let (own, _) = layout_block(&env.live, "HudDamageIndicator", &[]);
    let of = |key: &str, otherwise| own.num(key, otherwise);
    let scale = env.live.screen.h / 480.0;
    for hurt in &state.hurts {
        let part = (hurt.amount / of("maximumdamage", 100.0)).min(1.0);
        let between = |from: (&str, f64), to: (&str, f64), part: f64| {
            let from = of(from.0, from.1);
            from + (of(to.0, to.1) - from) * part
        };
        let life = between(("minimumtime", 1.0), ("maximumtime", 2.0), part);
        let age = (state.now - hurt.at).max(0.0);
        if age >= life {
            continue;
        }
        let w = (between(("minimumwidth", 10.0), ("maximumwidth", 100.0), part) * scale).trunc();
        let h = (between(("minimumheight", 20.0), ("maximumheight", 100.0), part) * scale).trunc();
        let moved = if env.live.still { 1.0 } else { (age / of("traveltime", 0.1)).min(1.0) };
        let radius = between(("startradius", 140.0), ("endradius", 120.0), moved) * scale;
        let (past, fades) = (age / life, of("fadeoutpercentage", 0.7));
        let alpha = if past <= fades { 1.0 } else { steps(1.0 - (past - fades) / (1.0 - fades), 20.0) };
        if alpha <= 0.0 {
            continue;
        }
        let angle = round(hurt.angle);
        let a = angle * std::f64::consts::PI / 180.0;
        let x = (env.live.screen.w / 2.0 + radius * js::sin(a)).trunc();
        let y = (env.live.screen.h / 2.0 - radius * js::cos(a)).trunc();
        let id = ["HudDamageIndicator/", &hurt.id.to_string()].concat();
        let own = id.clone();
        let build = move || {
            let reach = (js::hypot(&[w, h]) / 2.0).ceil() + 1.0;
            let rect = Rect { x: x - reach, y: y - reach, w: reach * 2.0, h: reach * 2.0 };
            let at = Rect { x: x - w / 2.0, y: y - h / 2.0, w, h };
            let ops = vec![image_op(ImageOp { angle: Some(angle), ..picture_at(at, PATH) })];
            vec![Panel { alpha: Some(alpha), ..node(&own, rect, ops) }]
        };
        out.push(Element::new(id, HURT_Z, format!("{x}|{y}|{w}|{h}|{angle}|{alpha}"), build));
    }
}

/// A number that rises, and fades in the second half of its time.
struct Rising {
    id: String,
    words: String,
    font: String,
    color: Rgba,
    x: f64,
    y: f64,
    past: f64,
}
/// `delta_lifetime`.
const RISING_SECONDS: f64 = 1.5;

fn rising<'a>(env: Env<'a>, one: Rising) -> Option<Element<'a>> {
    let alpha = if one.past <= 0.5 { 1.0 } else { steps(1.0 - (one.past - 0.5) / 0.5, 20.0).max(0.0) };
    if alpha <= 0.0 || one.past >= 1.0 {
        return None;
    }
    let key = format!("{}|{}|{}|{alpha}|{}|{:?}", one.words, one.x, one.y, one.font, one.color);
    let id = one.id.clone();
    let build = move || {
        let face = env.face(env.live.source.scheme, &one.font);
        let wide = (env.width)(&one.words, &face);
        let rect = Rect { x: one.x, y: one.y, w: wide + 4.0, h: face.px.ceil() + 4.0 };
        let ops = vec![text_at(one.x, one.y, wide, &one.words, &face, one.color)];
        vec![Panel { alpha: Some(alpha), ..node(&one.id, rect, ops) }]
    };
    Some(Element::new(id, 0.0, key, build))
}

/// The damage done, from over the head of whoever it was done to (`CDamageAccountPanel`).
fn damage<'a>(env: Env<'a>, out: &mut Vec<Element<'a>>) {
    let state = env.live.state;
    let shown = env.page.damage_numbers && env.live.local().is_some_and(|local| local.alive);
    if !shown || state.damage_numbers.is_empty() {
        return;
    }
    let own = block(env.live.source, DAMAGE, "CDamageAccountPanel").unwrap_or_default();
    for number in &state.damage_numbers {
        let Some(at) = number.screen else { continue };
        let (key, usual) = if number.crit == 0 {
            ("delta_item_font", "HudFontSmall")
        } else {
            ("delta_item_font_big", "HudFontMedium")
        };
        out.extend(rising(
            env,
            Rising {
                id: ["CDamageAccountPanel/", &number.id.to_string()].concat(),
                words: ["-", &show(number.amount)].concat(),
                font: own.get(key).unwrap_or(usual).to_owned(),
                // `hud_combattext_red` and the like, whatever the panel says.
                color: color(255, 0, 0),
                x: (at.x * env.live.screen.w).trunc(),
                y: (at.y * env.live.screen.h).trunc(),
                past: (state.now - number.at) / RISING_SECONDS,
            },
        ));
    }
}

/// Metal that came or went, over the count of it (`CHudAccountPanel`).
fn metal<'a>(env: Env<'a>, out: &mut Vec<Element<'a>>) {
    const LAYOUT: [(&str, &str); 4] = [("xpos", "r162"), ("ypos", "r152"), ("wide", "116"), ("tall", "180")];
    let state = env.live.state;
    if state.metal_deltas.is_empty() || !env.live.local().is_some_and(|local| local.alive) {
        return;
    }
    let own = block(env.live.source, ACCOUNT, "CHudAccountPanel").unwrap_or_default();
    let (_, rect) = layout_block(&env.live, "CHudAccountPanel", &LAYOUT);
    let of = |key: &str, otherwise| env.units(own.num(key, otherwise));
    let from = (of("delta_item_x", 28.0), of("delta_item_start_y", 90.0));
    let to_x = if own.has("delta_item_end_x") { of("delta_item_end_x", 28.0) } else { from.0 };
    let to = (to_x, of("delta_item_end_y", 70.0));
    for delta in &state.metal_deltas {
        let past = (state.now - delta.at) / RISING_SECONDS;
        let at = if env.live.still { 1.0 } else { past };
        let came = delta.amount > 0.0;
        out.extend(rising(
            env,
            Rising {
                id: ["CHudAccountPanel/", &delta.id.to_string()].concat(),
                words: [if came { "+" } else { "" }, &show(delta.amount)].concat(),
                font: own.get("delta_item_font").unwrap_or("HudFontMedium").to_owned(),
                color: if came {
                    env.color(own.get("positivecolor"), color(0, 255, 0))
                } else {
                    env.color(own.get("negativecolor"), color(255, 0, 0))
                },
                x: rect.x + (from.0 + (to.0 - from.0) * at).trunc(),
                y: rect.y + (from.1 + (to.1 - from.1) * at).trunc(),
                past,
            },
        ));
    }
}

/// Someone out of sight who calls (`CTFMedicCallerPanel`): on a circle about the middle with an arrow, or faintly over
/// him when he is in front but behind something.
fn callers<'a>(env: Env<'a>, out: &mut Vec<Element<'a>>) {
    const ARROW: &str = "materials/hud/medic_arrow";
    let (sw, sh) = (env.live.screen.w, env.live.screen.h);
    if env.live.state.callers.is_empty() || (env.live.source.read)(CALLER).is_none() {
        return;
    }
    let (across, down) = (move |n: f64| (n * sw / 640.0).trunc(), move |n: f64| (n * sh / 480.0).trunc());
    for caller in &env.live.state.callers {
        let a = round(caller.angle) * std::f64::consts::PI / 180.0;
        let (cx, cy) = match caller.screen {
            Some(at) => (at.x * sw, at.y * sh),
            None => (sw / 2.0 + down(100.0) * js::sin(a), sh / 2.0 - down(100.0) * js::cos(a)),
        };
        let (cx, cy) = (cx.trunc(), cy.trunc());
        let scale = steps(caller.scale, 20.0);
        let hurt = steps(caller.hurt + 75.0 / 255.0, 20.0).min(1.0);
        let right = caller.angle > 0.0;
        let over = caller.screen.is_some();
        let id = ["MedicCallerPanel/", &caller.id.to_string()].concat();
        let key =
            format!("{cx}|{cy}|{scale}|{hurt}|{}|{}|{over}|{right}|{}", caller.burning, caller.bleeding, env.size());
        let own = id.clone();
        let build = move || {
            let (wide, tall) = (across(56.0), down(48.0));
            let half = |n: f64| (n / 2.0).trunc();
            let rect = Rect { x: cx - half(wide), y: cy - half(tall), w: wide, h: tall };
            let part = |name: &str, on: bool, alpha: f64| {
                let props = block(env.live.source, CALLER, name).filter(|_| on)?;
                let image = props.get("image").filter(|image| !image.is_empty())?;
                let size = |key| (env.units(props.num(key, 30.0)) * scale).trunc();
                let (w, h) = (size("wide"), size("tall"));
                let at = Rect { x: cx - half(w), y: cy - half(h), w, h };
                let path = ["materials/", image.strip_prefix("../").unwrap_or(image)].concat().to_lowercase();
                let alpha = alpha * if over { 92.0 / 255.0 } else { 1.0 };
                let id = [&own, "/", name].concat();
                Some(Panel {
                    alpha: Some(alpha),
                    clip: Some(rect),
                    ..node(&id, at, vec![image_op(picture_at(at, path))])
                })
            };
            let mut out: Vec<Panel> = [
                part("CallerBG", true, 1.0),
                part("CallerBurning", caller.burning, 1.0),
                part("CallerHealth", true, hurt),
                part("CallerBleeding", caller.bleeding, 1.0),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !over {
                let (w, h) = (across(16.0), down(24.0));
                let x = if right { rect.x + wide - w } else { rect.x };
                let at = Rect { x, y: rect.y + half(tall - h), w, h };
                let op = ImageOp { tint: Some(WHITE), rotate: (!right).then_some(3), ..picture_at(at, ARROW) };
                out.push(node(&[&own, "/arrow"].concat(), at, vec![image_op(op)]));
            }
            out
        };
        out.push(Element::new(id, 0.0, key, build));
    }
}

pub fn elements<'a>(env: Env<'a>) -> Vec<Element<'a>> {
    let mut out: Vec<_> = [overlay(env), scope(env), charge(env), cross(env)].into_iter().flatten().collect();
    hurts(env, &mut out);
    damage(env, &mut out);
    metal(env, &mut out);
    callers(env, &mut out);
    out
}
