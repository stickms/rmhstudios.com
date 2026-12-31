//! The track of a cart at the bottom of the screen (`CTFHudEscort`): the cart on its line, the points along it, how
//! many push, and the pointer over it for one who stands there. A race has two, and the player's own is above.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::show;
use tf2_hud::layout::Rect;
use tf2_hud::props::Props;
use tf2_hud::scene::ImageOp;

use super::brush::{Brush, Drawing, Layer, color, fill, image, picture};
use super::elements::Element;
use super::files::at;
use super::points::{SWOOP_SECONDS, capture_token, capture_words, swoop};
use super::{Live, Over, Part, label, shown, step};
use crate::hud::State;
use crate::hud::state::{ControlPoint, Mode, Payload as Cart};
use crate::scene::Source;

pub const FILE: &str = "resource/ui/objectivestatusescort.res";
/// The same file for the second track.
pub const SECOND: &str = "resource/ui/~1/objectivestatusescort.res";
/// Where a race has the two.
pub const RACE: &str = "resource/ui/objectivestatusmultipleescort.res";
const FRAME: &str = "ObjectiveStatusEscort";
/// `TF_ESCORT_RECEDE_COUNTDOWN`.
const RECEDE_COUNTDOWN: f64 = 20.0;

#[derive(Clone, Copy)]
struct Track<'a> {
    file: &'static str,
    cart: &'a Cart,
    /// Which cart of the state's it is.
    index: usize,
    red: bool,
    race: bool,
    top: bool,
}

impl Track<'_> {
    fn team(&self) -> &'static str {
        if self.red { "red" } else { "blue" }
    }
    /// The seconds until it rolls back, when that is soon.
    fn recedes(&self) -> Option<f64> {
        let left = self.cart.recede_in.filter(|left| *left > 0.0 && *left <= RECEDE_COUNTDOWN)?;
        Some(left.trunc() + 1.0)
    }
    /// The point that the player takes by standing at the cart. Only his own track shows one.
    fn point<'s>(&self, state: &'s State) -> Option<&'s ControlPoint> {
        let local = state.local.as_ref().filter(|local| local.alive && state.round.win.is_none())?;
        if self.race && !self.top {
            return None;
        }
        let point = state.round.track_points.iter().find(|point| point.index == local.cap_area)?;
        (!self.race || point.group == self.cart.team - 2).then_some(point)
    }
}

/// None before the points have places on the line, and none while something else has the player's eye.
fn tracks(state: &State) -> Vec<Track<'_>> {
    let round = &state.round;
    if state.mvm.is_some() || state.freezecam.is_some() || round.win.is_some() || round.mode != Mode::Pl {
        return Vec::new();
    }
    let race = round.payloads.len() > 1;
    let red = state.local.as_ref().is_some_and(|local| local.team == TF_TEAM_RED);
    let own = if red { TF_TEAM_RED } else { TF_TEAM_BLUE };
    let has_line = |(_, cart): &(usize, &Cart)| cart.checkpoints.iter().any(|point| point.at > 0.0);
    let carts = round.payloads.iter().take(2).enumerate().filter(has_line);
    carts
        .map(|(index, cart)| {
            let top = !race || cart.team == own;
            let file = if top { FILE } else { SECOND };
            Track { file, cart, index, red: cart.team == TF_TEAM_RED, race, top }
        })
        .collect()
}

/// A block of the file, and over it what it has for a race.
fn block(source: &Source, race: bool, path: &[&str]) -> Props {
    let own = at(source, FILE, path).unwrap_or_default();
    match at(source, FILE, &[path, &["if_multiple_trains"]].concat()).filter(|_| race) {
        Some(more) => more.over(own),
        None => own,
    }
}

/// The line, on a screen of 480.
fn line(source: &Source, race: bool) -> Rect {
    let own = block(source, race, &["LevelBar"]);
    Rect {
        x: own.num("xpos", 73.0),
        y: own.num("ypos", if race { 114.0 } else { 123.0 }),
        w: own.num("wide", 254.0),
        h: own.num("tall", if race { 12.0 } else { 4.0 }),
    }
}
/// The middle of the cart on it.
fn middle(source: &Source, track: &Track) -> (f64, f64) {
    let line = line(source, track.race);
    (line.x + line.w * track.cart.progress, line.y + line.h / 2.0)
}

/// A race's own file has the two places, the player's a little higher.
fn race_place(source: &Source, track: &Track) -> Over {
    let (name, more) =
        if track.red { ("RedEscortPanel", "if_red_is_top") } else { ("BlueEscortPanel", "if_blue_is_top") };
    let own = at(source, RACE, &[name]).unwrap_or_default();
    let over = at(source, RACE, &[name, more]).filter(|_| track.top).unwrap_or_default();
    let of = |key: &'static str, usual: &str| (key, over.get(key).or_else(|| own.get(key)).unwrap_or(usual).to_owned());
    let size = |key: &'static str, usual: &str| (key, own.get(key).unwrap_or(usual).to_owned());
    vec![
        of("xpos", "c-200"),
        of("ypos", if track.top { "r176" } else { "r160" }),
        size("wide", "400"),
        size("tall", "200"),
    ]
}

pub struct Payload<'a> {
    live: Live<'a>,
    tracks: Vec<Track<'a>>,
}

impl<'a> Payload<'a> {
    pub fn new(live: Live<'a>) -> Self {
        Self { live, tracks: tracks(live.state) }
    }
    pub fn on(&self) -> Vec<&'static str> {
        self.tracks.iter().map(|track| track.file).collect()
    }
    fn track(&self, file: &str) -> Option<&Track<'a>> {
        self.tracks.iter().rfind(|track| track.file == file)
    }
    /// Of one of the files alone.
    pub fn conditions(&self, file: &str) -> Vec<String> {
        let Some(track) = self.track(file) else { return Vec::new() };
        let mut out = vec![["if_team_", track.team()].concat()];
        if track.race {
            out.push("if_multiple_trains".to_owned());
            out.push(["if_multiple_trains_", track.team()].concat());
            out.push(["if_multiple_trains_", if track.top { "top" } else { "bottom" }].concat());
        }
        out
    }
    fn token(&self, track: &Track) -> Option<Option<&'static str>> {
        track.point(self.live.state).map(|point| capture_token(self.live.state, point, true))
    }
}

impl Part for Payload<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let track = self.track(file)?;
        let speed = track.cart.speed_level;
        Some(match name {
            "progressbar" => track.race,
            "escortitemimage" => track.top,
            "escortitemimagebottom" => !track.top,
            "escortitemimagealert" => track.race && track.cart.alarm,
            "speed_backwards" => speed < 0.0,
            "capplayerimage" | "capnumplayers" => speed > 0.0 && track.cart.pushers > 0.0,
            "simplecontrolpointtemplate" => false,
            "escortteardrop" => track.point(self.live.state).is_some(),
            _ => return None,
        })
    }

    /// The line is drawn. The builder's own bar stays empty.
    fn progress(&self, file: &str, name: &str) -> Option<f64> {
        (name == "progressbar" && self.track(file).is_some()).then_some(0.0)
    }

    fn set(&self, file: &str, name: &str, _: &str, parent: &str) -> Option<Over> {
        let track = self.track(file)?;
        let source = self.live.source;
        match name {
            "objectivestatusescort" if track.race => return Some(race_place(source, track)),
            "escortitempanel" => {
                let usual = if track.race { 52.0 } else { 80.0 };
                let wide = block(source, track.race, &["EscortItemPanel"]).num("wide", usual);
                return Some(vec![("xpos", format!("{:.2}", middle(source, track).0 - wide / 2.0))]);
            }
            "recedetime" => return Some(label(track.recedes().map(show).unwrap_or_default())),
            "capnumplayers" => return Some(label(["x", &show(track.cart.pushers)].concat())),
            _ => {}
        }
        if parent != "escortteardrop" {
            let stuck = track.cart.blocked && track.cart.speed_level == 0.0 && track.recedes().is_none();
            return (name == "blocked").then(|| vec![shown(stuck)]);
        }
        // An arrow while the player pushes, and else why the cart stands.
        let token = self.token(track).unwrap_or(Some(""));
        match name {
            "teardrop" => {
                Some(vec![("image", "progress_bar_pointer".into()), ("scaleimage", "1".into()), shown(false)])
            }
            "capping" => Some(vec![shown(token.is_none())]),
            "blocked" => Some(vec![("image", "progress_bar_nocap".into()), shown(token.is_some())]),
            "progresstext" => {
                let words = token.map(|token| capture_words(&self.live, token)).unwrap_or_default();
                Some(vec![("labeltext", words), shown(token.is_some())])
            }
            _ => None,
        }
    }

    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        let track = *self.track(file)?;
        match name {
            "objectivestatusescort" => Some(points(track)),
            "progressbar" => filled(track),
            "escortteardrop" => Some(pointer(track)),
            // What they show is set above. The cart has a `Blocked` of its own, which is no icon.
            "blocked" | "teardrop" => {
                Some(Drawing { key: String::new(), under: None, layers: Box::new(|_, _| Vec::new()) })
            }
            _ => None,
        }
    }
}

/// The points along the line, under the cart (`CSimpleControlPoint`).
fn points(track: Track<'_>) -> Drawing<'_> {
    let points = &track.cart.checkpoints;
    let key: Vec<String> =
        points.iter().map(|point| [&show(point.at), "@", &point.owner.to_string()].concat()).collect();
    let layers = move |rect: Rect, brush: &Brush| {
        let own = block(brush.source, track.race, &["SimpleControlPointTemplate"]);
        let line = line(brush.source, track.race);
        let size = if track.race { 12.0 } else { 28.0 };
        let (w, h) = (brush.px(own.num("wide", size)), brush.px(own.num("tall", size)));
        let y = rect.y + brush.px(own.num("ypos", if track.race { 114.0 } else { 111.0 }));
        let one = |point: &crate::hud::state::Checkpoint| {
            let picture = match point.owner {
                TF_TEAM_RED => "../hud/cart_point_red",
                TF_TEAM_BLUE => "../hud/cart_point_blue",
                _ => "../hud/cart_point_neutral",
            };
            let along = (brush.px(line.w) * point.at).trunc() - (w / 2.0).trunc();
            image(picture, Rect { x: rect.x + brush.px(line.x) + along, y, w, h })
        };
        vec![Layer::of(points.iter().map(one).collect())]
    };
    let under = if track.race { "progressbar" } else { "escortitempanel" };
    Drawing { key: key.join(","), under: Some(under), layers: Box::new(layers) }
}

/// The line of a race, in the cart's colour up to it (`CTFHudEscortProgressBar`).
fn filled(track: Track<'_>) -> Option<Drawing<'_>> {
    let done = track.cart.progress;
    if !track.race || done <= 0.0 {
        return None;
    }
    let layers = move |rect: Rect, _: &Brush| {
        let w = (rect.w * done).trunc();
        let mut tint = color(255, 255, 255);
        tint.a = 210.0;
        let mut end = color(245, 229, 196);
        end.a = 210.0;
        let line = ["../hud/cart_track_", track.team(), "_opaque"].concat();
        vec![Layer::of(vec![
            picture(&line, Rect { w, ..rect }, ImageOp { tint: Some(tint), ..ImageOp::default() }),
            fill(Rect { x: rect.x + w - 1.0, w: 1.0, ..rect }, end, 0.0),
        ])]
    };
    Some(Drawing { key: show(step(done)), under: None, layers: Box::new(layers) })
}

/// The pointer is the upper 155 lines of a sheet of 256.
pub fn pointer_of(shape: Rect) -> Rect {
    Rect { h: shape.h * 256.0 / 155.0, ..shape }
}

fn pointer(track: Track<'_>) -> Drawing<'_> {
    let layers = move |rect: Rect, brush: &Brush| {
        let own = block(brush.source, track.race, &["EscortItemPanel", "EscortTeardrop", "Teardrop"]);
        let size = [
            ("xpos", "0"),
            ("ypos", "0"),
            ("wide", own.get("wide").unwrap_or("54")),
            ("tall", own.get("tall").unwrap_or("65")),
        ];
        let shape = brush.place(&Props::from_pairs(size), rect);
        vec![Layer::within(vec![image("progress_bar_pointer", pointer_of(shape))], shape)]
    };
    Drawing { key: "pointer".to_owned(), under: Some("blocked"), layers: Box::new(layers) }
}

/// The light that falls on a cart when it begins to move.
pub fn swoops<'a>(live: &Live<'a>) -> Vec<Element<'a>> {
    let source = live.source;
    if live.still || !live.local().is_some_and(|local| local.team >= TF_TEAM_RED) {
        return Vec::new();
    }
    let brush = Brush::new(source, live.screen);
    let one = |track: Track| {
        let began = live.moments.carts.get(track.index).copied().flatten()?;
        let age = live.state.now - began;
        if age >= SWOOP_SECONDS {
            return None;
        }
        let own = block(source, track.race, &[FRAME]);
        let place = if track.race { race_place(source, &track) } else { Over::new() };
        let of = |key: &'static str, usual: &str| {
            let raced = place.iter().find(|(had, _)| *had == key && matches!(key, "xpos" | "ypos"));
            let value = raced.map(|(_, value)| value.as_str()).or_else(|| own.get(key));
            (key, value.unwrap_or(usual).to_owned())
        };
        let props = super::props(&vec![of("xpos", "c-200"), of("ypos", "r150"), of("wide", "400"), of("tall", "150")]);
        let frame = brush.place(&props, Rect { x: 0.0, y: 0.0, w: live.screen.w, h: live.screen.h });
        let (x, y) = middle(source, &track);
        // Its middle is over the middle of the cart, and it ends just under the line.
        let (w, h, up, right) = if track.race {
            (20.0, 70.0, if track.top { 97.0 } else { 61.0 }, 2.0)
        } else if source.minmode {
            (16.0, 70.0, 96.0, 4.0)
        } else {
            (24.0, 100.0, 138.0, 0.0)
        };
        let at = Rect {
            x: frame.x + brush.px(x) - brush.px(12.0) + brush.px(right),
            y: frame.y + brush.px(y) - brush.px(up),
            w: brush.px(w),
            h: brush.px(h),
        };
        Some(swoop(live, ["cart-swoop-", &track.index.to_string()].concat(), at, age))
    };
    tracks(live.state).into_iter().filter_map(one).collect()
}
