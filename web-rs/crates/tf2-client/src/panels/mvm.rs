//! Mann vs. Machine's panels, as their classes lay them out: the bar of the wave with an icon for each kind of robot
//! (`CWaveStatusPanel`), the tanks (`CMvMBossStatusPanel`), and the card after a wave. The files say where they are and
//! how they look; the code makes what is behind the icons as wide as they are, sizes the bars, and loads a file for each
//! robot and each tank. The numbers with a name of their own are the game's, and a HUD may set them on the panel.

use tf2_hud::js::show;
use tf2_hud::layout::Rect;
use tf2_hud::props::Props;
use tf2_hud::scene::Embed;

use super::brush::{Brush, Drawing, Layer, image};
use super::death::SPECTATOR;
use super::files::block;
use super::{Live, Over, Part, digit, embed, label, shown};
use crate::hud::state::{Mvm, MvmPhase, Robot, RobotKind, WaveSummary};

pub const STATUS: &str = "resource/ui/hudmannvsmachinestatus.res";
pub const CURRENCY: &str = "resource/ui/hudcurrencyaccount.res";
const WAVE: &str = "resource/ui/wavestatuspanel.res";
const ENEMY: &str = "resource/ui/enemycountpanel.res";
const TANKS: &str = "resource/ui/tankstatuspanel.res";
const TANK: &str = "resource/ui/tankprogressbar.res";
const SUMMARY: &str = "resource/ui/wavecompletesummarypanel.res";
const WORLD: &str = "resource/ui/mvminworldcurrency.res";
const BOMB: &str = "resource/ui/mvmbombcarrierprogresspanel.res";
/// Those that the panels load into themselves.
pub const FILES: [&str; 7] = [WAVE, ENEMY, TANKS, TANK, SUMMARY, WORLD, BOMB];

// When each line of the card begins, and when it goes.
const MISSED: f64 = 2.0;
const RATING: f64 = 3.0;
const SCORE: f64 = 3.5;
const END: f64 = 16.0;
/// `SpyWarningFlash`: so long red, and then as long not.
const FLASH: f64 = 0.21;
/// More than any mission has.
const MOST_ICONS: usize = 64;
const TANK_GAP: f64 = 5.0;
const SPACER: f64 = 2.0;

fn whole(n: f64) -> String {
    show(n.trunc())
}

/// Giants, robots, and after the bar the support and the missions. While a wave runs only what the team has to know of
/// is up: Spies, support that is out and will end, and missions.
struct Shown<'a> {
    wave: Vec<&'a Robot>,
    /// One of a kind.
    extra: Vec<&'a Robot>,
    /// What is behind them has room for all.
    places: usize,
    bar: bool,
}

fn robots(mvm: &Mvm, all: bool, running: bool) -> Shown<'_> {
    let of = |kind: RobotKind| mvm.enemies.iter().take(MOST_ICONS).filter(move |one| one.kind == kind);
    let some = |one: &&Robot| one.count > 0.0;
    let support: Vec<_> = of(RobotKind::Support).collect();
    // The list of a wave never says that these come.
    let unsaid = |one: &Robot| matches!(one.icon.as_str(), "sentry_buster" | "teleporter");
    let mission: Vec<_> = of(RobotKind::Mission).filter(|one| some(one) || !running && !unsaid(one)).collect();
    let normal = of(RobotKind::Normal).filter(some);
    let wave: Vec<_> = if all {
        of(RobotKind::Giant).filter(some).chain(normal).collect()
    } else {
        normal.filter(|one| one.icon == "spy").collect()
    };
    let bar = !support.is_empty() || !mission.is_empty();
    let extra: Vec<_> =
        support.into_iter().filter(|one| all || one.limited && one.active).chain(mission).collect();
    let places = wave.len() + extra.len();
    let mut once: Vec<&Robot> = Vec::new();
    for one in extra {
        if !once.iter().any(|had| had.icon == one.icon) {
            once.push(one);
        }
    }
    Shown { wave, extra: once, places, bar }
}

pub struct Wave<'a> {
    live: Live<'a>,
    /// The file with the wave's panel: the HUD's, or the scoreboard's.
    status: &'a str,
    mvm: &'a Mvm,
    panel: Props,
    running: bool,
    spectating: bool,
    icons: Vec<Embed>,
    behind: Rect,
    /// How far it reaches on either side past a long word for "support".
    more: f64,
    separator_x: f64,
    support: (f64, f64),
    y: f64,
    labelled: bool,
    top: f64,
}

impl<'a> Wave<'a> {
    pub fn new(live: Live<'a>, status: &'a str) -> Option<Self> {
        let mvm = live.state.mvm.as_ref()?;
        let read = |file: &str, name: &str| block(live.source, file, name).unwrap_or_default();
        let panel = read(status, "WaveStatusPanel");
        let local = live.local();
        let spectating = local.is_none_or(|local| local.team < 2);
        let running = matches!(mvm.phase, MvmPhase::Wave | MvmPhase::Tank);
        // All are up between waves, for one who watches, and in a HUD whose panel says `verbose`.
        let all = panel.num("verbose", 0.0) != 0.0 || !running || spectating;
        let shown = robots(mvm, all, running);
        let lift = if live.source.minmode { -12.0 } else { 0.0 };
        let gap = panel.num("count_offset", 5.0);
        let enemy = read(ENEMY, "EnemyCountPanel");
        let (icon_w, icon_h) = (enemy.num("wide", 20.0), enemy.num("tall", 34.0));
        let separator = if shown.bar { read(WAVE, "SeparatorBar").num("wide", 1.0) + gap } else { 0.0 };
        let places = shown.places as f64;
        let icons_w = places * icon_w + (places - 1.0) * gap + separator;
        let w = panel.num("count_bg_min_width", 200.0).max(icons_w + gap * 3.0);
        let h = lift
            + if shown.places == 0 {
                panel.num("normal_height", 35.0)
            } else if all {
                panel.num("verbose_height", 65.0)
            } else {
                panel.num("verbose_height_no_numbers", 53.0)
            };
        let behind = Rect { x: panel.num("wide", 600.0) / 2.0 - w / 2.0, y: 0.0, w, h };
        let y = panel.num("count_ypos", 32.0) + lift;
        let mut x = behind.x + w / 2.0 - icons_w / 2.0;

        let usual = panel.get("color_normal").unwrap_or("TanLight").to_owned();
        let red = live.still || (live.state.now / FLASH).floor() % 2.0 == 0.0;
        let icon = |one: &Robot, count: String, x: &mut f64| {
            let warns = matches!(one.icon.as_str(), "spy" | "sentry_buster" | "engineer");
            let flashes =
                running && (one.kind == RobotKind::Mission && warns || one.kind == RobotKind::Normal && !all);
            let color = if one.kind == RobotKind::Giant {
                panel.get("color_miniboss").unwrap_or("RedSolid")
            } else if flashes && red {
                "RedSolid"
            } else {
                &usual
            };
            let image = ["../hud/leaderboard_class_", &one.icon].concat();
            let panels = vec![
                ("enemycountimage", vec![("image", image), self::shown(true)]),
                ("enemycountimagebg", vec![("bgcolor_override", color.to_owned())]),
                ("enemycountcritimagebg", vec![self::shown(one.crit)]),
            ];
            let mut out = embed(ENEMY.to_owned(), panels);
            out.at = Some(Rect { x: *x, y, w: icon_w, h: icon_h });
            out.vars.set("enemy_count", count);
            *x += icon_w + gap;
            out
        };
        let mut icons = Vec::new();
        for one in &shown.wave {
            icons.push(icon(one, if all { show(one.count) } else { String::new() }, &mut x));
        }
        let separator_x = x;
        let labelled = all && shown.bar;
        if labelled {
            x += separator;
        }
        let support_x = x;
        for one in &shown.extra {
            icons.push(icon(one, String::new(), &mut x));
        }
        let word = live.say("TF_MVM_Support", "Support", &[]);
        let end = if labelled {
            support_x + (live.measure)(&word, read(WAVE, "SupportLabel").get("font"))
        } else {
            0.0
        };
        let right = behind.x + w;
        let more = if end > right { end - right + gap * 1.5 } else { 0.0 };
        // Under the bar of one who watches someone.
        let watches = status == STATUS
            && live.state.freezecam.is_none()
            && local.is_some_and(|local| spectating || !local.alive);
        let top = if watches { read(SPECTATOR, "TopBar").num("tall", 0.0) } else { 0.0 };
        Some(Self {
            live,
            status,
            mvm,
            running,
            spectating,
            icons,
            behind,
            more,
            separator_x,
            support: (support_x, end),
            y,
            labelled,
            top,
            panel,
        })
    }

    /// The card, while it is up.
    fn summary(&self) -> Option<&'a WaveSummary> {
        self.mvm.summary.as_ref().filter(|summary| summary.age < END)
    }
    fn level(&self) -> f64 {
        self.mvm.bomb_level.unwrap_or(0.0).max(0.0)
    }
    /// How long ago the light began that warns of Spies, and how long it goes.
    fn swoop(&self) -> Option<(f64, f64, Props)> {
        let age = self.mvm.spies_age.filter(|_| !self.live.still)?;
        let own = block(self.live.source, self.status, "WarningSwoop").unwrap_or_default();
        Some((age, own.num("time", 0.3), own))
    }

    pub fn all_vars(&self) -> Vec<(&'static str, String)> {
        let live = &self.live;
        let mvm = self.mvm;
        let card = self.summary();
        let age = card.map_or(0.0, |card| card.age);
        // The numbers run up.
        let counts = |value: f64, from: f64, to: f64| {
            whole(value * if live.still { 1.0 } else { ((age - from) / (to - from)).min(1.0) })
        };
        let after = |at: f64, text: &dyn Fn(&WaveSummary) -> String| {
            card.filter(|_| age >= at).map(text).unwrap_or_default()
        };
        let score = |card: &WaveSummary| {
            let all = card.collected + card.missed;
            let share = if all > 0.0 { card.collected / all } else { 1.0 };
            let marks = [(1.0, "A+"), (0.9, "A"), (0.8, "B"), (0.7, "C"), (0.6, "D")];
            marks.iter().find(|(from, _)| share >= *from).map_or("F", |(_, mark)| mark).to_owned()
        };
        let wave = [&show(mvm.wave), " / ", &show(mvm.waves)].concat();
        let bonus = |card: &WaveSummary| if card.bonus > 0.0 { whole(card.bonus) } else { String::new() };
        vec![
            ("wave_count", live.say("TF_PVE_WaveCount", "Wave %s1", &[&wave])),
            ("titletext", live.say("TF_PVE_WaveComplete", "Wave Complete!", &[])),
            ("creditscollected", card.map(|card| counts(card.collected, 0.0, MISSED)).unwrap_or_default()),
            ("creditsmissed", after(MISSED, &|card| counts(card.missed, MISSED, RATING))),
            ("creditbonus", after(RATING, &bonus)),
            ("ratinglabel", after(RATING, &|_| live.say("TF_PVE_CreditRating", "Credit Rating", &[]))),
            ("ratingscore", after(SCORE, &score)),
            ("respeccount", String::new()),
            ("popfile", String::new()),
        ]
    }
}

impl Part for Wave<'_> {
    fn gate(&self, file: &str, name: &str, _: &str) -> Option<bool> {
        let mvm = self.mvm;
        if file == self.status {
            return match name {
                "bossstatuspanel" => Some(!mvm.bosses.is_empty()),
                "wavecompletesummarypanel" => Some(self.summary().is_some()),
                "inworldcurrencypanel" => {
                    Some(!self.spectating && self.live.local().is_some_and(|local| local.cls != 0))
                }
                "upgradelevelcontainer" => Some(self.running),
                "upgradelevelboss" => Some(self.level() == 4.0),
                "warningswoop" => Some(self.swoop().is_some_and(|(age, time, _)| age < time)),
                _ => stage(name).map(|_| self.level() < 4.0),
            };
        }
        match (file, name) {
            (WORLD, "currencygood" | "backgroundgood" | "currencybad" | "backgroundbad") => {
                let bad = mvm.missed.unwrap_or(0.0) > mvm.world_credits || !self.running && mvm.world_credits == 0.0;
                Some(name.ends_with("bad") == bad)
            }
            (SUMMARY, _) if name.starts_with("respec") => Some(false),
            (SUMMARY, _) if name.starts_with("creditbonus") => {
                Some(self.summary().is_some_and(|card| card.bonus > 0.0 && card.age >= RATING))
            }
            _ => None,
        }
    }

    fn embeds(&self, file: &str, name: &str) -> Option<Vec<Embed>> {
        if file != self.status {
            return None;
        }
        match name {
            "wavestatuspanel" => Some(self.icons.clone()),
            "upgradeprogresstrack" => Some(vec![embed(BOMB.to_owned(), Vec::new())]),
            "bossstatuspanel" => {
                let read = |name| block(self.live.source, TANK, name).unwrap_or_default();
                let row = read("TankProgressBar");
                let (w, h) = (row.num("wide", 190.0), row.num("tall", 18.0));
                let bar = read("ProgressBar").num("wide", 153.0);
                let behind = read("ProgressBarBG").num("wide", 155.0);
                let one = |(at, tank): (usize, &crate::hud::state::Boss)| {
                    let image = ["../hud/leaderboard_class_", &tank.icon].concat();
                    let panels = vec![
                        ("tankimage", vec![("image", image)]),
                        ("progressbar", vec![("wide", whole(bar * tank.health + SPACER))]),
                        ("progressbarbg", vec![("wide", whole(behind + SPACER))]),
                    ];
                    let at = Some(Rect { x: 5.0, y: TANK_GAP + at as f64 * h, w, h });
                    Embed { at, ..embed(TANK.to_owned(), panels) }
                };
                Some(self.mvm.bosses.iter().take(MOST_ICONS).enumerate().map(one).collect())
            }
            _ => None,
        }
    }

    fn set(&self, file: &str, name: &str, _: &str, _: &str) -> Option<Over> {
        let mvm = self.mvm;
        if file == self.status {
            return match name {
                // The tanks are pinned under it, and it is as high as what is behind it.
                "wavestatuspanel" => {
                    let mut out = vec![("tall", whole(self.behind.h + 2.0))];
                    if self.top != 0.0 {
                        out.push(("ypos", whole(self.top)));
                    }
                    Some(out)
                }
                "warningswoop" => Some(vec![("image", String::new())]),
                _ => stage(name).map(|at| {
                    let off = if self.level() >= at as f64 { "" } else { "_disabled" };
                    vec![("image", ["../hud/hud_mvm_bomb_upgrade_", &at.to_string(), off].concat())]
                }),
            };
        }
        let read = |file: &str, name: &str| block(self.live.source, file, name).unwrap_or_default();
        match (file, name) {
            (BOMB, "fillcontainer") => {
                let upgrade =
                    if self.level() >= 3.0 { 1.0 } else { mvm.bomb_upgrade.unwrap_or(0.0).clamp(0.0, 1.0) };
                let mask = read(BOMB, "FillContainer").num("wide", 20.0);
                Some(vec![("wide", whole(mask * (self.level() + 1.0) + mask * upgrade))])
            }
            (WAVE, "background") => Some(vec![
                ("xpos", whole(self.behind.x - self.more)),
                ("wide", whole(self.behind.w + self.more * 2.0)),
                ("tall", whole(self.behind.h)),
            ]),
            (WAVE, "progressbar") => {
                let left = if mvm.phase != MvmPhase::Complete && mvm.total > 0.0 { mvm.remaining / mvm.total } else { 0.0 };
                Some(vec![("wide", whole(read(WAVE, "ProgressBar").num("wide", 178.0) * left + SPACER))])
            }
            (WAVE, "progressbarbg") => {
                Some(vec![("wide", whole(read(WAVE, "ProgressBarBG").num("wide", 180.0) + SPACER))])
            }
            (WAVE, "separatorbar") => {
                Some(vec![shown(self.labelled), ("xpos", whole(self.separator_x)), ("ypos", whole(self.y))])
            }
            (WAVE, "supportlabel") => Some(vec![
                shown(self.labelled),
                ("xpos", whole(self.support.0)),
                ("ypos", whole(self.y + self.panel.num("support_label_yoffset", 20.0))),
                ("wide", whole(self.support.1 - self.support.0)),
            ]),
            (TANKS, "background") => {
                let row = read(TANK, "TankProgressBar").num("tall", 18.0);
                Some(vec![("tall", whole(mvm.bosses.len() as f64 * row + TANK_GAP * 2.0))])
            }
            (WORLD, "currencygood" | "currencybad") => Some(label(["$", &show(mvm.world_credits)].concat())),
            // Over the picture of the class: the player's panels as a whole are a layer lower than their file says.
            (CURRENCY, "currencystatuspanel") => Some(vec![("zpos", "1".into())]),
            (CURRENCY, _) if name.starts_with("currency") => {
                let credits = if self.live.still { mvm.credits } else { self.live.moments.credits };
                Some(label(["$", &show(credits)].concat()))
            }
            _ => None,
        }
    }

    fn draw(&self, file: &str, name: &str) -> Option<Drawing<'_>> {
        if file != self.status || name != "warningswoop" {
            return None;
        }
        let (age, time, own) = self.swoop()?;
        // The light goes up the panel (`CWarningSwoop::PaintBackground`).
        let up = (age / time).min(1.0);
        let layers = move |rect: Rect, _: &Brush| {
            let picture = own.get("image").unwrap_or("../sprites/obj_icons/warning_highlight");
            let at = Rect { y: rect.y + rect.h - (rect.h * up).trunc(), ..rect };
            vec![Layer::within(vec![image(picture, at)], rect)]
        };
        Some(Drawing { key: format!("{up:.2}"), under: None, layers: Box::new(layers) })
    }
}

fn stage(name: &str) -> Option<usize> {
    digit(name, "upgradelevel").filter(|at| (1..=3).contains(at))
}
