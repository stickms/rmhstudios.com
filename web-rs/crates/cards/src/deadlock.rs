//! The RMH Deadlock cards (`lib/og/deadlock-card.server.tsx`): the stack, a player and a match, in the tracker's own
//! look. The palette restates `--dl-*` of `features/deadlock/ui/deadlock.css`. What a card says is what its page says:
//! it is read from the public endpoints the pages read.

use std::io::Cursor;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use image::codecs::jpeg::JpegEncoder;
use image::imageops::{self, FilterType};
use image::{ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};
use serde::Deserialize;
use site_api::endpoint::Ctx;

use crate::draw::{Size, family};
use crate::html::{data_uri, div, esc, img, span};
use crate::media::{self, Fit, Picture};
use crate::theme::truncate;
use crate::{Env, Undrawn};

const W: f64 = 1200.0;
const H: f64 = 630.0;
const BG: &str = "#0b100f";
const BG_RGB: [u8; 3] = [0x0b, 0x10, 0x0f];
const RULE: &str = "#2a3732";
const RULE_2_RGB: [u8; 3] = [0x3a, 0x4a, 0x43];
const TEXT: &str = "#ffefd7";
const MUTED: &str = "#b6ad95";
const BRASS: &str = "#c6a269";
const BRASS_RGB: [u8; 3] = [0xc6, 0xa2, 0x69];
const BRASS_DEEP: &str = "#92703c";
const GOLD: &str = "#ffed79";
const EMBER: &str = "#ff410d";
const WIN: &str = "#5fe69e";
const SOULS: &str = "#70f8c1";
const LOSS: &str = "#ee5945";

const PAD_X: f64 = 64.0;
const PAD_Y: f64 = 48.0;
const SITE: &str = "rmhstudios.com/deadlock";
const ART: &str = "/sprites/deadlock";
const KEEP: Duration = Duration::from_secs(15 * 60);
/// The collage behind the stack card before anyone has played: Infernus, the first hero in the game's list.
const DEFAULT_BACKDROP: u32 = 1;
/// The card frame's proportions (130×210).
const FRAME_RATIO: f64 = 210.0 / 130.0;

/// `HERO_ART`: a hero's id, name and file slug.
const HEROES: &[(u32, &str, &str)] = &[
    (1, "Infernus", "infernus"),
    (2, "Seven", "seven"),
    (3, "Vindicta", "vindicta"),
    (4, "Lady Geist", "lady-geist"),
    (6, "Abrams", "abrams"),
    (7, "Wraith", "wraith"),
    (8, "McGinnis", "mcginnis"),
    (10, "Paradox", "paradox"),
    (11, "Dynamo", "dynamo"),
    (12, "Kelvin", "kelvin"),
    (13, "Haze", "haze"),
    (14, "Holliday", "holliday"),
    (15, "Bebop", "bebop"),
    (16, "Calico", "calico"),
    (17, "Grey Talon", "grey-talon"),
    (18, "Mo & Krill", "mo-and-krill"),
    (19, "Shiv", "shiv"),
    (20, "Ivy", "ivy"),
    (25, "Warden", "warden"),
    (27, "Yamato", "yamato"),
    (31, "Lash", "lash"),
    (35, "Viscous", "viscous"),
    (50, "Pocket", "pocket"),
    (52, "Mirage", "mirage"),
    (58, "Vyper", "vyper"),
    (60, "Sinclair", "sinclair"),
    (63, "Mina", "mina"),
    (64, "Drifter", "drifter"),
    (65, "Venator", "venator"),
    (66, "Victor", "victor"),
    (67, "Paige", "paige"),
    (69, "The Doorman", "the-doorman"),
    (72, "Billy", "billy"),
    (76, "Graves", "graves"),
    (77, "Apollo", "apollo"),
    (78, "Deadman Danny", "deadman-danny"),
    (79, "Rem", "rem"),
    (80, "Silver", "silver"),
    (81, "Celeste", "celeste"),
    (84, "Rat King", "rat-king"),
    (85, "Solomon", "solomon"),
    (86, "Violet", "violet"),
    (87, "Nurse Harrow", "nurse-harrow"),
    (88, "Baba", "baba"),
];

const RANK_NAMES: [&str; 12] = [
    "Obscurus",
    "Initiate",
    "Seeker",
    "Acolyte",
    "Sentinel",
    "Mystic",
    "Ritualist",
    "Emissary",
    "Oracle",
    "Phantom",
    "Ascendant",
    "Eternus",
];

fn hero(id: u32) -> Option<(&'static str, &'static str)> {
    HEROES.iter().find(|(known, _, _)| *known == id).map(|(_, name, slug)| (*name, *slug))
}

fn hero_slug(id: Option<u32>) -> Option<&'static str> {
    hero(id?).map(|(_, slug)| slug)
}

fn hero_label(id: u32) -> String {
    hero(id).map_or_else(|| format!("Hero {id}"), |(name, _)| name.to_owned())
}

/* ---- numbers, in English -------------------------------------------------- */

/// `value` times ten to the `shift`, rounded half up to `digits` places as `Intl` rounds: on the number's shortest
/// writing, not its binary one.
fn rounded(value: f64, shift: i32, digits: usize) -> String {
    if !value.is_finite() {
        return "0".to_owned();
    }
    let written = format!("{}", value.abs());
    let (whole, fraction) = written.split_once('.').unwrap_or((&written, ""));
    let mut all: Vec<u8> = whole.bytes().chain(fraction.bytes()).map(|b| b - b'0').collect();
    let point = whole.len() as i32 + shift;
    let keep = (point + digits as i32).max(0) as usize;
    let up = all.get(keep).is_some_and(|next| *next >= 5);
    all.resize(keep, 0);
    if up {
        let mut at = all.len();
        loop {
            if at == 0 {
                all.insert(0, 1);
                break;
            }
            at -= 1;
            all[at] = (all[at] + 1) % 10;
            if all[at] != 0 {
                break;
            }
        }
    }
    while all.len() < digits + 1 {
        all.insert(0, 0);
    }
    let split = all.len() - digits;
    let mut out = String::new();
    if value < 0.0 && all.iter().any(|d| *d != 0) {
        out.push('-');
    }
    let start = all[..split].iter().position(|d| *d != 0).unwrap_or(split - 1);
    for (i, digit) in all.iter().enumerate().take(split).skip(start) {
        if i > start && (split - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(char::from(b'0' + digit));
    }
    if digits > 0 {
        out.push('.');
        out.extend(all[split..].iter().map(|d| char::from(b'0' + d)));
    }
    out
}

fn en(value: f64, digits: usize) -> String {
    rounded(value, 0, digits)
}

fn pct(ratio: f64, digits: usize) -> String {
    format!("{}%", rounded(ratio, 2, digits))
}

/// `notation: 'compact'` with at most one place.
fn compact(value: f64) -> String {
    let units = ["", "K", "M", "B"];
    let mut unit = 0;
    while unit < 3 && value.abs() >= 1000f64.powi(unit as i32 + 1) {
        unit += 1;
    }
    loop {
        let text = rounded(value, -3 * unit as i32, 1);
        let text = text.strip_suffix(".0").unwrap_or(&text);
        if unit < 3 && matches!(text, "1,000" | "-1,000") {
            unit += 1;
            continue;
        }
        return format!("{text}{}", units[unit]);
    }
}

fn clock(seconds: f64) -> String {
    format!("{}:{:02}", (seconds / 60.0).floor(), (seconds % 60.0 + 0.5).floor() as u32)
}

fn mode_label(mode: u32) -> &'static str {
    match mode {
        4 => "Ranked",
        1 => "Unranked",
        2 => "Private lobby",
        3 => "Bots",
        8 => "Placement",
        7 => "Hero Labs",
        _ => "Other",
    }
}

fn rank_label(badge: u32) -> Option<String> {
    let name = RANK_NAMES.get((badge / 10) as usize).filter(|_| badge > 0)?;
    Some(if badge % 10 > 0 { format!("{name} {}", badge % 10) } else { (*name).to_owned() })
}

fn rank_art(badge: u32) -> Option<String> {
    let tier = badge / 10;
    (badge > 0 && tier <= 11).then(|| format!("{ART}/ranks/{tier}-{}.webp", if tier == 0 { 0 } else { badge % 10 }))
}

/* ---- what the endpoints say ----------------------------------------------- */

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(rename_all = "camelCase", default)]
struct Summary {
    matches: f64,
    detail_matches: f64,
    wins: f64,
    losses: f64,
    win_rate: f64,
    kda: f64,
    avg_kills: f64,
    avg_assists: f64,
    avg_deaths: f64,
    souls_per_min: f64,
    damage_per_min: f64,
    healing_per_min: f64,
    obj_damage_per_min: f64,
}

#[derive(Deserialize)]
struct Windows {
    today: Summary,
    week: Summary,
    all: Summary,
}

#[derive(Deserialize, Default)]
struct ModeInputs {
    ranked: Option<Summary>,
    unranked: Option<Summary>,
    brawl: Option<Summary>,
}

impl ModeInputs {
    fn get(&self, mode: usize) -> Option<&Summary> {
        [&self.ranked, &self.unranked, &self.brawl][mode].as_ref()
    }
}

#[derive(Deserialize)]
struct Impacts {
    #[serde(default)]
    today: ModeInputs,
    #[serde(default)]
    week: ModeInputs,
}

#[derive(Deserialize)]
struct Weights {
    ranked: f64,
    unranked: f64,
    brawl: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    #[serde(default)]
    account_id: u64,
    name: String,
    #[serde(default)]
    rank_badge: u32,
    #[serde(default)]
    is_stack: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Hero {
    hero_id: u32,
    #[serde(default)]
    matches: f64,
    #[serde(default)]
    win_rate: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    identity: Identity,
    windows: Windows,
    top_heroes: Vec<Hero>,
    impact: Impacts,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    members: Vec<Member>,
    totals: Windows,
    impact_weights: Weights,
}

#[derive(Deserialize)]
struct Report {
    identity: Identity,
    windows: Windows,
    heroes: Vec<Hero>,
    form: Vec<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Board {
    match_id: u64,
    duration_s: f64,
    match_mode: u32,
    winning_team: u32,
    players: Vec<Player>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    account_id: u64,
    name: Option<String>,
    is_stack: bool,
    team: u32,
    hero_id: u32,
    kills: f64,
    deaths: f64,
    assists: f64,
    net_worth: f64,
    mvp_rank: Option<u32>,
}

/* ---- impact (`features/deadlock/engine/impact.ts`) ------------------------ */

/// The kinds of game, in the order `ranked`, `unranked`, `brawl`.
const MODE_NAMES: [&str; 3] = ["ranked", "unranked", "Street Brawl"];

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Kills,
    Assists,
    Deaths,
    Souls,
    Damage,
    Healing,
    Objective,
    WinRate,
}

/// A figure, its weight, -1 where lower is better, and whether it is over games with scoreboard detail only.
const FACTORS: [(Key, f64, f64, bool); 8] = [
    (Key::Kills, 0.17, 1.0, false),
    (Key::Assists, 0.15, 1.0, false),
    (Key::Deaths, 0.12, -1.0, false),
    (Key::Souls, 0.15, 1.0, false),
    (Key::Damage, 0.13, 1.0, true),
    (Key::Healing, 0.06, 1.0, true),
    (Key::Objective, 0.08, 1.0, true),
    (Key::WinRate, 0.14, 1.0, false),
];

fn figure_of(key: Key, s: &Summary) -> f64 {
    match key {
        Key::Kills => s.avg_kills,
        Key::Assists => s.avg_assists,
        Key::Deaths => s.avg_deaths,
        Key::Souls => s.souls_per_min,
        Key::Damage => s.damage_per_min,
        Key::Healing => s.healing_per_min,
        Key::Objective => s.obj_damage_per_min,
        Key::WinRate => s.win_rate,
    }
}

fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    if values.len() % 2 == 1 { values[mid] } else { f64::midpoint(values[mid - 1], values[mid]) }
}

/// Each summary's score, and each figure's capped standard score (`impactBoard`, over players who all have a game).
fn board_of(players: &[&Summary]) -> Vec<(f64, [Option<f64>; 8])> {
    let games = |s: &Summary, detail: bool| if detail { s.detail_matches } else { s.matches };
    let stats: Vec<(f64, f64, f64)> = FACTORS
        .iter()
        .map(|&(key, _, _, detail)| {
            let have: Vec<&&Summary> = players.iter().filter(|s| games(s, detail) > 0.0).collect();
            let prior = median(have.iter().map(|s| games(s, detail)).collect()).max(2.0);
            if have.len() < 2 {
                return (0.0, 0.0, prior);
            }
            let n = have.len() as f64;
            let mean = have.iter().map(|s| figure_of(key, s)).sum::<f64>() / n;
            let sd = (have.iter().map(|s| (figure_of(key, s) - mean).powi(2)).sum::<f64>() / n).sqrt();
            (mean, sd, prior)
        })
        .collect();
    players
        .iter()
        .map(|s| {
            let mut parts = [None; 8];
            let (mut sum, mut weights) = (0.0, 0.0);
            for (i, &(key, weight, sign, detail)) in FACTORS.iter().enumerate() {
                let n = games(s, detail);
                let (mean, sd, prior) = stats[i];
                if n <= 0.0 || sd == 0.0 {
                    continue;
                }
                let pulled = (n * figure_of(key, s) + prior * mean) / (n + prior);
                let z = (sign * (pulled - mean) / sd).clamp(-2.5, 2.5);
                parts[i] = Some(z);
                sum += weight * z;
                weights += weight;
            }
            (if weights > 0.0 { sum / weights } else { 0.0 }, parts)
        })
        .collect()
}

struct Line {
    member: usize,
    score: f64,
    rating: i64,
    best: Option<(Key, usize)>,
    games: [f64; 3],
    matches: f64,
}

/// `modeImpactBoard`, best first.
fn impact_board(inputs: &[&ModeInputs], weights: &Weights, least: f64) -> Vec<Line> {
    let weights = [weights.ranked, weights.unranked, weights.brawl];
    let active: Vec<usize> = (0..3).filter(|mode| weights[*mode] > 0.0).collect();
    let games = |of: &ModeInputs, mode: usize| of.get(mode).map_or(0.0, |s| s.matches);
    let eligible: Vec<usize> = (0..inputs.len())
        .filter(|i| active.iter().map(|mode| games(inputs[*i], *mode)).sum::<f64>() >= least.max(1.0))
        .collect();
    #[expect(clippy::type_complexity, reason = "a board's places and their figures, used here alone")]
    let boards: Vec<Vec<(usize, (f64, [Option<f64>; 8]))>> = (0..3)
        .map(|mode| {
            if !active.contains(&mode) {
                return Vec::new();
            }
            let played: Vec<(usize, &Summary)> = eligible
                .iter()
                .filter_map(|i| inputs[*i].get(mode).filter(|s| s.matches > 0.0).map(|s| (*i, s)))
                .collect();
            let summaries: Vec<&Summary> = played.iter().map(|(_, s)| *s).collect();
            played.iter().map(|(i, _)| *i).zip(board_of(&summaries)).collect()
        })
        .collect();
    let mut lines: Vec<Line> = eligible
        .iter()
        .map(|&member| {
            let (mut sum, mut weight_sum, mut matches) = (0.0, 0.0, 0.0);
            let (mut best, mut best_pull) = (None, 0.0);
            let mut played = [0.0; 3];
            for &mode in &active {
                let Some(input) = inputs[member].get(mode).filter(|s| s.matches > 0.0) else { continue };
                let Some((_, (score, parts))) = boards[mode].iter().find(|(i, _)| *i == member) else { continue };
                let w = weights[mode] * input.matches;
                sum += w * score;
                weight_sum += w;
                played[mode] = input.matches;
                matches += input.matches;
                for (i, part) in parts.iter().enumerate() {
                    if let Some(z) = part
                        && w * FACTORS[i].1 * z > best_pull
                    {
                        best_pull = w * FACTORS[i].1 * z;
                        best = Some((FACTORS[i].0, mode));
                    }
                }
            }
            let score = if weight_sum > 0.0 { sum / weight_sum } else { 0.0 };
            let rating = (50.0 + 15.0 * score).clamp(0.0, 100.0).round() as i64;
            Line { member, score, rating, best, games: played, matches }
        })
        .collect();
    lines.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| b.matches.total_cmp(&a.matches)));
    lines
}

/// A player's strongest impact figure, as the stack page words it: the value and its unit.
fn impact_figure(key: Option<Key>, s: &Summary) -> (String, String) {
    let (value, unit) = match key {
        Some(Key::Assists) => (en(s.avg_assists, 1), "assists a game"),
        Some(Key::Deaths) => (en(s.avg_deaths, 1), "deaths a game, the stack’s fewest"),
        Some(Key::Souls) => (en(s.souls_per_min, 0), "souls a minute"),
        Some(Key::Damage) => (en(s.damage_per_min, 0), "hero damage a minute"),
        Some(Key::Healing) => (en(s.healing_per_min, 0), "healing a minute"),
        Some(Key::Objective) => (en(s.obj_damage_per_min, 0), "objective damage a minute"),
        Some(Key::WinRate) => (pct(s.win_rate, 0), "of their games won"),
        Some(Key::Kills) | None => (en(s.avg_kills, 1), "kills a game"),
    };
    (value, unit.to_owned())
}

/* ---- pictures ------------------------------------------------------------- */

/// A file of the art, decoded.
async fn art(env: &Env, name: &str) -> Option<RgbaImage> {
    let bytes = media::public(env, &format!("{ART}/{name}")).await?;
    tokio::task::spawn_blocking(move || image::load_from_memory(&bytes).ok().map(|image| image.to_rgba8()))
        .await
        .ok()?
}

/// Scaled to cover `width`×`height`, and cut from the top: `across` of the spare width stands to the left.
fn cover(source: &RgbaImage, width: u32, height: u32, across: f64) -> RgbaImage {
    let scale = (f64::from(width) / f64::from(source.width())).max(f64::from(height) / f64::from(source.height()));
    let w = ((f64::from(source.width()) * scale).round() as u32).max(width);
    let h = ((f64::from(source.height()) * scale).round() as u32).max(height);
    let scaled = imageops::resize(source, w, h, FilterType::Lanczos3);
    let left = (f64::from(w - width) * across).round() as u32;
    imageops::crop_imm(&scaled, left, 0, width, height).to_image()
}

/// The hero's collage on the night ground. It is open on its left, where the words are.
async fn collage(env: &Env, slug: Option<&str>) -> Option<String> {
    let source = art(env, &format!("heroes/{}-bg.webp", slug?)).await?;
    tokio::task::spawn_blocking(move || {
        let cut = cover(&source, 1200, 630, 1.0);
        let flat = RgbImage::from_fn(1200, 630, |x, y| {
            let [r, g, b, a] = cut.get_pixel(x, y).0;
            let on = |c: u8, under: u8| {
                ((u32::from(c) * u32::from(a) + u32::from(under) * (255 - u32::from(a)) + 127) / 255) as u8
            };
            Rgb([on(r, BG_RGB[0]), on(g, BG_RGB[1]), on(b, BG_RGB[2])])
        });
        let mut out = Vec::new();
        flat.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 82)).ok()?;
        Some(data_uri("image/jpeg", &out))
    })
    .await
    .ok()?
}

/// The hero's painted card in the game's card frame: cut to the backer's notched shape, the frame's border over it in
/// brass. A PNG `width` wide.
async fn portrait_picture(env: &Env, slug: Option<&str>, width: u32) -> Option<String> {
    let slug = slug?;
    let height = (f64::from(width) * FRAME_RATIO).round() as u32;
    let (name_of_card, name_of_backer, name_of_border) =
        (format!("heroes/{slug}-card.webp"), "frame/card-backer.webp", "frame/card-border.webp");
    let (card, backer, border) =
        tokio::join!(art(env, &name_of_card), art(env, name_of_backer), art(env, name_of_border));
    let (card, backer, border) = (card?, backer?, border?);
    tokio::task::spawn_blocking(move || {
        let scaled = (f64::from(card.width()) * f64::from(height) / f64::from(card.height())).round() as u32;
        let layer = cover(&card, width, height, if scaled >= width { 0.4 } else { 0.5 });
        let mask = imageops::resize(&backer, width, height, FilterType::Lanczos3);
        let border = imageops::resize(&border, width, height, FilterType::Lanczos3);
        let mut out = RgbaImage::from_pixel(width, height, Rgba([RULE_2_RGB[0], RULE_2_RGB[1], RULE_2_RGB[2], 255]));
        imageops::overlay(&mut out, &layer, 0, 0);
        for (pixel, mask) in out.pixels_mut().zip(mask.pixels()) {
            pixel.0[3] = ((u32::from(pixel.0[3]) * u32::from(mask.0[3]) + 127) / 255) as u8;
        }
        let brass = RgbaImage::from_fn(width, height, |x, y| {
            Rgba([BRASS_RGB[0], BRASS_RGB[1], BRASS_RGB[2], border.get_pixel(x, y).0[3]])
        });
        imageops::overlay(&mut out, &brass, 0, 0);
        let mut png = Vec::new();
        out.write_to(&mut Cursor::new(&mut png), ImageFormat::Png).ok()?;
        Some(data_uri("image/png", &png))
    })
    .await
    .ok()?
}

async fn icon(env: &Env, slug: Option<&str>) -> Option<String> {
    let source = format!("{ART}/heroes/{}-icon.webp", slug?);
    Some(media::load(env, &source, 38.0, 38.0, Fit::Cover, true).await?.src)
}

async fn badge_picture(env: &Env, badge: u32) -> Option<Picture> {
    media::load(env, &rank_art(badge)?, 84.0, 68.0, Fit::Contain, true).await
}

/* ---- parts ---------------------------------------------------------------- */

fn pulp() -> String {
    format!("{}, {}", family::PULP, family::OTHERS)
}

/// The night ground, the collage, and a veil that keeps the words' side dark.
fn frame(collage: Option<&str>, children: &str) -> String {
    let whole = format!("display:flex;position:absolute;left:0;top:0;width:{W}px;height:{H}px");
    let mut inner = collage.map_or_else(String::new, |src| img(src, W, H, "position:absolute;left:0;top:0"));
    inner += &div(
        &format!(
            "{whole};background-image:linear-gradient(90deg, {BG} 0%, {BG} 34%, rgba(11,16,15,0.82) 56%, rgba(11,16,15,0.35) 100%)"
        ),
        "",
    );
    inner += &div(
        &format!("{whole};background-image:linear-gradient(180deg, rgba(11,16,15,0) 55%, rgba(11,16,15,0.85) 100%)"),
        "",
    );
    // The brass rule the tracker's header sits on, and its ember stroke.
    inner +=
        &div(&format!("display:flex;position:absolute;left:0;top:0;width:{W}px;height:6px;background:{BRASS}"), "");
    inner += &div(
        &format!("display:flex;position:absolute;left:{PAD_X}px;top:0;width:96px;height:6px;background:{EMBER}"),
        "",
    );
    inner += &div(
        &format!(
            "display:flex;flex-direction:column;position:relative;width:{W}px;height:{H}px;padding:{PAD_Y}px {PAD_X}px {}px",
            PAD_Y - 6.0
        ),
        children,
    );
    div(
        &format!(
            "display:flex;position:relative;width:{W}px;height:{H}px;background-color:{BG};color:{TEXT};font-family:{}",
            pulp()
        ),
        &inner,
    )
}

/// The wordmark as the tracker's header prints it, the page's kicker after it, and the address on the right.
fn top_bar(kicker: &str) -> String {
    let mut left = div(
        &format!(
            "display:flex;font-family:{}, {};font-weight:800;font-size:36px;letter-spacing:5px;color:{BRASS}",
            family::ORACLE,
            family::OTHERS
        ),
        "RMHLOCK",
    );
    left += &div(&format!("display:flex;width:2px;height:30px;background:{BRASS_DEEP}"), "");
    left += &div(
        &format!("display:flex;font-size:28px;font-weight:800;letter-spacing:3px;color:{EMBER}"),
        &esc(&kicker.to_uppercase()),
    );
    div(
        "display:flex;align-items:center;justify-content:space-between",
        &(div("display:flex;align-items:center;gap:22px", &left)
            + &div(&format!("display:flex;font-size:28px;font-weight:500;color:{MUTED}"), SITE)),
    )
}

/// A value, its label and its colour.
struct Figure(String, &'static str, &'static str);

/// A row of figures, each over a brass rule.
fn tally(list: &[Figure]) -> String {
    let inner: String = list
        .iter()
        .map(|Figure(value, label, tone)| {
            div(
                &format!("display:flex;flex-direction:column;border-top:2px solid {BRASS_DEEP};padding-top:10px"),
                &(div(&format!("display:flex;font-size:76px;font-weight:800;line-height:1;color:{tone}"), &esc(value))
                    + &div(
                        &format!(
                            "display:flex;margin-top:6px;font-size:26px;font-weight:500;letter-spacing:1px;color:{MUTED}"
                        ),
                        label,
                    )),
            )
        })
        .collect();
    div("display:flex;gap:40px", &inner)
}

/// The last games as W and L tiles: the letter says it, the colour only repeats it.
fn form_row(form: &[bool]) -> String {
    let mut inner =
        div(&format!("display:flex;margin-right:10px;font-size:26px;font-weight:500;color:{MUTED}"), "Last games");
    for &won in form {
        let (color, border, fill) = if won {
            (WIN, "rgba(95,230,158,0.55)", "rgba(95,230,158,0.10)")
        } else {
            (LOSS, "rgba(238,89,69,0.55)", "rgba(238,89,69,0.08)")
        };
        inner += &div(
            &format!(
                "display:flex;align-items:center;justify-content:center;width:36px;height:40px;font-size:26px;font-weight:800;color:{color};border:2px solid {border};background:{fill}"
            ),
            if won { "W" } else { "L" },
        );
    }
    div("display:flex;align-items:center;gap:6px", &inner)
}

/// The hero's framed card, with its name under it.
fn portrait(src: Option<&str>, width: f64, caption: Option<&str>) -> String {
    let Some(src) = src else { return String::new() };
    let mut inner = img(src, width, (width * FRAME_RATIO).round(), "");
    if let Some(caption) = caption {
        inner += &div(
            &format!("display:flex;margin-top:12px;font-size:28px;font-weight:800;letter-spacing:2px;color:{BRASS}"),
            &esc(&caption.to_uppercase()),
        );
    }
    div("display:flex;flex-direction:column;align-items:center;flex-shrink:0", &inner)
}

fn spacer() -> String {
    div("display:flex;flex:1", "")
}

/// Title sizes by length: one line where it fits, two at most.
fn title_size(title: &str, room: f64) -> f64 {
    (room / site_api::js::len(title).max(1) as f64 * 2.1).floor().clamp(64.0, 112.0)
}

async fn drawn(env: &Arc<Env>, html: String) -> Result<Bytes, Undrawn> {
    env.draw(html, Size::new(1200, 630)).await
}

async fn read<T: serde::de::DeserializeOwned>(env: &Env, path: &str) -> Option<T> {
    let body = env.host.own(path).await?;
    serde_json::from_slice(&body).map_err(|why| eprintln!("[cards] {path}: {why}")).ok()
}

/* ---- the stack card ------------------------------------------------------- */

struct StackModel {
    backdrop: Option<u32>,
    title: String,
    line: String,
    figures: Vec<Figure>,
    hero: Option<u32>,
}

fn stack_model(o: &Overview, title: &str, subtitle: &str) -> StackModel {
    let pick = |today: bool| {
        let inputs: Vec<&ModeInputs> =
            o.members.iter().map(|m| if today { &m.impact.today } else { &m.impact.week }).collect();
        let board = impact_board(&inputs, &o.impact_weights, if today { 1.0 } else { 3.0 });
        (!board.is_empty()).then_some((today, board))
    };
    let Some((today, board)) = pick(true).or_else(|| pick(false)) else {
        let all = &o.totals.all;
        // No leader this week: the collage of the most active member's hero, without a portrait or a name.
        let mut busiest: Option<&Member> = None;
        for member in &o.members {
            if busiest.is_none_or(|most| member.windows.all.matches > most.windows.all.matches) {
                busiest = Some(member);
            }
        }
        let figures = if all.matches > 0.0 {
            vec![
                Figure(pct(all.win_rate, 1), "Win rate, all time", GOLD),
                Figure(en(all.kda, 2), "KDA", TEXT),
                Figure(en(all.matches, 0), "Games", TEXT),
            ]
        } else {
            Vec::new()
        };
        return StackModel {
            backdrop: Some(busiest.and_then(|m| m.top_heroes.first()).map_or(DEFAULT_BACKDROP, |h| h.hero_id)),
            title: title.to_owned(),
            line: subtitle.to_owned(),
            figures,
            hero: None,
        };
    };
    let top = &board[0];
    let member = &o.members[top.member];
    let s = if today { &o.totals.today } else { &o.totals.week };
    let inputs = if today { &member.impact.today } else { &member.impact.week };
    // The best figure in its kind of game, else the kind they played most and kills.
    let (key, mode) = match top.best {
        Some((key, mode)) => (Some(key), Some(mode)),
        None => {
            let mut most = (None, 0.0);
            for (mode, games) in top.games.iter().enumerate() {
                if *games > most.1 {
                    most = (Some(mode), *games);
                }
            }
            (None, most.0)
        }
    };
    let (value, mut unit) = match mode.and_then(|mode| inputs.get(mode)) {
        Some(input) => impact_figure(key, input),
        None => impact_figure(None, if today { &member.windows.today } else { &member.windows.week }),
    };
    if let Some(mode) = mode {
        unit = format!("{unit} in {}", MODE_NAMES[mode]);
    }
    let name = &member.identity.name;
    let title = match (today, board.len() > 1) {
        (true, true) => format!("{name} led the stack today"),
        (true, false) => format!("{name} carried the flag alone today"),
        _ => format!("{name} leads the week"),
    };
    let impact = if board.len() > 1 { format!(", impact {}", top.rating) } else { String::new() };
    let hero = member.top_heroes.first().map(|h| h.hero_id);
    StackModel {
        backdrop: hero,
        title,
        line: format!(
            "{value} {unit}{impact}. The stack is {}-{} {}.",
            en(s.wins, 0),
            en(s.losses, 0),
            if today { "today" } else { "this week" }
        ),
        figures: vec![
            Figure(pct(s.win_rate, 1), "Win rate", GOLD),
            Figure(en(s.kda, 2), "KDA", TEXT),
            Figure(en(s.souls_per_min, 0), "Souls a minute", SOULS),
            Figure(en(s.matches, 0), "Games", TEXT),
        ],
        hero,
    }
}

fn big_title(title: &str, room: f64, extra: &str) -> String {
    div(
        &format!(
            "display:block;font-size:{}px;font-weight:800;line-height:0.98;line-clamp:2;overflow:hidden{extra}",
            title_size(title, room)
        ),
        &esc(title),
    )
}

fn line_under(text: &str, room: f64) -> String {
    div(
        &format!(
            "display:flex;margin-top:18px;font-size:32px;font-weight:500;line-height:1.2;color:{MUTED};max-width:{room}px"
        ),
        &esc(text),
    )
}

/// The stack's card (`/api/og/section/deadlock`): the leader the stack page leads with.
pub async fn stack(env: &Arc<Env>, ctx: &Ctx, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let _ = ctx;
    let overview: Overview = read(env, "/api/deadlock/stack")
        .await
        .ok_or_else(|| Undrawn::Failed("the stack could not be read".to_owned()))?;
    let m = stack_model(&overview, title, subtitle);
    let figures: Vec<String> = m.figures.iter().map(|Figure(value, label, _)| format!("{label}={value}")).collect();
    let key = format!("deadlock:stack|{}|{}|{}|{:?}|{:?}", m.title, m.line, figures.join("|"), m.hero, m.backdrop);
    env.kept(key, KEEP, async {
        let (back, card) =
            tokio::join!(collage(env, hero_slug(m.backdrop)), portrait_picture(env, hero_slug(m.hero), 220));
        let room = if card.is_some() { 760.0 } else { 1060.0 };
        let words = div(
            "display:flex;flex-direction:column;flex:1;min-width:0",
            &(big_title(&m.title, room, "") + &line_under(&truncate(&m.line, 110), room)),
        );
        let tallied = if m.figures.is_empty() { String::new() } else { tally(&m.figures) };
        let left = div("display:flex;flex-direction:column;flex:1;min-width:0;gap:34px", &(words + &tallied));
        let caption = m.hero.map(hero_label);
        let main = div(
            "display:flex;align-items:flex-end;gap:48px",
            &(left + &portrait(card.as_deref(), 220.0, caption.as_deref())),
        );
        drawn(env, frame(back.as_deref(), &(top_bar("The RMH Stack") + &spacer() + &main + &spacer()))).await
    })
    .await
}

/// Any other page of the tracker: its own title and line over the stack's collage.
pub async fn page_card(env: &Arc<Env>, title: &str, subtitle: &str) -> Result<Bytes, Undrawn> {
    let key = format!("deadlock:page|{title}|{subtitle}");
    env.kept(key, KEEP, async {
        let back = collage(env, hero_slug(Some(DEFAULT_BACKDROP))).await;
        let body = top_bar("The RMH Stack")
            + &spacer()
            + &big_title(title, 1060.0, "")
            + &line_under(subtitle, 1060.0)
            + &spacer();
        drawn(env, frame(back.as_deref(), &body)).await
    })
    .await
}

/* ---- the player card ------------------------------------------------------ */

/// A player's card. None when the site's API does not say.
pub async fn player(env: &Arc<Env>, account: u32) -> Option<Result<Bytes, Undrawn>> {
    let r: Report = read(env, &format!("/api/deadlock/players/{account}")).await?;
    let s = r.windows.all;
    let top = r.heroes.first();
    let kicker = if r.identity.is_stack { "RMH Stack" } else { "Player record" };
    let badge = r.identity.rank_badge;
    let figures = if s.matches > 0.0 {
        vec![
            Figure(pct(s.win_rate, 1), "Win rate", GOLD),
            Figure(en(s.kda, 2), "KDA", TEXT),
            Figure(en(s.souls_per_min, 0), "Souls a minute", SOULS),
            Figure(en(s.matches, 0), "Games", TEXT),
        ]
    } else {
        Vec::new()
    };
    let form: Vec<bool> = r.form.iter().take(10).copied().collect();
    let hero_id = top.map(|h| h.hero_id);
    let hero_line = top.map(|h| {
        format!("Most played: {}, {} games, {} won", hero_label(h.hero_id), en(h.matches, 0), pct(h.win_rate, 0))
    });
    let said: Vec<String> = figures.iter().map(|Figure(value, label, _)| format!("{label}={value}")).collect();
    let tiles: String = form.iter().map(|won| if *won { 'W' } else { 'L' }).collect();
    let key = format!(
        "deadlock:player|{}|{kicker}|{}|{badge}|{}|{tiles}|{hero_id:?}|{}",
        r.identity.account_id,
        r.identity.name,
        said.join("|"),
        hero_line.as_deref().unwrap_or("")
    );
    let name = r.identity.name;
    Some(
        env.kept(key, KEEP, async {
            let slug = hero_slug(hero_id);
            let (back, card, badge_art) =
                tokio::join!(collage(env, slug), portrait_picture(env, slug, 220), badge_picture(env, badge));
            let room = if card.is_some() { 760 } else { 1060 };
            let name_size = match site_api::js::len(&name) {
                0..=12 => 120,
                13..=18 => 100,
                _ => 84,
            };
            let mut left = div(
                &format!(
                    "display:block;font-size:{name_size}px;font-weight:800;line-height:1;line-clamp:1;overflow:hidden;max-width:{room}px"
                ),
                &esc(&name),
            );
            if let Some(rank) = rank_label(badge) {
                let mut row = badge_art.map_or_else(String::new, |b| img(&b.src, b.width, b.height, ""));
                row += &div(&format!("display:flex;font-size:38px;font-weight:800;color:{BRASS}"), &esc(&rank));
                left += &div("display:flex;align-items:center;gap:14px;margin-top:8px", &row);
            }
            left += &div("display:flex;height:30px", "");
            left += &if figures.is_empty() {
                div(
                    &format!("display:flex;font-size:34px;font-weight:500;color:{MUTED}"),
                    "No matchmade games on record yet.",
                )
            } else {
                tally(&figures)
            };
            if !form.is_empty() {
                left += &div("display:flex;height:26px", "");
                left += &form_row(&form);
            }
            let caption = hero_id.map(hero_label);
            let main = div(
                "display:flex;align-items:flex-end;gap:48px",
                &(div("display:flex;flex-direction:column;flex:1;min-width:0", &left)
                    + &portrait(card.as_deref(), 220.0, caption.as_deref())),
            );
            let foot = hero_line.map_or_else(
                || "Matchmade games, all time.".to_owned(),
                |line| format!("{line}. Matchmade games, all time."),
            );
            let body = top_bar(kicker)
                + &spacer()
                + &main
                + &spacer()
                + &div(&format!("display:flex;font-size:26px;font-weight:500;color:{MUTED}"), &esc(&foot));
            drawn(env, frame(back.as_deref(), &body)).await
        })
        .await,
    )
}

/* ---- the match card ------------------------------------------------------- */

/// Each side's name, the colour of its name and of its rule.
const TEAMS: [(&str, &str, &str); 2] =
    [("The Hidden King", "#fbdca0", "#d4860b"), ("The Archmother", "#bdcbff", "#4d75c3")];

fn player_row(p: &Player, icon: Option<&str>, first: bool) -> String {
    let border = if first { "none".to_owned() } else { format!("1px solid {RULE}") };
    let mut row = match icon {
        Some(src) => img(src, 38.0, 38.0, ""),
        None => div(&format!("display:flex;width:38px;height:38px;background:{RULE}"), ""),
    };
    let name = truncate(&p.name.clone().unwrap_or_else(|| format!("Account {}", p.account_id)), 18);
    let mut who = div(
        &format!(
            "display:flex;font-size:28px;font-weight:{};color:{}",
            if p.is_stack { 800 } else { 500 },
            if p.is_stack { TEXT } else { MUTED }
        ),
        &esc(&name),
    );
    if p.is_stack {
        who += &div(
            &format!(
                "display:flex;font-size:18px;font-weight:800;letter-spacing:1px;padding:1px 6px;color:{BG};background:{BRASS}"
            ),
            "STACK",
        );
    }
    if p.mvp_rank == Some(1) {
        who += &div(
            &format!(
                "display:flex;font-size:18px;font-weight:800;letter-spacing:1px;padding:0 5px;color:{GOLD};border:2px solid {GOLD}"
            ),
            "MVP",
        );
    }
    row += &div("display:flex;flex:1;min-width:0;align-items:center;gap:10px", &who);
    row += &div(
        "display:flex;width:130px;justify-content:flex-end;font-size:28px;font-weight:800",
        &esc(&format!("{} / {} / {}", p.kills, p.deaths, p.assists)),
    );
    row += &div(
        &format!("display:flex;width:66px;justify-content:flex-end;font-size:28px;font-weight:800;color:{SOULS}"),
        &esc(&compact(p.net_worth)),
    );
    div(&format!("display:flex;align-items:center;height:44px;gap:12px;border-top:{border}"), &row)
}

/// A match's card. None when the site's API does not say.
pub async fn board(env: &Arc<Env>, id: u64) -> Option<Result<Bytes, Undrawn>> {
    let b: Board = read(env, &format!("/api/deadlock/matches/{id}")).await?;
    let stack: Vec<&Player> = b.players.iter().filter(|p| p.is_stack).collect();
    let won = !stack.is_empty() && stack.iter().all(|p| p.team == b.winning_team);
    let lost = !stack.is_empty() && stack.iter().all(|p| p.team != b.winning_team);
    let richest = |players: &mut Vec<&Player>| players.sort_by(|x, y| y.net_worth.total_cmp(&x.net_worth));
    let title = format!("{} took it", TEAMS.get(b.winning_team as usize).map_or("A side", |t| t.0));
    let line = format!("Match {}. {}, {} long.", b.match_id, mode_label(b.match_mode), clock(b.duration_s));
    let mvp = b.players.iter().find(|p| p.mvp_rank == Some(1)).or_else(|| {
        let mut all: Vec<&Player> = b.players.iter().collect();
        richest(&mut all);
        all.first().copied()
    });
    let hero_id = mvp.map(|p| p.hero_id);
    // Each side: its kills, its souls and its six richest.
    let teams: Vec<(f64, f64, Vec<&Player>)> = (0..2)
        .map(|team| {
            let mut players: Vec<&Player> = b.players.iter().filter(|p| p.team == team).collect();
            richest(&mut players);
            let kills = players.iter().map(|p| p.kills).sum();
            let souls = players.iter().map(|p| p.net_worth).sum();
            players.truncate(6);
            (kills, souls, players)
        })
        .collect();
    let said: Vec<String> = teams
        .iter()
        .flat_map(|(kills, souls, players)| {
            [format!("{kills}|{souls}")].into_iter().chain(players.iter().map(|p| {
                format!(
                    "{}:{}:{}/{}/{}:{}:{}:{:?}",
                    p.hero_id,
                    p.name.as_deref().unwrap_or(""),
                    p.kills,
                    p.deaths,
                    p.assists,
                    p.net_worth,
                    p.is_stack,
                    p.mvp_rank
                )
            }))
        })
        .collect();
    let key = format!("deadlock:match|{}|{title}|{line}|{won}{lost}|{}|{hero_id:?}", b.match_id, said.join("|"));
    Some(
        env.kept(key, KEEP, async {
            let back = collage(env, hero_slug(hero_id)).await;
            let mut columns = String::new();
            for (i, (kills, souls, players)) in teams.iter().enumerate() {
                let (name, ink, edge) = TEAMS[i];
                let victory = i as u32 == b.winning_team;
                let mut left =
                    div(&format!("display:flex;font-size:34px;font-weight:800;color:{ink}"), name);
                left += &div(
                    &format!(
                        "display:flex;font-size:24px;font-weight:800;letter-spacing:2px;color:{}",
                        if victory { WIN } else { LOSS }
                    ),
                    if victory { "VICTORY" } else { "DEFEAT" },
                );
                let head = div("display:flex;align-items:baseline;gap:14px", &left)
                    + &div(
                        &format!("display:flex;font-size:24px;font-weight:500;color:{MUTED}"),
                        &esc(&format!("{} kills, {} souls", en(*kills, 0), compact(*souls))),
                    );
                let mut column = div(
                    "display:flex;align-items:baseline;justify-content:space-between;margin-bottom:6px",
                    &head,
                );
                for (j, p) in players.iter().enumerate() {
                    let face = icon(env, hero_slug(Some(p.hero_id))).await;
                    column += &player_row(p, face.as_deref(), j == 0);
                }
                columns += &div(
                    &format!(
                        "display:flex;flex-direction:column;flex:1;padding:14px 20px 10px;background:rgba(19,28,25,0.88);border-top:4px solid {edge}"
                    ),
                    &column,
                );
            }
            let mut under = span("display:flex", &line);
            if won || lost {
                under += &span(
                    &format!("display:flex;font-weight:800;color:{}", if won { WIN } else { LOSS }),
                    if won { "The stack took this one." } else { "The stack fell in this one." },
                );
            }
            let head = div(
                "display:flex;flex-direction:column;margin-top:20px",
                &(div("display:flex;font-size:76px;font-weight:800;line-height:1", &esc(&title))
                    + &div(
                        &format!("display:flex;gap:10px;margin-top:8px;font-size:30px;font-weight:500;color:{MUTED}"),
                        &under,
                    )),
            );
            let body = top_bar("After-action report") + &head + &spacer() + &div("display:flex;gap:20px", &columns);
            drawn(env, frame(back.as_deref(), &body)).await
        })
        .await,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn figures_are_written_as_the_page_writes_them() {
        assert_eq!(en(1234.5, 0), "1,235");
        assert_eq!(en(2.675, 2), "2.68");
        assert_eq!(en(0.0, 2), "0.00");
        assert_eq!(pct(0.5714285, 1), "57.1%");
        assert_eq!(pct(1.0, 0), "100%");
        assert_eq!(compact(45_678.0), "45.7K");
        assert_eq!(compact(999_960.0), "1M");
        assert_eq!(compact(812.0), "812");
        assert_eq!(clock(1865.0), "31:05");
    }
}
