//! The clocks and the flags.
//!
//! The round's clock is `ObjectiveStatusTimePanel` of `hudmatchstatus.res`, which loads `hudobjectivetimepanel.res`
//! into itself: what is behind it, its ring, and the words under it (`CTFHudTimeStatus`). King of the Hill has one for
//! each team instead. The flags are `hudobjectiveflagpanel.res` (`CTFHudFlagObjectives`), whose two panels load
//! `flagstatus.res`: a compass to the flag, the briefcase, and how it is. In Mann vs. Machine that shows the bomb.

use source_sim::constants::{TF_TEAM_BLUE, TF_TEAM_RED};
use tf2_hud::js::{round, show};
use tf2_hud::layout::Rect;
use tf2_hud::scene::{ANGLE_KEY, Across, Down, Embed, RING_KEY};

use super::brush::{Brush, Drawing, Layer, Set, TAN, remap};
use super::files::at;
use super::match_bar::{FILE as MATCH, shown_scores};
use super::moments::{ADDED_SECONDS, Added};
use super::{Live, Over, Part, embed, label, shown, step};
use crate::hud::State;
use crate::hud::state::{Flag, FlagStatus, Koth, Mode, MvmPhase, RoundState, Timer, clock};

pub const FLAGS: &str = "resource/ui/hudobjectiveflagpanel.res";
pub const KOTH: &str = "resource/ui/hudobjectivekothtimepanel.res";
/// Those they load into their panels.
pub const TIME_PANEL: &str = "resource/ui/hudobjectivetimepanel.res";
pub const FLAG_STATUS: &str = "resource/ui/flagstatus.res";
const CLOCK: &str = "objectivestatustimepanel";

/// Whole seconds, and the one that runs does not count.
pub fn clock_text(seconds: f64) -> String {
    clock(seconds.floor())
}

/// The word under a clock. Of several the last shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Setup,
    Waiting,
    SuddenDeath,
    Overtime,
}
const TAGS: [(Tag, &str, &str); 4] = [
    (Tag::Setup, "setuplabel", "setupbg"),
    (Tag::Waiting, "waitingforplayerslabel", "waitingforplayersbg"),
    (Tag::SuddenDeath, "suddendeathlabel", "suddendeathbg"),
    (Tag::Overtime, "overtimelabel", "overtimebg"),
];

/// `CTFHudTimeStatus::SetExtraTimePanels`. In King of the Hill a clock has overtime only when it is over itself.
fn tag(state: &State, overtime: bool, left: f64) -> Option<Tag> {
    let round = &state.round;
    if overtime && (round.mode != Mode::Koth || left <= 0.0) {
        Some(Tag::Overtime)
    } else if round.round_state == RoundState::Stalemate && round.mode != Mode::Arena {
        Some(Tag::SuddenDeath)
    } else if round.waiting {
        Some(Tag::Waiting)
    } else {
        round.timer.as_ref().filter(|timer| timer.setup).map(|_| Tag::Setup)
    }
}

/// The words that are up, for the animations that make them pulse.
pub fn tags(state: &State) -> Vec<Tag> {
    let round = &state.round;
    match (&round.koth, &round.timer) {
        (Some(koth), _) if round.mode == Mode::Koth && !round.waiting => {
            [koth.red, koth.blue].iter().filter_map(|left| tag(state, koth.overtime, *left)).collect()
        }
        (_, Some(timer)) => tag(state, timer.overtime, timer.remaining).into_iter().collect(),
        _ => Vec::new(),
    }
}

/// `n.toFixed(3)` for a share.
fn fixed(n: f64) -> String {
    format!("{n:.3}")
}

fn time_panel(team: i32, tag: Option<Tag>, left: f64, length: f64) -> Embed {
    let red = team == TF_TEAM_RED;
    let behind = if red { "../hud/objectives_timepanel_red_bg" } else { "../hud/objectives_timepanel_blue_bg" };
    let ring = if length > 0.0 { (left.floor() / length).min(1.0) } else { 1.0 };
    let mut panels = vec![
        ("timepanelbg", vec![("image", behind.to_owned())]),
        ("timepanelprogressbar", vec![(RING_KEY, fixed(ring))]),
    ];
    for (one, label, behind) in TAGS {
        panels.extend([label, behind].map(|name| (name, vec![shown(tag == Some(one))])));
    }
    embed(TIME_PANEL.to_owned(), panels)
}

struct Side<'a> {
    team: i32,
    left: f64,
    length: f64,
    added: &'a [Added],
}

/// None of them in Mann vs. Machine, or while one looks at who killed him.
pub struct Clocks<'a> {
    live: Live<'a>,
    main: Option<&'a Timer>,
    both: Option<&'a Koth>,
}

impl<'a> Clocks<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let state = live.state;
        let round = &state.round;
        let seen = state.mvm.is_none() && state.freezecam.is_none();
        let koth = round.mode == Mode::Koth;
        Self {
            live,
            main: round.timer.as_ref().filter(|_| seen && (!koth || round.waiting)),
            both: round.koth.as_ref().filter(|_| seen && koth && !round.waiting),
        }
    }
    pub fn on(&self) -> Option<&'static str> {
        self.both.map(|_| KOTH)
    }
    fn side(&self, file: &str, name: &str) -> Option<Side<'a>> {
        let both = self.both.filter(|_| file == KOTH)?;
        let [_, red, blue] = &self.live.moments.added;
        Some(match name {
            "redtimer" => Side { team: TF_TEAM_RED, left: both.red, length: both.red_length, added: red },
            "bluetimer" => Side { team: TF_TEAM_BLUE, left: both.blue, length: both.blue_length, added: blue },
            _ => return None,
        })
    }

    /// The scripts give `TimePanelValue` its colour, of one panel or the other. Both have that name, so the two
    /// animations are played here.
    fn color(&self, active: bool) -> String {
        const LIT: [f64; 3] = [235.0, 226.0, 202.0];
        const DIM: [f64; 3] = [142.0, 134.0, 115.0];
        /// `ActiveTimerHighlight`: from when, for how long, and to what.
        const STEPS: [(f64, f64, f64); 7] = [
            (0.1, 0.1, 1.0),
            (0.3, 0.1, 0.0),
            (0.5, 0.1, 1.0),
            (0.7, 0.1, 0.0),
            (0.9, 0.1, 1.0),
            (1.1, 0.1, 0.0),
            (1.3, 0.3, 1.0),
        ];
        let changed = self.live.moments.clock_changed_at.filter(|_| !self.live.still);
        let t = changed.map_or(f64::INFINITY, |at| self.live.state.now - at);
        let lit = if !active {
            (1.0 - t / 0.4).max(0.0)
        } else if t < 1.6 {
            let begun = STEPS.iter().filter(|(from, ..)| t >= *from);
            begun.fold(0.0, |lit, (from, seconds, to)| lit + (to - lit) * ((t - from) / seconds).min(1.0))
        } else {
            1.0
        };
        let of = |i: usize| show(round(DIM[i] + (LIT[i] - DIM[i]) * lit));
        [&of(0), " ", &of(1), " ", &of(2), " 255"].concat()
    }
}

impl Part for Clocks<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        match (file, name) {
            (MATCH, CLOCK) => Some(self.main.is_some()),
            // The bar lights the clock that runs, and does not move a card behind it (`UpdateActiveTeam`).
            (KOTH, "activetimerbg") => Some(false),
            _ => None,
        }
    }

    fn embeds(&self, file: &str, name: &str) -> Option<Vec<Embed>> {
        let state = self.live.state;
        if let Some(main) = self.main.filter(|_| file == MATCH && name == CLOCK) {
            let team = self.live.local().map_or(0, |local| local.team);
            let tag = tag(state, main.overtime, main.remaining);
            return Some(vec![time_panel(team, tag, main.remaining, main.length)]);
        }
        let side = self.side(file, name)?;
        let tag = tag(state, self.both.is_some_and(|both| both.overtime), side.left);
        Some(vec![time_panel(side.team, tag, side.left, side.length)])
    }

    fn set(&self, file: &str, name: &str, _: &str, parent: &str) -> Option<Over> {
        if name != "timepanelvalue" {
            return None;
        }
        if let Some(main) = self.main.filter(|_| file == MATCH) {
            return Some(label(clock_text(main.remaining)));
        }
        let side = self.side(file, parent)?;
        let color = self.color(self.both.is_some_and(|both| both.active == side.team));
        Some(vec![("labeltext", clock_text(side.left)), ("fgcolor", color.clone()), ("fgcolor_override", color)])
    }

    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        let live = &self.live;
        if self.main.is_some() && file == MATCH && name == CLOCK {
            return time_added(live, MATCH, "ObjectiveStatusTimePanel", &live.moments.added[0]);
        }
        let side = self.side(file, name)?;
        time_added(live, KOTH, if side.team == TF_TEAM_RED { "RedTimer" } else { "BlueTimer" }, side.added)
    }
}

/// "+0:30" goes past the clock, green for time that came and red for time that was taken (`CTFHudTimeStatus::Paint`).
fn time_added<'a>(live: &Live<'a>, file: &'static str, panel: &'static str, all: &[Added]) -> Option<Drawing<'a>> {
    let age = |one: &Added| (one.seconds, (live.state.now - one.at) / ADDED_SECONDS);
    let now: Vec<_> = all.iter().map(age).filter(|(_, age)| (0.0..1.0).contains(age)).collect();
    if now.is_empty() {
        return None;
    }
    let one = |(seconds, age): &(f64, f64)| [&show(*seconds), "@", &show(step(*age))].concat();
    let key = now.iter().map(one).collect::<Vec<_>>().join(",");
    let layers = move |rect: Rect, brush: &Brush| {
        let more = at(brush.source, file, &[panel, "if_match"]).unwrap_or_default();
        let own = more.over(at(brush.source, file, &[panel]).unwrap_or_default());
        let (start, end) = (brush.px(own.num("delta_item_start_y", 12.0)), brush.px(own.num("delta_item_end_y", 50.0)));
        let one = |(seconds, age): &(f64, f64)| {
            let color = if *seconds > 0.0 {
                own.get("positivecolor").unwrap_or("0 255 0 255")
            } else {
                own.get("negativecolor").unwrap_or("255 0 0 255")
            };
            let words = [if *seconds > 0.0 { "+" } else { "-" }, &clock(seconds.abs())].concat();
            let y = rect.y + (start + (end - start) * age).trunc();
            let place = Rect { x: rect.x + brush.px(own.num("delta_item_x", 35.0)), y, w: rect.w, h: brush.px(30.0) };
            let set = Set {
                font: Some(own.get("delta_item_font").unwrap_or("HudFontMediumSmall")),
                color: Some(brush.color(Some(color), TAN)),
                align: Some(Across::Left),
                valign: Some(Down::Top),
                wrap: false,
            };
            Layer {
                ops: vec![brush.text(place, words, set)],
                clip: None,
                alpha: Some(remap(*age, 0.5, 1.0, 1.0, 0.0)),
            }
        };
        now.iter().map(one).collect()
    };
    Some(Drawing { key, under: None, layers: Box::new(layers) })
}

/// Those that only other modes have: Mannpower's poison, and what is for the one who carries a flag.
fn is_extra(name: &str) -> bool {
    matches!(name, "poisonicon" | "poisontimelabel" | "carriedimage" | "captureflag" | "speccarriedimage")
}
fn compass(name: &str, bearing: Option<f64>) -> Over {
    let image = ["../hud/objectives_flagpanel_compass_", name].concat();
    vec![("image", image), (ANGLE_KEY, show(bearing.unwrap_or(0.0)))]
}

enum Up<'a> {
    Bomb,
    Flags {
        red: Option<&'a Flag>,
        blue: Option<&'a Flag>,
        mine: Option<&'a Flag>,
        /// Through whose eyes one looks: his number and his team.
        watched: Option<(i32, i32)>,
    },
}

/// The panel of the flags, or of the bomb.
pub struct Flags<'a> {
    live: Live<'a>,
    up: Option<Up<'a>>,
}

impl<'a> Flags<'a> {
    pub fn new(live: Live<'a>) -> Self {
        let round = &live.state.round;
        let of = |team: i32| round.flags.iter().find(|flag| flag.team == team);
        let up = match &live.state.mvm {
            Some(mvm) => matches!(mvm.phase, MvmPhase::Wave | MvmPhase::Tank).then_some(Up::Bomb),
            // A win hides what is to be done.
            None if round.mode != Mode::Ctf || round.flags.is_empty() || round.win.is_some() => None,
            None => {
                let local = live.local().filter(|local| !local.alive);
                let watched = local.and_then(|local| local.spectating.as_ref()).filter(|one| one.in_eye);
                Some(Up::Flags {
                    red: of(TF_TEAM_RED),
                    blue: of(TF_TEAM_BLUE),
                    mine: round.flags.iter().find(|flag| flag.carried_by_local),
                    watched: watched.map(|one| (one.id, one.team)),
                })
            }
        };
        Self { live, up }
    }
    pub fn on(&self) -> Option<&'static str> {
        self.up.as_ref().map(|_| FLAGS)
    }
    pub fn conditions(&self) -> &'static [&'static str] {
        match self.up {
            Some(Up::Bomb) => &["if_hybrid_single", "if_mvm"],
            Some(Up::Flags { red: None, .. } | Up::Flags { blue: None, .. }) => &["if_hybrid_single"],
            _ => &[],
        }
    }
    /// For every file, for the labels are of the element around the panel too.
    pub fn all_vars(&self) -> Vec<(&'static str, String)> {
        let Some(Up::Flags { .. }) = self.up else { return Vec::new() };
        let round = &self.live.state.round;
        // Without a limit the panel counts the teams' scores (`tf_flag_caps_per_round 0`).
        let (red, blue) = if round.flag_cap_limit > 0.0 {
            (round.red_flag_caps, round.blue_flag_caps)
        } else {
            shown_scores(self.live.state)
        };
        vec![("bluescore", show(blue)), ("redscore", show(red)), ("rounds", show(round.flag_cap_limit))]
    }
    fn flag(&self, name: &str) -> Option<(&'a Flag, &'static str)> {
        let Some(Up::Flags { red, blue, .. }) = &self.up else { return None };
        match name {
            "redflag" => red.map(|flag| (flag, "red")),
            "blueflag" => blue.map(|flag| (flag, "blue")),
            _ => None,
        }
    }
}

impl Part for Flags<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let up = self.up.as_ref().filter(|_| file == FLAGS)?;
        let state = self.live.state;
        let Up::Flags { mine, watched, .. } = up else {
            return match name {
                "blueflag" => Some(state.freezecam.is_none()),
                _ => (name == "redflag" || is_extra(name)).then_some(false),
            };
        };
        let round = &state.round;
        Some(match name {
            // Who carries one sees that one and the way home in the place of the two.
            "redflag" | "blueflag" => self.flag(name).is_some() && mine.is_none() && state.freezecam.is_none(),
            "carriedimage" => mine.is_some(),
            "captureflag" => mine.is_some() && round.capture_bearing.is_some(),
            "speccarriedimage" => watched.is_some_and(|(id, _)| {
                round.flags.iter().any(|flag| flag.status == FlagStatus::Stolen && flag.carrier_id == id)
            }),
            "playingto" | "playingtobg" => round.flag_cap_limit > 0.0,
            _ => return is_extra(name).then_some(false),
        })
    }

    fn embeds(&self, file: &str, name: &str) -> Option<Vec<Embed>> {
        let up = self.up.as_ref().filter(|_| file == FLAGS)?;
        if let (Up::Bomb, Some(mvm)) = (up, &self.live.state.mvm) {
            if name != "blueflag" {
                return None;
            }
            // The compass flashes while the bomb is close to the hatch.
            let red = mvm.bomb_carried && mvm.bomb_alarm && !self.live.still
                && (self.live.state.now / 0.2).floor() % 2.0 == 1.0;
            let image = if mvm.bomb_carried { "../hud/bomb_carried" } else { "../hud/bomb_dropped" };
            let panels = vec![
                ("arrow", compass(if red { "grey_with_red" } else { "grey" }, mvm.bomb_bearing)),
                ("briefcase", vec![("image", image.to_owned())]),
            ];
            return Some(vec![embed(FLAG_STATUS.to_owned(), panels)]);
        }
        let (flag, team) = self.flag(name)?;
        let Up::Flags { watched, .. } = up else { return None };
        // Through its carrier's eyes the compass would point at himself.
        let is_his = watched.is_some_and(|(id, _)| id == flag.carrier_id);
        let icon = match flag.status {
            FlagStatus::Home => "../hud/objectives_flagpanel_ico_flag_home",
            FlagStatus::Stolen => "../hud/objectives_flagpanel_ico_flag_moving",
            FlagStatus::Dropped => "../hud/objectives_flagpanel_ico_flag_dropped",
        };
        let panels = vec![
            ("arrow", compass(&[team, if is_his { "_noArrow" } else { "" }].concat(), flag.bearing)),
            ("statusicon", vec![("image", icon.to_owned())]),
        ];
        Some(vec![embed(FLAG_STATUS.to_owned(), panels)])
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let Some(Up::Flags { mine, watched, .. }) = self.up.as_ref().filter(|_| file == FLAGS) else { return None };
        let red = self.live.local().is_some_and(|local| local.team == TF_TEAM_RED);
        match name {
            "carriedimage" => Some(vec![("image", mine.as_ref()?.icon.clone())]),
            "speccarriedimage" => {
                let (_, team) = (*watched)?;
                let other = if team == TF_TEAM_RED { "blue" } else { "red" };
                Some(vec![("image", ["../hud/objectives_flagpanel_carried_", other].concat())])
            }
            // Clear until `FlagOutline` flies it in.
            "outlineimage" => Some(vec![("alpha", "0".into())]),
            "captureflag" => {
                Some(compass(if red { "red" } else { "blue" }, self.live.state.round.capture_bearing))
            }
            _ => None,
        }
    }
}
