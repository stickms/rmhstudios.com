//! What is printed over the game: the strip that says one thing at a time (`NotificationPanel`), the words in the middle
//! of the screen, and the numbered menus.

use tf2_hud::js::round;
use tf2_hud::kv::Node;
use tf2_hud::layout::{Rect, place};
use tf2_hud::scene::read_cached;
use tf2_hud::scheme::Rgba;

use super::Live;
use super::brush::{TAN, WHITE, color, fill};
use super::elements::{Element, Env, image_op, layout_block, node, picture_at, text_at};
use super::files::block;
use crate::hud::state::{MessageKind, Notification};

const NOTES: &str = "resource/ui/notifications/";
pub const NOTE_BASE: &str = "resource/ui/notifications/base_notification.res";
/// `tf_hud_notification_duration`, `scr_centertime`, and how long a menu takes to fade.
const NOTE_SECONDS: f64 = 3.0;
const CENTER_SECONDS: f64 = 2.0;
const MENU_FADE: f64 = 1.0;

/// The files of the strips that this game sends, one for each team.
pub fn files() -> Vec<String> {
    let mut names = Vec::new();
    for whose in ["your", "enemy"] {
        let of = |what| ["notify_", whose, "_flag_", what].concat();
        names.extend(["taken", "dropped", "returned", "captured"].map(of));
    }
    let more = ["notify_touching_enemy_ctf_cap", "notify_no_tele_with_flag", "notify_no_invuln_with_flag"];
    names.extend(more.map(str::to_owned));
    names.iter().flat_map(|name| ["_red", "_blue"].map(|team| [NOTES, name, team, ".res"].concat())).collect()
}

struct Note {
    text: String,
    icon: String,
    plate: String,
}

/// Its words, icon and plate: its own, or its file's.
fn parts(live: &Live, note: &Notification) -> Note {
    let team = if note.team == Some(3) { "_blue" } else { "_red" };
    let path = note.file.as_ref().map(|file| [NOTES, file, team, ".res"].concat());
    let doc = path.and_then(|path| (live.source.read)(&path)).map(read_cached);
    let of = |panel: &str, key: &str| {
        let own =
            doc.as_ref()?.block()?.children().filter(Node::is_block).find(|one| one.key().to_lowercase() == panel)?;
        own.text(key).map(str::to_owned)
    };
    let raw = of("notification_label", "labelText").or_else(|| note.text.clone()).unwrap_or_default();
    let image = of("notification_background", "image").map(|image| {
        let small = image.to_lowercase();
        small.strip_prefix("../hud/").map(|rest| ["materials/hud/", rest].concat()).unwrap_or(small)
    });
    let plate = match note.team {
        Some(2) => "materials/hud/score_panel_red_bg",
        Some(3) => "materials/hud/score_panel_blue_bg",
        _ => "materials/hud/notification_black",
    };
    Note {
        text: match raw.strip_prefix('#') {
            Some(token) => live.say(token, note.fallback.as_deref().unwrap_or(token), &[]),
            None => raw,
        },
        icon: of("notification_icon", "icon").or_else(|| note.icon.clone()).unwrap_or_default().to_lowercase(),
        plate: image.unwrap_or_else(|| plate.to_owned()),
    }
}

/// A strip in words, for one who does not see it.
pub fn note_words(live: &Live, note: &Notification) -> String {
    parts(live, note).text
}

/// The strip is as wide as its words, in the middle of its panel (`CHudNotificationPanel::PerformLayout`).
fn strip<'a>(env: Env<'a>) -> Option<Element<'a>> {
    const LAYOUT: [(&str, &str); 4] = [("xpos", "c-320"), ("ypos", "300"), ("wide", "640"), ("tall", "100")];
    let live = env.live;
    let note = live.state.notification.as_ref()?;
    if live.state.now - note.at >= NOTE_SECONDS || live.source.minmode {
        return None;
    }
    let (own, panel) = layout_block(&live, "NotificationPanel", &LAYOUT);
    let parts = parts(&live, note);
    let icon = env.icons.get(&parts.icon);
    let key = format!("{}|{}|{}", note.id, env.size(), env.ready(icon));
    let build = move || {
        let part = |name: &str, usual: Rect| {
            let u = |n: f64| env.units(n);
            block(live.source, NOTE_BASE, name).map_or_else(
                || Rect { x: panel.x + u(usual.x), y: panel.y + u(usual.y), w: u(usual.w), h: u(usual.h) },
                |own| place(&own, panel, live.screen.scale(), None),
            )
        };
        let label = block(live.source, NOTE_BASE, "Notification_Label").unwrap_or_default();
        let face = env.face(live.source.scheme, label.get("font").unwrap_or("Default"));
        let ink = env.color(Some(label.get("fgcolor").unwrap_or("Label.TextColor")), TAN);
        let plate = part("Notification_Background", Rect { x: 0.0, y: 0.0, w: 140.0, h: 44.0 });
        let icon_at = part("Notification_Icon", Rect { x: 7.0, y: 9.0, w: 20.0, h: 20.0 });
        let label_at = part("Notification_Label", Rect { x: 30.0, y: 9.0, w: 200.0, h: 20.0 });
        let across = |n: f64| n * live.screen.w / 640.0;
        let wide = (env.width)(&parts.text, &face);
        let end = across(8.0) + across(3.0) * (wide / 184.0);
        let total = (end + icon_at.w + across(5.0) + wide + end).trunc();
        let left = (panel.x + (panel.w - total) / 2.0).trunc();
        let x = (left + end + icon_at.w + across(5.0)).trunc();
        let y = label_at.y + ((label_at.h - round(face.px)) / 2.0).trunc();
        let ops = vec![
            image_op(picture_at(Rect { x: left, y: plate.y, w: total, h: plate.h }, parts.plate.clone())),
            text_at(x, y, wide, &parts.text, &face, ink),
        ];
        let high = plate.h.max(label_at.y + label_at.h - plate.y);
        let mut out = vec![node("NotificationPanel/plate", Rect { x: left, y: plate.y, w: total, h: high }, ops)];
        let at = Rect { x: (left + end).trunc(), ..icon_at };
        out.extend(icon.and_then(|icon| env.icon("NotificationPanel/icon", icon, at)));
        out
    };
    Some(Element::new("NotificationPanel", own.num("zpos", 0.0), key, build))
}

/// One message in the middle of the upper half (`CCenterStringLabel`).
fn center<'a>(env: Env<'a>) -> Option<Element<'a>> {
    const MOST_LINES: usize = 64;
    let live = env.live;
    let message = live.state.center.iter().rfind(|message| message.kind == MessageKind::Center)?;
    if live.state.now - message.at >= CENTER_SECONDS {
        return None;
    }
    let build = move || {
        let face = env.face(live.source.scheme, "Trebuchet24");
        let high = round(face.px);
        let token = message.text.strip_prefix('#').unwrap_or(&message.text);
        let words = live.say(token, &message.text, &[]);
        let lines: Vec<&str> = words.split('\n').take(MOST_LINES).collect();
        let (w, h) = (live.screen.w, live.screen.h);
        let space = (h * 0.3).trunc();
        let top = (h * 0.35 - space / 2.0).trunc() + ((space - lines.len() as f64 * high) / 2.0).trunc();
        let one = |(at, text): (usize, &&str)| {
            let wide = (env.width)(text, &face);
            let x = ((w - wide) / 2.0).trunc();
            let y = top + at as f64 * high;
            let id = ["CenterPrint/", &at.to_string()].concat();
            let ops = vec![text_at(x, y, wide, text, &face, WHITE)];
            node(&id, Rect { x, y, w: wide + 4.0, h: high + 4.0 }, ops)
        };
        lines.iter().enumerate().map(one).collect()
    };
    Some(Element::new("CenterPrint", 0.0, format!("{}|{}", message.id, env.size()), build))
}

/// Numbered lines on a dark plate, at half the height of the left edge (`CHudMenu`).
fn menu<'a>(env: Env<'a>) -> Option<Element<'a>> {
    let live = env.live;
    let open = env.page.menu.as_ref();
    let items = open.or(env.times.last_menu.as_ref()).filter(|items| !items.is_empty())?;
    let since = live.state.now - env.times.menu_closed;
    let alpha = if open.is_some() {
        1.0
    } else if live.still || !(0.0..MENU_FADE).contains(&since) {
        return None;
    } else {
        ((1.0 - since / MENU_FADE) * 10.0).ceil() / 10.0
    };
    let line = |(at, item): (usize, &super::MenuLine)| {
        // The last is on 0.
        let number = if at + 1 == items.len() { 0 } else { at + 1 };
        [&number.to_string(), ". ", &live.say(&item.token, &item.text, &[])].concat()
    };
    let lines: Vec<String> = items.iter().enumerate().map(line).collect();
    let (own, _) = layout_block(&live, "HudMenu", &[("wide", "640"), ("tall", "480"), ("zpos", "1")]);
    let key = format!("{alpha}|{}|{}", env.size(), lines.join("|"));
    let z = own.num("zpos", 1.0);
    let build = move || {
        let of = |key: &str, usual: &str, otherwise: Rgba| {
            let own = env.color(Some(own.get(key).unwrap_or(usual)), otherwise);
            Rgba { a: round(own.a * alpha), ..own }
        };
        let face = env.face(live.source.scheme, own.get("itemfont").unwrap_or("Default"));
        let plate = of("menuboxcolor", "MenuBoxBg", Rgba { a: 100.0, ..color(0, 0, 0) });
        let ink = of("itemcolor", "ItemColor", Rgba { a: 200.0, ..color(255, 167, 42) });
        // It counts in pixels: 20 from the edge, and 10 around the lines.
        let high = round(face.px);
        let wide = |line: &String| (env.width)(line, &face);
        let tall = lines.len() as f64 * high + 20.0;
        let y = ((live.screen.h - tall) / 2.0).trunc();
        let rect = Rect { x: 10.0, y: y - 10.0, w: lines.iter().map(wide).fold(0.0, f64::max) + 20.0, h: tall };
        let mut ops = vec![fill(rect, plate, 8.0)];
        let text = |(at, line): (usize, &String)| text_at(20.0, y + at as f64 * high, wide(line), line, &face, ink);
        ops.extend(lines.iter().enumerate().map(text));
        vec![node("HudMenu/lines", rect, ops)]
    };
    Some(Element::new("HudMenu", z, key, build))
}

pub fn elements<'a>(env: Env<'a>) -> impl Iterator<Item = Element<'a>> {
    [strip(env), center(env), menu(env)].into_iter().flatten()
}
