//! The control points at the bottom of the screen (`CHudControlPointIcons`): a box for each in the rows of the map,
//! the arrow of the team that takes one going across it, how many they are, and the pointer over the point the player
//! stands on, with what keeps him from taking it. The code places the boxes; what is in one is `controlpointicon.res`.

use source_formats::math::js;
use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::{Named, show, words as split};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{Across, ImageOp};

use super::brush::{BLACK, Brush, Layer, Set, TAN, fill, image, picture, remap, team_color};
use super::elements::{Element, layout_block};
use super::files::at;
use super::payload::pointer_of;
use super::{Live, step};
use crate::hud::State;
use crate::hud::state::{ControlPoint, Mode, RoundState};

pub const ICON: &str = "resource/ui/controlpointicon.res";
pub const COUNTDOWN: &str = "resource/ui/controlpointcountdown.res";
pub const BAR: &str = "resource/ui/controlpointprogressbar.res";

const LAYOUT: [(&str, &str); 7] = [
    ("xpos", "0"),
    ("ypos", "0"),
    ("wide", "640"),
    ("tall", "480"),
    ("separator_width", "9"),
    ("separator_height", "7"),
    ("height_offset", "0"),
];

/// The pulse after a point was taken, and how long it shines then.
const PULSE_SECONDS: f64 = 0.2;
const PULSE_DELAY: f64 = 0.15;
const FLASH_SECONDS: f64 = 0.5;
/// `FINISHCAPANIM_SWOOP_LENGTH`: the light that falls on a point.
pub const SWOOP_SECONDS: f64 = 0.4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Drop {
    Up,
    Right,
    Left,
}

struct Placed<'a> {
    point: &'a ControlPoint,
    rect: Rect,
    /// With more than one row the arrow goes up.
    up: bool,
    drop: Drop,
}

/// The rows of `team_control_point_master`: `3,1 2` is a pyramid. One that it leaves out does not show.
fn rows<'a>(points: &[&'a ControlPoint], layout: &str) -> Vec<Vec<&'a ControlPoint>> {
    const MOST: usize = 64;
    if layout.is_empty() {
        return if points.is_empty() { Vec::new() } else { vec![points.to_vec()] };
    }
    let row = |line: &str| {
        let of = |word: &str| {
            let index = tf2_hud::js::parse_int(word).unwrap_or(0.0);
            points.iter().find(|point| f64::from(point.index) == index).copied()
        };
        split(line).into_iter().take(MOST).filter(|word| !word.is_empty()).filter_map(of).collect::<Vec<_>>()
    };
    // The first empty row ends them.
    layout.split(',').take(MOST).map(row).take_while(|row| !row.is_empty()).collect()
}

fn place<'a>(live: &Live, brush: &Brush, points: &[&'a ControlPoint]) -> Vec<Placed<'a>> {
    let rows = rows(points, &live.state.round.cap_layout);
    let (own, _) = layout_block(live, "HudControlPointIcons", &LAYOUT);
    let gap_x = brush.px(own.num("separator_width", 9.0));
    let gap_y = brush.px(own.num("separator_height", 7.0));
    let icon = at(live.source, ICON, &["ControlPointIcon"]);
    let size = |key| brush.px(icon.as_ref().map_or(33.0, |icon| icon.num(key, 33.0)));
    let (w, h) = (size("wide"), size("tall"));
    let wide = |row: &Vec<_>| gap_x + row.len() as f64 * (w + gap_x);
    let widest = rows.iter().map(wide).fold(gap_x, f64::max);
    let left = ((live.screen.w - widest) * 0.5).trunc();
    let all = gap_y + rows.len() as f64 * (h + gap_y);
    let top = (live.screen.h - all - brush.px(own.num("height_offset", 0.0))).trunc();
    let up = rows.len() > 1;
    let mut out = Vec::new();
    for (line, row) in rows.iter().enumerate() {
        let x = left + ((widest - wide(row)) * 0.5).trunc() + gap_x;
        let y = top + gap_y + line as f64 * (h + gap_y);
        out.extend(row.iter().enumerate().map(|(i, point)| {
            let drop = if line == 0 {
                Drop::Up
            } else if (i + 1) * 2 > row.len() {
                Drop::Right
            } else {
                Drop::Left
            };
            Placed { point, rect: Rect { x: x + i as f64 * (w + gap_x), y, w, h }, up, drop }
        }));
    }
    out
}

fn may(point: &ControlPoint, team: i32) -> bool {
    if team == TF_TEAM_RED { point.may_cap_red } else { point.may_cap_blue }
}
fn can(point: &ControlPoint, team: i32) -> bool {
    if team == TF_TEAM_RED { point.can_cap_red } else { point.can_cap_blue }
}
/// Nobody who does not have it may take it (`CControlPointIcon::IsPointLocked`).
fn is_locked(point: &ControlPoint) -> bool {
    let takes = |team: &i32| *team != point.owner && can(point, *team) && may(point, *team);
    point.locked || ![TF_TEAM_RED, TF_TEAM_BLUE].iter().any(takes)
}
fn seconds(point: &ControlPoint, state: &State) -> Option<f64> {
    point.unlocks_in.filter(|_| !state.round.waiting).map(f64::trunc)
}
/// Over a point that is about to open.
fn countdown(point: &ControlPoint, state: &State) -> Option<f64> {
    seconds(point, state).filter(|left| (1.0..=5.0).contains(left))
}
fn is_taken(point: &ControlPoint) -> bool {
    point.capping_team != 0 && point.capping_team != point.owner
}

/// What the pointer says (`CControlPointProgressBar::UpdateBarText`, `CEscortStatusTeardrop::UpdateBarText`), as a token
/// without its `#`. None is while the player takes the point, and it shows how far he is.
pub fn capture_token(state: &State, point: &ControlPoint, cart: bool) -> Option<&'static str> {
    let team = state.local.as_ref().map_or(0, |local| local.team);
    let own = point.capping_team == team;
    if !point.blocked && is_taken(point) && own {
        return None;
    }
    let round = &state.round;
    // `TeamplayGameRules()->PointsMayBeCaptured`.
    let open = !round.waiting && matches!(round.round_state, RoundState::Running | RoundState::Stalemate);
    if !open || !cart && point.locked {
        return Some("Team_Capture_NotNow");
    }
    if point.capping_team != 0 && !own {
        if point.blocked {
            return Some("Team_Blocking_Capture");
        }
        if !cart && point.owner == 0 {
            return Some("Team_Reverting_Capture");
        }
    }
    if point.owner == team {
        let enemy = if team == TF_TEAM_RED { point.can_cap_blue } else { point.can_cap_red };
        return Some(if !cart && !enemy { "Team_Capture_Owned" } else { "Team_Capture_OwnPoint" });
    }
    if !cart && !may(point, team) {
        return Some(if round.mode == Mode::Arena { "Team_Capture_NotNow" } else { "Team_Capture_Linear" });
    }
    // Why he cannot though his team may (`CTFGameRules::PlayerMayCapturePoint`).
    if let Some(local) = &state.local {
        let is = &local.conditions;
        if is.cloaked {
            return Some("Cant_cap_stealthed");
        } else if is.ubered {
            return Some("Cant_cap_invuln");
        } else if is.stunned {
            return Some("Cant_cap_stunned");
        } else if is.disguised && is.disguise_team != local.team {
            return Some("Cant_cap_disguised");
        }
    }
    Some(match (cart, own) {
        (true, true) => "Team_Progress_Blocked",
        (true, false) => "",
        (false, true) => "Team_Capture_Blocked",
        (false, false) if !can(point, team) => "Team_Cannot_Capture",
        (false, false) => "Team_Waiting_for_teammate",
    })
}

pub fn capture_words(live: &Live, token: &str) -> String {
    let words = match token {
        "" => return String::new(),
        "Team_Capture_Linear" => "Preceding\npoint\nnot owned!",
        "Team_Capture_Blocked" => "Capture\nblocked\nby enemy",
        "Team_Progress_Blocked" => "Progress\nblocked\nby enemy",
        "Team_Blocking_Capture" => "Blocking\nenemy\ncapture!",
        "Team_Reverting_Capture" => "Reverting\ncapture!",
        "Team_Waiting_for_teammate" => "Waiting for\nteammate",
        "Team_Cannot_Capture" => "Your team can't\ncapture this!",
        "Team_Capture_OwnPoint" => "Defend\nthis point.",
        "Team_Capture_NotNow" => "No capturing\nat this time.",
        "Team_Capture_Owned" => "Capture Point\nalready owned.",
        "Cant_cap_stealthed" => "Cannot capture point\nwhile invisible.",
        "Cant_cap_disguised" => "Cannot capture point\nwhile disguised.",
        "Cant_cap_invuln" => "Cannot capture point\nwhile invulnerable.",
        "Cant_cap_stunned" => "Cannot capture point\nwhile stunned.",
        _ => "",
    };
    live.say(token, words, &[])
}

/// The picture of whom it belongs to, with a lock while nobody may take it.
fn base_icon(point: &ControlPoint, state: &State) -> String {
    let icon = if point.icon.is_empty() {
        match point.owner {
            TF_TEAM_RED => "../sprites/obj_icons/icon_obj_red".to_owned(),
            TF_TEAM_BLUE => "../sprites/obj_icons/icon_obj_blu".to_owned(),
            _ => "../sprites/obj_icons/icon_obj_neutral".to_owned(),
        }
    } else {
        let path = point.icon.replace('\\', "/");
        let path = path.strip_prefix('/').unwrap_or(&path);
        let end = path.len().checked_sub(4).filter(|at| path.is_char_boundary(*at));
        let bare = end.filter(|at| path[*at..].eq_ignore_ascii_case(".vmt")).map_or(path, |at| &path[..at]);
        ["../", bare].concat()
    };
    let opens = seconds(point, state).is_some_and(|left| left < 6.0);
    if is_locked(point) && !opens { [&icon, "_locked"].concat() } else { icon }
}
fn arrow(point: &ControlPoint, up: bool) -> String {
    let team = if point.capping_team == TF_TEAM_BLUE { "blu" } else { "red" };
    ["../sprites/obj_icons/icon_obj_cap_", team, if up { "_up" } else { "" }].concat()
}

/// Where the arrow's picture is over the box. It comes in at one side, and is out at the other when the point falls.
fn swipe(rect: Rect, team: i32, up: bool, progress: f64) -> Rect {
    const BODY: f64 = 48.0 / 69.0;
    const HEAD: f64 = 15.0 / 69.0;
    let mix = |a: f64, b: f64| a + (b - a) * progress;
    // What of the picture is at the two edges of the box, and from that where the picture's own edges are.
    let span = |from: f64, to: f64, at: f64, size: f64| {
        let a = at + (-from / (to - from)) * size;
        let b = at + ((1.0 - from) / (to - from)) * size;
        (a.min(b), (b - a).abs())
    };
    if up {
        let (y, h) = span(mix(-BODY - 0.07, HEAD - 0.07), mix(0.07, BODY - 0.07), rect.y, rect.h);
        return Rect { y, h, ..rect };
    }
    let (near, far) = (mix(0.9 + BODY, 1.1 - HEAD), mix(0.9, 0.0));
    let (from, to) = if team == TF_TEAM_RED { (near, far) } else { (far, near) };
    let (x, w) = span(from, to, rect.x, rect.w);
    Rect { x, w, ..rect }
}

/// The boxes, and what falls or shines when one is taken.
pub fn elements<'a>(live: &Live<'a>, has: &dyn Fn(&str) -> bool) -> Vec<Element<'a>> {
    let state = live.state;
    if state.mvm.is_some() || state.freezecam.is_some() || state.round.mode == Mode::Pl {
        return Vec::new();
    }
    let points: Vec<_> = state.round.control_points.iter().filter(|point| point.in_mini_round).collect();
    if points.is_empty() {
        return Vec::new();
    }
    let brush = Brush::new(live.source, live.screen);
    let boxes = place(live, &brush, &points);
    let team = state.local.as_ref().map_or(0, |local| local.team);
    let age = |at: Option<f64>| at.map_or(f64::INFINITY, |at| state.now - at);
    let mut out = Vec::new();
    for own in &boxes {
        let (point, rect) = (own.point, own.rect);
        let when = live.moments.points.get(&point.index).copied().unwrap_or_default();
        let id = |kind: &str| [kind, &point.index.to_string()].concat();
        let taken = age(when.captured_at);
        if !live.still && taken < PULSE_SECONDS {
            let size = 1.0 + 2.0 * (1.0 - taken / PULSE_SECONDS);
            let at = Rect {
                x: rect.x + rect.w * (1.0 - size) / 2.0,
                y: rect.y + rect.h * (1.0 - size) / 2.0,
                w: rect.w * size,
                h: rect.h * size,
            };
            let ops = vec![image("../sprites/obj_icons/icon_obj_white", at)];
            out.push(Element::layers(live, id("cp-pulse-"), -1.0, vec![Layer::of(ops)]));
        }
        let enemy = is_taken(point) && point.capping_team != team && team >= TF_TEAM_RED;
        let flash = if live.still { 0.0 } else { flash(point, state.now, when.capping_since, taken, enemy) };
        out.push(Element::layers(live, id("cp-"), 0.0, draw(&brush, own, state, step(flash), has)));
        let fell = age(when.capping_since);
        if enemy && !live.still && fell < SWOOP_SECONDS {
            // Three quarters of the screen, down to the foot of the box.
            let h = (live.screen.h * 0.75).trunc();
            let at = Rect { x: rect.x + 2.0, y: rect.y - h, w: rect.w - 4.0, h: h + rect.h - 2.0 };
            out.push(swoop(live, id("cp-swoop-"), at, fell));
        }
    }
    let local = state.local.as_ref().filter(|local| local.alive && state.round.win.is_none());
    let here = local.and_then(|local| boxes.iter().find(|own| own.point.index == local.cap_area));
    out.extend(here.map(|own| pointer(live, &brush, own)));
    out
}

/// A light that falls (`CControlPointIconSwoop`).
pub fn swoop<'a>(live: &Live<'a>, id: String, at: Rect, age: f64) -> Element<'a> {
    let y = at.y + (at.h * age / SWOOP_SECONDS).trunc();
    let light = image("../sprites/obj_icons/capture_highlight", Rect { y, ..at });
    Element { clear: false, ..Element::layers(live, id, 10.0, vec![Layer::within(vec![light], at)]) }
}

/// The white over a box (`CControlPointIconPulseable::PaintBackground`).
fn flash(point: &ControlPoint, now: f64, since: Option<f64>, taken: f64, enemy: bool) -> f64 {
    let beat = |t: f64, speed: f64| if t > 0.0 { js::sin(t * speed).abs() } else { 0.0 };
    if let Some(since) = since.filter(|_| is_taken(point)) {
        let t = now - since - if enemy { PULSE_DELAY } else { 0.0 };
        return beat(t, remap(point.progress, 0.0, 1.0, 2.0, 5.0));
    }
    let t = taken - PULSE_SECONDS;
    if t < FLASH_SECONDS { beat(t, 20.0) } else { 0.0 }
}

fn draw(brush: &Brush, own: &Placed, state: &State, flash: f64, has: &dyn Fn(&str) -> bool) -> Vec<Layer> {
    let (point, rect) = (own.point, own.rect);
    let part = |name: &str| at(brush.source, ICON, &[name]).unwrap_or_default();
    let mut out = Vec::new();
    let icon = base_icon(point, state);
    if has(&icon) {
        out.push(Layer::of(vec![image(&icon, rect)]));
    } else {
        // A plain box until its picture is there.
        let line = brush.px(1.5).max(1.0);
        let inside = Rect { x: rect.x + line, y: rect.y + line, w: rect.w - 2.0 * line, h: rect.h - 2.0 * line };
        let ops = vec![fill(rect, TAN, brush.px(4.0)), fill(inside, team_color(point.owner), brush.px(3.0))];
        let dim = is_locked(point) && countdown(point, state).is_none();
        out.push(Layer { ops, clip: None, alpha: Some(if dim { 0.6 } else { 1.0 }) });
    }
    if flash > 0.0 {
        let white = image("../sprites/obj_icons/icon_obj_white", rect);
        out.push(Layer { ops: vec![white], clip: None, alpha: Some(flash) });
    }
    if is_taken(point) {
        let place = swipe(rect, point.capping_team, own.up, point.progress);
        let arrow = arrow(point, own.up);
        // RED's comes from the right: the same picture turned round.
        let turned = !own.up && point.capping_team == TF_TEAM_RED;
        let op = if has(&arrow) {
            picture(&arrow, place, ImageOp { rotate: turned.then_some(3), ..ImageOp::default() })
        } else {
            fill(place, team_color(point.capping_team), 0.0)
        };
        out.push(Layer::within(vec![op], rect));
        if point.cappers > 0.0 {
            let man = part("CapPlayerImage");
            let size = brush.place(&man, rect);
            let several = point.cappers > 1.0;
            let x = rect.x + ((rect.w - size.w) * 0.5).trunc() - if several { brush.px(4.0) } else { 0.0 };
            let y = rect.y + ((rect.h - size.h) * 0.5).trunc();
            let mut ops = vec![image(man.get("image").unwrap_or("capture_icon"), Rect { x, y, ..size })];
            if several {
                let label = part("CapNumPlayers");
                let vars: Named<String> = [("numcappers".to_owned(), show(point.cappers))].into_iter().collect();
                let words = brush.words(label.get("labeltext").unwrap_or("x%numcappers%"), &vars);
                let set =
                    Set { font: label.get("font"), color: Some(BLACK), align: Some(Across::Left), ..Set::default() };
                ops.push(brush.text(brush.place(&label, rect), words, set));
            }
            out.push(Layer::within(ops, rect));
        }
    }
    if !point.overlay.is_empty() {
        let over = image(&["../", &point.overlay].concat(), brush.place(&part("OverlayImage"), rect));
        out.push(Layer::within(vec![over], rect));
    }
    if let Some(left) = countdown(point, state) {
        let label = at(brush.source, COUNTDOWN, &["CapCountdownLabel"]).unwrap_or_default();
        let font = Some(label.get("font").unwrap_or("HudFontMedium"));
        let set = Set { font, color: Some(brush.color(label.get("fgcolor"), TAN)), ..Set::default() };
        out.push(Layer::of(vec![brush.text(rect, show(left), set)]));
    }
    out
}

fn ring(team: i32) -> &'static str {
    match team {
        TF_TEAM_RED => "progress_bar_red",
        TF_TEAM_BLUE => "progress_bar_blu",
        _ => "progress_bar",
    }
}

/// Over the point the player stands on: how far he is, or what stops him.
fn pointer<'a>(live: &Live<'a>, brush: &Brush, own: &Placed) -> Element<'a> {
    let (point, icon) = (own.point, own.rect);
    let token = capture_token(live.state, point, false);
    let part = |name: &str| at(brush.source, BAR, &[name]).unwrap_or_default();
    let frame = part("ControlPointProgressBar");
    let (w, h) = (brush.px(frame.num("wide", 100.0)), brush.px(frame.num("tall", 65.0)));
    let up = part("Teardrop");
    let edge = ((w - brush.px(up.num("wide", 54.0))) * 0.5).trunc();
    let (x, name) = match own.drop {
        Drop::Up => (icon.x - ((w - icon.w) * 0.5).trunc(), "progress_bar_pointer"),
        Drop::Right => (icon.x + icon.w - edge, "progress_bar_pointer_right"),
        Drop::Left => (icon.x - w + edge, "progress_bar_pointer_left"),
    };
    let place = Rect { x, y: icon.y - h, w, h };
    let is_up = own.drop == Drop::Up;
    let shape = brush.place(&if is_up { up } else { part("TeardropSide") }, place);
    let sheet = if is_up { pointer_of(shape) } else { shape };
    let mut layers = vec![Layer::within(vec![image(name, sheet)], shape)];
    layers.push(Layer::of(match token {
        None => {
            let at = brush.place(&part("ProgressBar"), place);
            let left = ImageOp { pie: Some(1.0 - point.progress), ..ImageOp::default() };
            vec![image(ring(point.capping_team), at), picture(ring(point.owner), at, left)]
        }
        Some(token) => {
            let label = part("ProgressText");
            let color = Some(brush.color(Some("Label.TextColor"), TAN));
            let set = Set { font: label.get("font"), color, wrap: true, ..Set::default() };
            vec![
                image("progress_bar_nocap", brush.place(&part("Blocked"), place)),
                brush.text(brush.place(&label, place), capture_words(live, token), set),
            ]
        }
    }));
    Element::layers(live, "cp-teardrop".to_owned(), 20.0, layers)
}
