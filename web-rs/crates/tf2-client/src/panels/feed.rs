//! The kill feed (`CHudBaseDeathNotice::Paint`): rows from above, each as wide as its words and against the right edge,
//! the weapon's icon as high as the line less two, a glow behind it for a crit, and light rows for those with the player
//! in them.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::round;
use tf2_hud::layout::Rect;
use tf2_hud::scheme::Rgba;

use super::Live;
use super::brush::{WHITE, color, fill};
use super::death::SPECTATOR;
use super::elements::{Element, Env, layout_block, node, text_at};
use super::files::{Icon, block, death_icon};
use crate::hud::kills::SKULL;
use crate::hud::state::Kill;

const LAYOUT: [(&str, &str); 4] = [("xpos", "r640"), ("ypos", "18"), ("wide", "628"), ("tall", "468")];

fn words(live: &Live, raw: Option<&str>) -> String {
    let raw = raw.unwrap_or_default();
    raw.strip_prefix('#').map_or_else(|| raw.to_owned(), |token| live.say(token, token, &[]))
}

/// What a row says from the left on: who, how, and to whom.
fn row(live: &Live, kill: &Kill) -> [String; 3] {
    let assister = kill.assister.as_ref().map(|party| party.name.as_str());
    let killer = if kill.self_inflicted {
        // Someone who helped is named all the same, after nobody.
        assister.map(|name| [" + ", name].concat()).unwrap_or_default()
    } else if let Some(cappers) = &kill.cappers {
        cappers.join(", ")
    } else {
        let names = [kill.attacker.as_ref().map(|party| party.name.as_str()), assister];
        names.into_iter().flatten().filter(|name| !name.is_empty()).collect::<Vec<_>>().join(" + ")
    };
    let victim = match &kill.subject {
        None => kill.victim.name.clone(),
        Some(subject) if kill.victim.name.is_empty() => words(live, Some(subject)),
        Some(subject) => [&words(live, Some(subject)), " (", &kill.victim.name, ")"].concat(),
    };
    [killer, words(live, kill.info.as_deref()), victim]
}

/// Below the bar of one who watches, while that is up (`GetDeathMessageStartHeight`).
fn start(env: &Env) -> f64 {
    let two = env.units(2.0);
    let Some(local) = env.live.local() else { return two };
    if local.team >= 2 && (local.alive || env.live.state.freezecam.is_some()) {
        return two;
    }
    two + block(env.live.source, SPECTATOR, "topbar").map_or(0.0, |bar| env.units(bar.num("tall", 0.0)))
}

pub fn element<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let feed = &env.live.state.killfeed;
    if feed.is_empty() {
        return None;
    }
    let (own, panel) = layout_block(&env.live, "HudDeathNotice", &LAYOUT);
    if !own.bool("visible", true) {
        return None;
    }
    let art = |kill: &Kill| -> [Option<&'a Icon>; 2] {
        let of = |name: &str| death_icon(env.icons, name, kill.involves_local);
        let icon = kill.death_icon.as_deref().and_then(|name| of(name).or_else(|| of(SKULL)));
        let glow = (kill.crit == 2 && !kill.object).then(|| of("crit")).flatten();
        [glow, icon]
    };
    let from = start(&env);
    let mut key = [&env.size(), "|", &from.to_string()].concat();
    for kill in feed {
        let [glow, icon] = art(kill);
        key.extend(["|", &kill.id.to_string(), env.ready(icon), env.ready(glow)]);
    }
    let z = own.num("zpos", 0.0);
    let build = move || {
        let of = |key: &str, otherwise: Rgba| env.color(own.get(key), otherwise);
        let blue = of("teamblue", color(153, 204, 255));
        let red = of("teamred", color(255, 64, 64));
        let mine = of("localplayercolor", color(65, 65, 65));
        let dark = of("basebackgroundcolor", Rgba { a: 220.0, ..color(46, 43, 42) });
        let light = of("localbackgroundcolor", Rgba { a: 200.0, ..color(245, 229, 196) });
        let face = env.face(env.live.source.scheme, own.get("textfont").unwrap_or("Default"));
        let units = |key: &str, otherwise| env.units(own.num(key, otherwise));
        let high = units("lineheight", 15.0);
        let step = high + units("linespacing", 4.0);
        let (radius, margin) = (units("cornerradius", 3.0), env.units(10.0));
        let space = (env.width)(" ", &face);
        let wide = |text: &str| if text.is_empty() { 0.0 } else { (env.width)(text, &face) + space };
        let mut out = Vec::new();
        for (at, kill) in feed.iter().enumerate() {
            let y = panel.y + from + step * at as f64;
            if y >= panel.y + panel.h {
                continue;
            }
            let [killer, info, victim] = row(&env.live, kill);
            let [glow, icon] = art(kill);
            let icon_high = high - env.units(2.0);
            let scale = icon.map_or(0.0, |icon| icon_high / icon.h);
            let icon_wide = icon.map_or(0.0, |icon| (icon.w * scale).trunc());
            let icon_step = icon.map_or(0.0, |icon| ((icon.w + space) * scale).trunc());
            let (killer_wide, info_wide) = (wide(&killer), wide(&info));
            let victim_wide = (env.width)(&victim, &face) + space;
            let total = killer_wide + icon_step + info_wide + victim_wide + margin * 2.0;
            let left = if own.bool("rightjustify", true) { panel.x + panel.w - total } else { panel.x };
            let plain = if kill.involves_local { mine } else { WHITE };
            let of_team = |team: i32| match team {
                TF_TEAM_BLUE => blue,
                TF_TEAM_RED => red,
                _ => plain,
            };
            let text_y = y + ((high - round(face.px)) / 2.0).trunc();
            let plate = if kill.involves_local { light } else { dark };
            let mut ops = vec![fill(Rect { x: left, y: y + 1.0, w: total, h: high - 2.0 }, plate, radius)];
            let mut text = |x: f64, words: &str, color: Rgba| {
                if !words.is_empty() {
                    ops.push(text_at(x, text_y, (env.width)(words, &face), words, &face, color));
                }
            };
            let mut x = left + margin;
            let by = if kill.self_inflicted { &kill.assister } else { &kill.attacker };
            text(x, &killer, of_team(by.as_ref().map_or(0, |by| by.team)));
            x += killer_wide;
            let icon_at = Rect { x, y: y + ((high - icon_high) / 2.0).trunc(), w: icon_wide, h: icon_high };
            x += icon_step;
            // After the name for one who did it himself, and before it else.
            let (info_x, victim_x) = if kill.self_inflicted { (x + victim_wide, x) } else { (x, x + info_wide) };
            text(info_x, &info, plain);
            let is_place = kill.subject.is_some() && !kill.object;
            text(victim_x, &victim, of_team(if is_place { 0 } else { kill.victim.team }));
            let id = ["HudDeathNotice/", &kill.id.to_string()].concat();
            let rect = Rect { x: left, y, w: total + 2.0, h: high.max(face.px.ceil() + 4.0) };
            out.push(node(&id, rect, ops));
            for (name, art) in [("/glow", glow), ("/icon", icon)] {
                out.extend(art.and_then(|art| env.icon(&[&id, name].concat(), art, icon_at)));
            }
        }
        out
    };
    Some(Element::new("HudDeathNotice", z, key, build))
}
