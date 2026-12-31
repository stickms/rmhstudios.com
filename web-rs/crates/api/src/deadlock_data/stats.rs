//! Everything the tracker derives from match lines (`stats.ts`, `impact.ts`).

use std::collections::HashMap;

use serde::{Serialize, Serializer};

use super::store::Line;
use crate::App;
use crate::fail::Fail;
use crate::js::{At, DAY, Json};
use crate::zone::Zone;

const UNRANKED: f64 = 1.0;
const PRIVATE_LOBBY: f64 = 2.0;
const RANKED: f64 = 4.0;
const PLACEMENT: f64 = 8.0;
const NORMAL: f64 = 1.0;
const STREET_BRAWL: f64 = 4.0;

pub const SECONDS_A_DAY: f64 = 86_400.0;

fn found_by_matchmaking(mode: f64) -> bool {
    mode == UNRANKED || mode == RANKED || mode == PLACEMENT
}

/// A 6v6 game found by matchmaking.
pub fn is_matchmade(m: &Line) -> bool {
    m.game_mode == NORMAL && found_by_matchmaking(m.match_mode)
}

pub fn is_ranked(m: &Line) -> bool {
    m.game_mode == NORMAL && m.match_mode == RANKED
}

pub fn is_private(m: &Line) -> bool {
    m.match_mode == PRIVATE_LOBBY
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Ranked,
    Unranked,
    Brawl,
}

pub const MODES: [Mode; 3] = [Mode::Ranked, Mode::Unranked, Mode::Brawl];

/// Which kind of game impact counts this as, or None for one it never counts.
pub fn impact_mode(m: &Line) -> Option<Mode> {
    if m.game_mode == STREET_BRAWL {
        return found_by_matchmaking(m.match_mode).then_some(Mode::Brawl);
    }
    if m.game_mode != NORMAL {
        return None;
    }
    if m.match_mode == RANKED || m.match_mode == PLACEMENT {
        return Some(Mode::Ranked);
    }
    (m.match_mode == UNRANKED).then_some(Mode::Unranked)
}

// ── Days in the tracker's zone ──

/// The calendar day of instants in the tracker's zone (`DEADLOCK_TIMEZONE`, New York, or UTC for a name nobody has).
pub struct Days {
    of: HashMap<i64, i64>,
    pub zone: String,
    pub today: i64,
    pub now: f64,
}

impl Days {
    /// `trackerTimeZone` and the day of each of these seconds and of `now`.
    pub async fn of(app: &App, now: f64, seconds: impl Iterator<Item = f64>) -> Result<Days, Fail> {
        let set = std::env::var("DEADLOCK_TIMEZONE").ok().map(|v| crate::js::trim(&v).to_owned());
        let name = set.filter(|v| !v.is_empty()).unwrap_or_else(|| "America/New_York".to_owned());
        let (zone, name) = match Zone::find(app, &name).await? {
            Some(zone) => (zone, name),
            None => (Zone::UTC, "UTC".to_owned()),
        };
        let mut all: Vec<i64> = seconds.chain([now]).map(|s| s as i64 * 1000).collect();
        all.sort_unstable();
        all.dedup();
        let offsets = zone.offsets(app, &all).await?;
        let of: HashMap<i64, i64> =
            all.iter().zip(offsets).map(|(ms, off)| (ms / 1000, (ms + off).div_euclid(DAY))).collect();
        let today = of.get(&(now as i64)).copied().unwrap_or_default();
        Ok(Days { of, zone: name, today, now })
    }

    pub fn day(&self, seconds: f64) -> i64 {
        self.of.get(&(seconds as i64)).copied().unwrap_or_else(|| (seconds as i64).div_euclid(86_400))
    }

    /// `YYYY-MM-DD`.
    pub fn key(day: i64) -> String {
        let iso = At(day * DAY).to_string();
        iso.split('T').next().unwrap_or_default().to_owned()
    }
}

#[derive(Clone, Copy)]
pub enum Window {
    Today,
    Week,
    Month,
    All,
}

pub const WINDOWS: [Window; 4] = [Window::Today, Window::Week, Window::Month, Window::All];

/// Something for each window.
#[derive(Serialize)]
pub struct Windows<T> {
    pub today: T,
    pub week: T,
    pub month: T,
    pub all: T,
}

impl<T> Windows<T> {
    pub fn make(mut of: impl FnMut(Window) -> T) -> Self {
        let [today, week, month, all] = WINDOWS.map(&mut of);
        Windows { today, week, month, all }
    }
}

pub fn in_window<'a>(lines: &[&'a Line], window: Window, days: &Days) -> Vec<&'a Line> {
    let span = match window {
        Window::All => return lines.to_vec(),
        Window::Today => {
            let today =
                |m: &&Line| days.now - m.started_at < 2.0 * SECONDS_A_DAY && days.day(m.started_at) == days.today;
            return lines.iter().copied().filter(today).collect();
        }
        Window::Week => 7.0 * SECONDS_A_DAY,
        Window::Month => 30.0 * SECONDS_A_DAY,
    };
    lines.iter().copied().filter(|m| days.now - m.started_at < span).collect()
}

fn div(a: f64, b: f64) -> f64 {
    if b > 0.0 { a / b } else { 0.0 }
}

fn kda_of(k: f64, d: f64, a: f64) -> f64 {
    (k + a) / d.max(1.0)
}

/// `Math.round`.
pub fn round(value: f64) -> f64 {
    (value + 0.5).floor()
}

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct Best {
    pub value: f64,
    pub match_id: f64,
    pub hero_id: f64,
}

fn better(best: Option<Best>, value: f64, m: &Line) -> Option<Best> {
    match best {
        Some(best) if value <= best.value => Some(best),
        _ => Some(Best { value, match_id: m.match_id, hero_id: m.hero_id }),
    }
}

pub fn newest_first<'a>(lines: &[&'a Line]) -> Vec<&'a Line> {
    let mut out = lines.to_vec();
    out.sort_by(|a, b| b.started_at.total_cmp(&a.started_at).then(b.match_id.total_cmp(&a.match_id)));
    out
}

#[derive(Serialize, Clone, Copy)]
pub struct Streak {
    pub won: bool,
    pub count: u32,
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub matches: f64,
    pub wins: f64,
    pub losses: f64,
    pub win_rate: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub avg_kills: f64,
    pub avg_deaths: f64,
    pub avg_assists: f64,
    pub kda: f64,
    pub avg_net_worth: f64,
    pub souls_per_min: f64,
    pub last_hits_per_min: f64,
    pub avg_last_hits: f64,
    pub avg_denies: f64,
    #[serde(rename = "avgDurationS")]
    pub avg_duration_s: f64,
    pub avg_level: f64,
    #[serde(rename = "timePlayedS")]
    pub time_played_s: f64,
    pub abandons: f64,
    pub detail_matches: f64,
    pub damage_per_min: f64,
    pub damage_taken_per_min: f64,
    pub healing_per_min: f64,
    pub obj_damage_per_min: f64,
    pub accuracy: f64,
    pub crit_rate: f64,
    pub mvps: f64,
    pub best_kills: Option<Best>,
    pub best_assists: Option<Best>,
    pub best_net_worth: Option<Best>,
    pub best_kda: Option<Best>,
    pub best_damage: Option<Best>,
    pub current: Option<Streak>,
    pub longest_win_streak: u32,
    pub longest_loss_streak: u32,
    pub rank_delta: f64,
}

pub fn summarize(input: &[&Line]) -> Summary {
    let lines = newest_first(input);
    let mut s = Summary::default();
    let (mut net, mut hits, mut denies, mut duration, mut level) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut detail_s, mut damage, mut taken, mut healing, mut objective) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut hit, mut fired, mut bullets, mut crits) = (0.0, 0.0, 0.0, 0.0);
    for &m in &lines {
        if m.won {
            s.wins += 1.0;
        }
        s.kills += m.kills;
        s.deaths += m.deaths;
        s.assists += m.assists;
        net += m.net_worth;
        hits += m.last_hits;
        denies += m.denies;
        duration += m.duration_s;
        level += m.hero_level;
        if m.abandoned_s.is_some_and(|t| t != 0.0) {
            s.abandons += 1.0;
        }
        s.rank_delta += m.rank_delta.unwrap_or(0.0);
        s.best_kills = better(s.best_kills, m.kills, m);
        s.best_assists = better(s.best_assists, m.assists, m);
        s.best_net_worth = better(s.best_net_worth, m.net_worth, m);
        s.best_kda = better(s.best_kda, round(kda_of(m.kills, m.deaths, m.assists) * 100.0) / 100.0, m);
        if let Some(d) = m.details.as_ref().filter(|d| !d.is_null()) {
            let of = |name: &str| d.get(name).and_then(Json::as_f64).unwrap_or(0.0);
            s.detail_matches += 1.0;
            detail_s += m.duration_s;
            damage += of("playerDamage");
            taken += of("damageTaken");
            healing += of("healing");
            objective += of("objDamage");
            hit += of("shotsHit");
            fired += of("shotsHit") + of("shotsMissed");
            bullets += of("heroBulletsHit");
            crits += of("heroBulletsCrit");
            if of("mvpRank") == 1.0 {
                s.mvps += 1.0;
            }
            s.best_damage = better(s.best_damage, of("playerDamage"), m);
        }
    }
    streaks(&lines, &mut s);
    let n = lines.len() as f64;
    let (minutes, detail_minutes) = (duration / 60.0, detail_s / 60.0);
    s.matches = n;
    s.losses = n - s.wins;
    s.win_rate = div(s.wins, n);
    s.avg_kills = div(s.kills, n);
    s.avg_deaths = div(s.deaths, n);
    s.avg_assists = div(s.assists, n);
    s.kda = if n > 0.0 { kda_of(s.kills, s.deaths, s.assists) } else { 0.0 };
    s.avg_net_worth = div(net, n);
    s.souls_per_min = div(net, minutes);
    s.last_hits_per_min = div(hits, minutes);
    s.avg_last_hits = div(hits, n);
    s.avg_denies = div(denies, n);
    s.avg_duration_s = div(duration, n);
    s.avg_level = div(level, n);
    s.time_played_s = duration;
    s.damage_per_min = div(damage, detail_minutes);
    s.damage_taken_per_min = div(taken, detail_minutes);
    s.healing_per_min = div(healing, detail_minutes);
    s.obj_damage_per_min = div(objective, detail_minutes);
    s.accuracy = div(hit, fired);
    s.crit_rate = div(crits, bullets);
    s
}

/// Streaks over lines sorted newest first.
fn streaks(newest: &[&Line], s: &mut Summary) {
    let mut run = 0;
    let mut run_won = None;
    for m in newest {
        if run_won == Some(m.won) {
            run += 1;
        } else {
            if let (Some(won), None) = (run_won, s.current) {
                s.current = Some(Streak { won, count: run });
            }
            run_won = Some(m.won);
            run = 1;
        }
        let longest = if m.won { &mut s.longest_win_streak } else { &mut s.longest_loss_streak };
        *longest = (*longest).max(run);
    }
    if let (Some(won), None) = (run_won, s.current) {
        s.current = Some(Streak { won, count: run });
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HeroLine {
    hero_id: f64,
    matches: f64,
    wins: f64,
    pub win_rate: f64,
    kills: f64,
    deaths: f64,
    assists: f64,
    kda: f64,
    avg_kills: f64,
    avg_deaths: f64,
    avg_assists: f64,
    souls_per_min: f64,
    last_hits_per_min: f64,
    #[serde(rename = "avgDurationS")]
    avg_duration_s: f64,
    last_played: f64,
    damage_per_min: Option<f64>,
    accuracy: Option<f64>,
    crit_rate: Option<f64>,
    obj_damage_per_min: Option<f64>,
    damage_mitigated_per_min: Option<f64>,
}

impl HeroLine {
    pub fn top(&self) -> (f64, f64, f64) {
        (self.hero_id, self.matches, self.win_rate)
    }
}

/// Grouped by a number, the groups in the order they first appear.
fn grouped<'a>(lines: &[&'a Line], by: impl Fn(&Line) -> f64) -> Vec<(f64, Vec<&'a Line>)> {
    let mut at: HashMap<u64, usize> = HashMap::new();
    let mut out: Vec<(f64, Vec<&Line>)> = Vec::new();
    for &m in lines {
        let key = by(m);
        let place = *at.entry(key.to_bits()).or_insert_with(|| {
            out.push((key, Vec::new()));
            out.len() - 1
        });
        out[place].1.push(m);
    }
    out
}

pub fn hero_table(lines: &[&Line], aggregates: &[Json]) -> Vec<HeroLine> {
    let mut out: Vec<HeroLine> = grouped(lines, |m| m.hero_id)
        .into_iter()
        .map(|(hero_id, list)| {
            let s = summarize(&list);
            let a = aggregates.iter().rev().find(|a| a.get("heroId").and_then(Json::as_f64) == Some(hero_id));
            let of = |name: &str| a.and_then(|a| a.get(name)).and_then(Json::as_f64);
            HeroLine {
                hero_id,
                matches: s.matches,
                wins: s.wins,
                win_rate: s.win_rate,
                kills: s.kills,
                deaths: s.deaths,
                assists: s.assists,
                kda: s.kda,
                avg_kills: s.avg_kills,
                avg_deaths: s.avg_deaths,
                avg_assists: s.avg_assists,
                souls_per_min: s.souls_per_min,
                last_hits_per_min: s.last_hits_per_min,
                avg_duration_s: s.avg_duration_s,
                last_played: list.iter().fold(f64::NEG_INFINITY, |most, m| most.max(m.started_at)),
                damage_per_min: of("damagePerMin"),
                accuracy: of("accuracy"),
                crit_rate: of("critRate"),
                obj_damage_per_min: of("objDamagePerMin"),
                damage_mitigated_per_min: of("damageMitigatedPerMin"),
            }
        })
        .collect();
    out.sort_by(|x, y| y.matches.total_cmp(&x.matches).then(y.last_played.total_cmp(&x.last_played)));
    out
}

#[derive(Serialize)]
pub struct ActivityDay {
    day: String,
    matches: u32,
    wins: u32,
}

/// Matches per day for the `count` days ending today, oldest first, empty days included.
pub fn activity(lines: &[&Line], days: &Days, count: i64) -> Vec<ActivityDay> {
    let first = days.today - (count - 1);
    let mut out: Vec<ActivityDay> =
        (first..=days.today).map(|d| ActivityDay { day: Days::key(d), matches: 0, wins: 0 }).collect();
    let oldest = days.now - count as f64 * SECONDS_A_DAY - SECONDS_A_DAY;
    for m in lines {
        if m.started_at < oldest {
            continue;
        }
        let Ok(place) = usize::try_from(days.day(m.started_at) - first) else { continue };
        let Some(row) = out.get_mut(place) else { continue };
        row.matches += 1;
        row.wins += u32::from(m.won);
    }
    out
}

/// Matches per hour of the week, UTC: index = weekday (0 Sunday) * 24 + hour.
pub fn hour_of_week(lines: &[&Line]) -> Vec<u32> {
    let mut out = vec![0; 168];
    for m in lines {
        let hours = (m.started_at as i64).div_euclid(3600);
        // 1970 began on a Thursday.
        out[(hours + 4 * 24).rem_euclid(168) as usize] += 1;
    }
    out
}

#[derive(Serialize)]
pub struct RankPoint {
    t: f64,
    badge: f64,
}

pub fn rank_history(lines: &[&Line]) -> Vec<RankPoint> {
    let mut points: Vec<RankPoint> = lines
        .iter()
        .filter_map(|m| Some(RankPoint { t: m.started_at, badge: m.rank_badge.filter(|b| *b > 0.0)? }))
        .collect();
    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    points.split_off(points.len().saturating_sub(240))
}

pub fn badge_at(lines: &[&Line], at: f64) -> Option<f64> {
    let mut best: Option<(f64, f64)> = None;
    for m in lines {
        let Some(badge) = m.rank_badge.filter(|b| *b > 0.0) else { continue };
        if m.started_at <= at && best.is_none_or(|(t, _)| m.started_at > t) {
            best = Some((m.started_at, badge));
        }
    }
    best.map(|b| b.1)
}

/// The last `n` results, newest first.
pub fn form(lines: &[&Line], n: usize) -> Vec<bool> {
    newest_first(lines).iter().take(n).map(|m| m.won).collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedPlayer {
    account_id: f64,
    hero_id: f64,
    team: f64,
    won: bool,
    kills: f64,
    deaths: f64,
    assists: f64,
    net_worth: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedMatch {
    match_id: f64,
    started_at: f64,
    #[serde(rename = "durationS")]
    duration_s: f64,
    match_mode: f64,
    players: Vec<FeedPlayer>,
}

/// Stack members' lines by match, newest first.
pub fn feed(lines: &[&Line], limit: usize) -> Vec<FeedMatch> {
    let mut out: Vec<FeedMatch> = grouped(lines, |m| m.match_id)
        .into_iter()
        .map(|(match_id, list)| FeedMatch {
            match_id,
            started_at: list[0].started_at,
            duration_s: list[0].duration_s,
            match_mode: list[0].match_mode,
            players: list
                .iter()
                .map(|m| FeedPlayer {
                    account_id: m.account_id.unwrap_or_default(),
                    hero_id: m.hero_id,
                    team: m.team,
                    won: m.won,
                    kills: m.kills,
                    deaths: m.deaths,
                    assists: m.assists,
                    net_worth: m.net_worth,
                })
                .collect(),
        })
        .collect();
    out.sort_by(|a, b| b.started_at.total_cmp(&a.started_at).then(b.match_id.total_cmp(&a.match_id)));
    out.truncate(limit);
    out
}

#[derive(Serialize)]
pub struct Duo {
    a: f64,
    b: f64,
    matches: u32,
    wins: u32,
}

/// Every pair of members who were on the same team in a match, most played first.
pub fn duos(lines: &[&Line]) -> Vec<Duo> {
    let mut at: HashMap<(u64, u64), usize> = HashMap::new();
    let mut pairs: Vec<Duo> = Vec::new();
    for mut game in feed(lines, usize::MAX) {
        game.players.sort_by(|x, y| x.account_id.total_cmp(&y.account_id));
        for (i, a) in game.players.iter().enumerate() {
            for b in &game.players[i + 1..] {
                if a.team != b.team {
                    continue;
                }
                let place = *at.entry((a.account_id.to_bits(), b.account_id.to_bits())).or_insert_with(|| {
                    pairs.push(Duo { a: a.account_id, b: b.account_id, matches: 0, wins: 0 });
                    pairs.len() - 1
                });
                pairs[place].matches += 1;
                pairs[place].wins += u32::from(a.won);
            }
        }
    }
    pairs.sort_by(|x, y| y.matches.cmp(&x.matches).then(y.wins.cmp(&x.wins)));
    pairs
}

/// Matches where two or more members were on one team, and how many of those were won.
pub fn party_record(lines: &[&Line]) -> (u32, u32) {
    let (mut matches, mut wins) = (0, 0);
    for game in feed(lines, usize::MAX) {
        let mut teams: Vec<(f64, u32, bool)> = Vec::new();
        for p in &game.players {
            match teams.iter_mut().find(|t| t.0 == p.team) {
                Some(team) => team.1 += 1,
                None => teams.push((p.team, 1, p.won)),
            }
        }
        if let Some(party) = teams.iter().find(|t| t.1 >= 2) {
            matches += 1;
            wins += u32::from(party.2);
        }
    }
    (matches, wins)
}

// ── Impact ──

const MIN_PRIOR_GAMES: f64 = 2.0;
const Z_CAP: f64 = 2.5;

#[derive(Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub struct ImpactInput {
    pub matches: f64,
    detail_matches: f64,
    wins: f64,
    losses: f64,
    avg_kills: f64,
    avg_assists: f64,
    avg_deaths: f64,
    souls_per_min: f64,
    damage_per_min: f64,
    healing_per_min: f64,
    obj_damage_per_min: f64,
    win_rate: f64,
}

pub fn impact_input(s: &Summary) -> ImpactInput {
    ImpactInput {
        matches: s.matches,
        detail_matches: s.detail_matches,
        wins: s.wins,
        losses: s.losses,
        avg_kills: s.avg_kills,
        avg_assists: s.avg_assists,
        avg_deaths: s.avg_deaths,
        souls_per_min: s.souls_per_min,
        damage_per_min: s.damage_per_min,
        healing_per_min: s.healing_per_min,
        obj_damage_per_min: s.obj_damage_per_min,
        win_rate: s.win_rate,
    }
}

/// The inputs of each kind of game the player has, in the order the kinds first appear.
pub struct ModeInputs(pub Vec<(Mode, ImpactInput)>);

impl ModeInputs {
    fn of(&self, mode: Mode) -> Option<&ImpactInput> {
        self.0.iter().find(|(m, _)| *m == mode).map(|(_, input)| input)
    }
}

impl Serialize for ModeInputs {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(self.0.iter().map(|(mode, input)| (mode, input)))
    }
}

/// Impact's inputs for each window.
pub fn mode_windows(lines: &[&Line], days: &Days) -> Windows<ModeInputs> {
    let mut by_mode: Vec<(Mode, Vec<&Line>)> = Vec::new();
    for &l in lines {
        let Some(mode) = impact_mode(l) else { continue };
        match by_mode.iter_mut().find(|(m, _)| *m == mode) {
            Some((_, list)) => list.push(l),
            None => by_mode.push((mode, vec![l])),
        }
    }
    Windows::make(|w| {
        let inputs = by_mode.iter().filter_map(|(mode, list)| {
            let s = summarize(&in_window(list, w, days));
            (s.matches > 0.0).then(|| (*mode, impact_input(&s)))
        });
        ModeInputs(inputs.collect())
    })
}

#[derive(Serialize, Clone, Copy)]
pub struct Weights {
    pub ranked: f64,
    pub unranked: f64,
    pub brawl: f64,
}

impl Weights {
    fn of(&self, mode: Mode) -> f64 {
        match mode {
            Mode::Ranked => self.ranked,
            Mode::Unranked => self.unranked,
            Mode::Brawl => self.brawl,
        }
    }

    /// `cleanWeights` of a saved row, or the defaults.
    pub fn clean(row: Option<(f64, f64, f64)>) -> Weights {
        let clean = |v: f64, or: f64| if v.is_finite() { round(v.clamp(0.0, 2.0) * 100.0) / 100.0 } else { or };
        match row {
            Some((r, u, b)) => Weights { ranked: clean(r, 1.0), unranked: clean(u, 0.7), brawl: clean(b, 0.3) },
            None => Weights { ranked: 1.0, unranked: 0.7, brawl: 0.3 },
        }
    }
}

type Factor = (fn(&ImpactInput) -> f64, f64, f64, bool);

/// The figure, its weight, its sign, and whether it needs a match's details.
const FACTORS: [Factor; 8] = [
    (|s| s.avg_kills, 0.17, 1.0, false),
    (|s| s.avg_assists, 0.15, 1.0, false),
    (|s| s.avg_deaths, 0.12, -1.0, false),
    (|s| s.souls_per_min, 0.15, 1.0, false),
    (|s| s.damage_per_min, 0.13, 1.0, true),
    (|s| s.healing_per_min, 0.06, 1.0, true),
    (|s| s.obj_damage_per_min, 0.08, 1.0, true),
    (|s| s.win_rate, 0.14, 1.0, false),
];

fn median(mut v: Vec<f64>) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let mid = v.len() / 2;
    if v.len() % 2 == 1 { v[mid] } else { (v[mid - 1] + v[mid]) / 2.0 }
}

/// Each one's score among these, in their order.
fn scores(all: &[ImpactInput]) -> Vec<f64> {
    let stats = FACTORS.map(|(figure, _, _, detail)| {
        let games = |s: &ImpactInput| if detail { s.detail_matches } else { s.matches };
        let have: Vec<&ImpactInput> = all.iter().filter(|s| games(s) > 0.0).collect();
        let prior = median(have.iter().map(|s| games(s)).collect()).max(MIN_PRIOR_GAMES);
        if have.len() < 2 {
            return (0.0, 0.0, prior);
        }
        let n = have.len() as f64;
        let mean = have.iter().fold(0.0, |sum, s| sum + figure(s)) / n;
        let sd = (have.iter().fold(0.0, |sum, s| sum + (figure(s) - mean).powi(2)) / n).sqrt();
        (mean, sd, prior)
    });
    all.iter()
        .map(|s| {
            let (mut sum, mut weights) = (0.0, 0.0);
            for ((figure, weight, sign, detail), (mean, sd, prior)) in FACTORS.iter().zip(&stats) {
                let n = if *detail { s.detail_matches } else { s.matches };
                if n <= 0.0 || *sd == 0.0 {
                    continue;
                }
                let pulled = (n * figure(s) + prior * mean) / (n + prior);
                sum += weight * ((sign * (pulled - mean)) / sd).clamp(-Z_CAP, Z_CAP);
                weights += weight;
            }
            if weights > 0.0 { sum / weights } else { 0.0 }
        })
        .collect()
}

/// `modeImpactBoard` with at least one game: who it rates, as (place in `all`, rating), the best first.
pub fn mode_impact(all: &[ModeInputs], weights: Weights) -> Vec<(usize, f64)> {
    let active: Vec<Mode> = MODES.into_iter().filter(|m| weights.of(*m) > 0.0).collect();
    let games = |i: &ModeInputs| active.iter().filter_map(|m| i.of(*m)).map(|s| s.matches).sum::<f64>();
    let eligible: Vec<usize> = (0..all.len()).filter(|i| games(&all[*i]) >= 1.0).collect();
    let mut sums = vec![(0.0, 0.0, 0.0); eligible.len()];
    for &mode in &active {
        let played: Vec<(usize, ImpactInput)> = eligible
            .iter()
            .enumerate()
            .filter_map(|(at, i)| Some((at, *all[*i].of(mode).filter(|s| s.matches > 0.0)?)))
            .collect();
        let inputs: Vec<ImpactInput> = played.iter().map(|p| p.1).collect();
        for ((at, input), score) in played.iter().zip(scores(&inputs)) {
            let w = weights.of(mode) * input.matches;
            sums[*at].0 += w * score;
            sums[*at].1 += w;
            sums[*at].2 += input.matches;
        }
    }
    let mut lines: Vec<(usize, f64, f64)> = eligible
        .iter()
        .zip(sums)
        .map(|(i, (sum, weight, matches))| (*i, if weight > 0.0 { sum / weight } else { 0.0 }, matches))
        .collect();
    lines.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.total_cmp(&a.2)));
    lines.into_iter().map(|(i, score, _)| (i, round((50.0 + 15.0 * score).clamp(0.0, 100.0)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(match_id: f64, won: bool) -> Line {
        Line {
            match_id,
            started_at: match_id,
            won,
            kills: 4.0,
            deaths: 2.0,
            game_mode: 1.0,
            match_mode: 4.0,
            ..Line::default()
        }
    }

    #[test]
    fn streaks_count_from_the_newest() {
        let games = [line(1.0, false), line(2.0, true), line(3.0, true)];
        let all: Vec<&Line> = games.iter().collect();
        let s = summarize(&all);
        assert_eq!((s.matches, s.wins, s.longest_win_streak, s.longest_loss_streak), (3.0, 2.0, 2, 1));
        assert!(matches!(s.current, Some(Streak { won: true, count: 2 })));
        assert_eq!(s.kda, 2.0);
        assert_eq!(hour_of_week(&all[..1])[4 * 24], 1);
    }
}
