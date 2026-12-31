//! The bar at the top of the screen (`CTFHudMatchStatus`): a light for each round that was won, and the portrait of
//! everyone on either side (`CTFTeamStatus`). The clock in the middle is [`super::clocks`]'.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::{round, show};
use tf2_hud::layout::Rect;
use tf2_hud::props::Props;
use tf2_hud::scene::Embed;

use super::brush::{Brush, Drawing, Layer, Set, both, color, fill, image, leading, remap};
use super::files::at;
use super::moments::looks_dead;
use super::{Live, Part, since, step};
use crate::hud::State;
use crate::hud::state::ScoreRow;

pub const FILE: &str = "resource/ui/hudmatchstatus.res";
pub const COUNTER: &str = "resource/ui/hudroundcounter.res";
/// `g_nMaxSupportedRounds`.
const MOST_ROUNDS: usize = 5;

/// What matchmaking and tournaments have on it: the doors, the sign of the round, the ranks.
fn is_not_ours(name: &str) -> bool {
    matches!(
        name,
        "roundsignmodel"
            | "matchdoors"
            | "countdownlabel"
            | "countdownlabelshadow"
            | "frontparticlepanel"
            | "rankuplabel"
            | "rankupshadowlabel"
            | "blueteampanel"
            | "redteampanel"
    )
}

/// `g_pszItemClassImagesRed`.
pub fn portrait_image(class: i32, team: i32, dead: bool) -> String {
    let name = match class {
        1 => "scout",
        2 => "sniper",
        3 => "soldier",
        4 => "demoman",
        5 => "medic",
        6 => "heavy",
        7 => "pyro",
        8 => "spy",
        9 => "engineer",
        _ => return "class_portraits/silhouette_alpha".to_owned(),
    };
    let team = if team == TF_TEAM_BLUE { "_blue" } else { "" };
    ["class_portraits/", name, team, if dead { "_grey" } else { "" }, "_alpha"].concat()
}

/// RED's and BLU's, which are still those from before the win for its first two seconds.
pub fn shown_scores(state: &State) -> (f64, f64) {
    let round = &state.round;
    let new = round.win.as_ref().filter(|win| win.round_complete && win.since.is_some_and(|since| since < 2.0));
    match new {
        Some(win) => (win.red_score_before.unwrap_or(win.red_score), win.blue_score_before.unwrap_or(win.blue_score)),
        None => (round.red_score, round.blue_score),
    }
}

struct Portrait {
    id: i32,
    team: i32,
    is_local: bool,
    /// From the clock outwards.
    place: usize,
    image: String,
    dead: bool,
    /// How far the card of the dead hangs down from behind the portrait.
    drop: f64,
    health: f64,
    respawn: String,
}

pub struct MatchBar<'a> {
    live: Live<'a>,
    portraits: Vec<Portrait>,
}

impl<'a> MatchBar<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let is_on = live.state.mvm.is_none();
        Self { live, portraits: if is_on { portraits(&live) } else { Vec::new() } }
    }
    pub fn is_on(state: &State) -> bool {
        state.mvm.is_none()
    }
}

/// Everyone, as his team sees him (`CTFTeamStatusPlayerPanel::Update`).
fn portraits(live: &Live) -> Vec<Portrait> {
    let Some(local) = live.local().filter(|local| local.team >= TF_TEAM_RED) else { return Vec::new() };
    let plays = |row: &&ScoreRow| matches!(row.team, TF_TEAM_RED | TF_TEAM_BLUE);
    let mut rows: Vec<&ScoreRow> = live.state.scoreboard.iter().filter(plays).collect();
    rows.sort_by_key(|row| row.id);
    // The player is innermost on his side.
    let own = usize::from(live.state.scoreboard.iter().any(|row| row.is_local));
    let mut next = [TF_TEAM_RED, TF_TEAM_BLUE].map(|team| if team == local.team { own } else { 0 });
    let one = |row: &ScoreRow| {
        let ours = row.team == local.team;
        let dead = looks_dead(row) || row.cls == 0;
        let moment = live.moments.players.get(&row.id);
        let next = &mut next[usize::from(row.team == TF_TEAM_BLUE)];
        let place = if row.is_local { 0 } else { *next };
        *next += usize::from(!row.is_local);
        // An enemy is a shadow until he dies, and then one sees what he was.
        let class = if ours || dead && row.feigning {
            row.cls
        } else if dead {
            moment.map_or(0, |moment| moment.died_as)
        } else {
            0
        };
        let p = since(live, moment.and_then(|moment| moment.changed_at), 0.2);
        let p = p * p;
        let (health, most) = (row.health.unwrap_or(0.0), row.max_health.unwrap_or(0.0));
        let wait = row.respawn_in.unwrap_or(0.0).trunc();
        Portrait {
            id: row.id,
            team: row.team,
            is_local: row.is_local,
            place,
            image: portrait_image(class, row.team, dead),
            dead,
            drop: if dead { p } else { 1.0 - p },
            health: if ours && !dead && health > 0.0 && most != 0.0 { step(health / most) } else { 0.0 },
            respawn: if ours && dead && row.cls != 0 && wait > 0.0 { show(wait) } else { String::new() },
        }
    };
    rows.into_iter().map(one).collect()
}

impl Part for MatchBar<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        if file != FILE {
            return None;
        }
        if is_not_ours(name) {
            return Some(false);
        }
        (Self::is_on(self.live.state) && matches!(name, "roundcounter" | "teamstatus")).then_some(true)
    }

    fn embeds(&self, file: &str, name: &str) -> Option<Vec<Embed>> {
        let is = Self::is_on(self.live.state) && file == FILE && name == "roundcounter";
        is.then(|| vec![Embed { file: COUNTER.to_owned(), ..Embed::default() }])
    }

    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        if file != FILE || !Self::is_on(self.live.state) {
            return None;
        }
        match name {
            "roundcounter" => lights(&self.live),
            "teamstatus" if !self.portraits.is_empty() => {
                let one = |one: &Portrait| {
                    let numbers =
                        [f64::from(one.id), f64::from(one.team), one.place as f64, step(one.drop), one.health];
                    let numbers = numbers.map(show).join(",");
                    [numbers.as_str(), if one.is_local { ",l," } else { "," }, &one.image, ",", &one.respawn].concat()
                };
                Some(Drawing {
                    key: self.portraits.iter().map(one).collect::<Vec<_>>().join(";"),
                    under: None,
                    layers: Box::new(|at, brush| {
                        let count = |team| self.portraits.iter().filter(|one| one.team == team).count();
                        self.portraits.iter().map(|one| portrait(at, brush, one, count(one.team))).collect()
                    }),
                })
            }
            _ => None,
        }
    }
}

fn lights<'a>(live: &Live<'a>) -> Option<Drawing<'a>> {
    let limit = live.state.round.win_limit;
    if limit <= 0.0 {
        return None;
    }
    let (red, blue) = shown_scores(live.state);
    let layers = move |rect: Rect, brush: &Brush| {
        let own = at(brush.source, COUNTER, &["RoundCounter"]);
        let of = |key, otherwise| brush.px(own.as_ref().map_or(otherwise, |own| own.num(key, otherwise)));
        let start = of("indicator_start_offset", 4.0);
        let each = (of("indicator_max_wide", 30.0) / limit).trunc();
        let mut ops = Vec::new();
        let mut row = |block: &str, usual: &str, size: f64, count: f64, side: f64| {
            let own = at(brush.source, COUNTER, &["RoundCounter", block]);
            let of = |key, otherwise| brush.px(own.as_ref().map_or(otherwise, |own| own.num(key, otherwise)));
            let (w, h, y) = (of("wide", size), of("tall", size), rect.y + of("ypos", 0.0));
            let picture = own.as_ref().and_then(|own| own.get("image")).unwrap_or(usual);
            for i in (0..MOST_ROUNDS).map(|i| i as f64).take_while(|i| *i < limit && *i < count) {
                let middle = side * (start + each * i + (each / 2.0).trunc());
                let x = rect.x + (rect.w / 2.0).trunc() + middle - (w / 2.0).trunc();
                ops.push(image(picture, Rect { x, y, w, h }));
            }
        };
        row("RoundIndicatorPanel_kv", "../hud/comp_round_counter_dot_bg", 6.0, limit, -1.0);
        row("RoundIndicatorPanel_kv", "../hud/comp_round_counter_dot_bg", 6.0, limit, 1.0);
        row("RoundWinPanelBlue_kv", "../hud/comp_round_counter_light_blue", 17.0, blue, -1.0);
        row("RoundWinPanelRed_kv", "../hud/comp_round_counter_light_red", 17.0, red, 1.0);
        vec![Layer::of(ops)]
    };
    Some(Drawing { key: [limit, red, blue].map(show).join(","), under: None, layers: Box::new(layers) })
}

fn portrait(rect: Rect, brush: &Brush, one: &Portrait, count: usize) -> Layer {
    let blue = one.team == TF_TEAM_BLUE;
    let block =
        |path: &[&str]| -> Props { at(brush.source, FILE, &[&["TeamStatus"], path].concat()).unwrap_or_default() };
    let status = block(&[]);
    let panels = block(&["playerpanels_kv"]);
    let of = |name: &str| block(&["playerpanels_kv", name]);
    // Both sides grow away from the clock. Seven or more share the width.
    let side = if blue { "team1" } else { "team2" };
    let key = |end: &str| [side, end].concat();
    let start = key("_base_x");
    let start = status.get(&start).unwrap_or(if blue { "c-45" } else { "c47" });
    let start = leading(start.strip_prefix(['c', 'C']).unwrap_or(start));
    let edge = rect.x + (rect.w / 2.0).trunc() + brush.px(start);
    let px = |key: &str, otherwise| brush.px(status.num(key, otherwise));
    let count = count as f64;
    let gap = remap(count, 6.0, 12.0, px("6v6_gap", 4.0), px("12v12_gap", 1.0)).trunc();
    let w = if count <= 6.0 {
        px("max_size", 19.0)
    } else {
        ((px(&key("_max_expand"), 133.0) - gap * (count - 1.0)) / count).trunc()
    };
    let out = (w + gap) * one.place as f64;
    let way = key("_grow_dir");
    let west = status.get(&way).map_or(blue, |way| way.eq_ignore_ascii_case("west"));
    let x = if west { edge - out - w } else { edge + out };
    let panel = Rect { x, y: rect.y, w, h: brush.px(panels.num("tall", 50.0)) };
    let place = |name: &str| brush.place(&of(name), panel);

    let mut ops = Vec::new();
    if one.drop > 0.0 {
        let down = |n: f64| panel.y + round(brush.px(n) * one.drop);
        let card = if blue { "../hud/comp_player_status_blue" } else { "../hud/comp_player_status" };
        ops.push(image(card, Rect { y: down(19.0), ..place("DeathPanel") }));
        ops.push(image("../hud/comp_player_status_skull", Rect { y: down(20.0), ..place("SkullPanel") }));
    }
    let end = match (one.is_local, one.dead) {
        (true, _) => "_local_player",
        (false, true) => "_dead",
        _ => "",
    };
    let behind = ["color_portrait_bg_", if blue { "blue" } else { "red" }, end].concat();
    let usual = match (one.is_local, blue) {
        (false, _) => None,
        (true, true) => Some("168 169 195 255"),
        (true, false) => Some("195 169 168 255"),
    };
    let behind = brush.color(panels.get(&behind).or(usual), color(0, 0, 0));
    ops.push(fill(place("classimagebg"), behind, 0.0));
    ops.push(image(&one.image, place("classimage")));
    if one.health > 0.0 {
        let bar = place("healthbar");
        let level = if one.health > panels.num("percentage_health_med", 0.6) {
            "color_bar_health_high"
        } else if one.health > panels.num("percentage_health_low", 0.3) {
            "color_bar_health_med"
        } else {
            "color_bar_health_low"
        };
        let part = |share: f64| Rect { w: round(bar.w * share.min(1.0)), ..bar };
        ops.push(fill(bar, brush.color(of("healthbar").get("bgcolor_override"), color(80, 80, 80)), 0.0));
        ops.push(fill(part(one.health), brush.color(panels.get(level), color(84, 191, 58)), 0.0));
        if one.health > 1.0 {
            let mut usual = color(255, 255, 255);
            usual.a = 160.0;
            let more = brush.color(of("overhealbar").get("fgcolor_override"), usual);
            ops.push(fill(part(one.health - 1.0), more, 0.0));
        }
    }
    if !one.respawn.is_empty() && one.drop > 0.0 {
        let label = of("respawntime");
        let own = label.get("fgcolor_override").or_else(|| label.get("fgcolor")).unwrap_or("Label.TextColor");
        let set =
            Set { font: label.get("font"), color: Some(brush.color(Some(own), super::brush::TAN)), ..Set::default() };
        let rect = Rect { y: panel.y + round(brush.px(21.0) * one.drop), ..brush.place(&label, panel) };
        ops.push(brush.text(rect, one.respawn.clone(), set));
    }
    Layer::within(ops, both(panel, rect))
}
