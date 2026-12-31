//! `bot-worker-config.ts`, `bot-stats.ts`, `bot-queue-plan.ts`, `bot-look.ts` and `reaction-model.ts`: the knobs and
//! the sums, with no I/O.

use site_api::js::{self, At};
use site_api::llm;

use super::persona::TABLES;
use super::rng::Rng;

pub const MINUTE: i64 = 60_000;
pub const HOUR: i64 = 60 * MINUTE;
pub const DAY: i64 = 24 * HOUR;

/// The admin's knobs (`bot_worker_settings`).
#[derive(Clone, Copy)]
pub struct Settings {
    pub target: i64,
    pub batch: i64,
    pub interval_min: i64,
    pub multiplier: f64,
    pub max_posts: i64,
}

impl Settings {
    /// `clampSettings`.
    pub fn clamped(self) -> Settings {
        let multiplier = if self.multiplier.is_nan() { 0.0 } else { self.multiplier };
        Settings {
            target: self.target.clamp(0, 1000),
            batch: self.batch.clamp(1, 50),
            interval_min: self.interval_min.clamp(5, 1440),
            multiplier: multiplier.clamp(0.0, 10.0),
            max_posts: self.max_posts.clamp(1, 60),
        }
    }
}

pub const REPLY_LOOKBACK: i64 = 12 * HOUR;
pub const PROACTIVE_LOOKBACK: i64 = 6 * HOUR;

pub struct Config {
    pub defaults: Settings,
    pub post_tick: i64,
    pub reply_tick: i64,
    pub concurrency: usize,
    pub image_prob: f64,
    pub max_replies: f64,
    pub max_depth: i64,
    pub human_prob: f64,
    pub bot_prob: f64,
    pub proactive_prob: f64,
    pub dm_lookback: i64,
    pub max_dm_replies: i64,
    pub dm_prob: f64,
    pub model: String,
    pub reactions: bool,
    pub refresh: bool,
    pub avatar_days: f64,
    pub banner_days: f64,
    pub bio_days: f64,
    pub name_days: f64,
    pub refresh_images: i64,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn int(name: &str, fallback: i64) -> i64 {
    let Some(value) = var(name) else { return fallback };
    let text = js::trim(&value);
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return fallback;
    }
    text.parse().unwrap_or(fallback)
}

fn float(name: &str, fallback: f64) -> f64 {
    var(name).map(|value| js::number(&value)).filter(|n| n.is_finite()).unwrap_or(fallback)
}

fn switch(name: &str) -> bool {
    !std::env::var(name).is_ok_and(|v| ["false", "0", "off", "no"].contains(&js::trim(&v).to_lowercase().as_str()))
}

fn millis(name: &str, fallback: i64) -> i64 {
    let n = int(name, 0);
    if n > 0 { n } else { fallback }
}

fn prob(p: f64) -> f64 {
    if p.is_nan() { 0.0 } else { p.clamp(0.0, 1.0) }
}

impl Config {
    /// `loadBotConfig`.
    pub fn load() -> Config {
        let post_tick = millis("BOT_POST_TICK_MS", 5 * MINUTE);
        let defaults = Settings {
            target: int("BOT_TARGET_COUNT", 20),
            batch: int("BOT_CREATE_BATCH", 6),
            interval_min: (millis("BOT_USER_CHECK_MS", 120 * MINUTE) as f64 / MINUTE as f64).round() as i64,
            multiplier: float("BOT_POST_RATE_MULTIPLIER", 1.0),
            max_posts: int("BOT_MAX_POSTS_PER_TICK", 5),
        };
        Config {
            defaults: defaults.clamped(),
            post_tick,
            reply_tick: millis("BOT_REPLY_TICK_MS", post_tick),
            concurrency: int("BOT_GEN_CONCURRENCY", 4).clamp(1, 16) as usize,
            image_prob: prob(float("BOT_IMAGE_PROBABILITY", 0.05)),
            max_replies: int("BOT_MAX_REPLIES_PER_TICK", 4) as f64,
            max_depth: int("BOT_MAX_REPLY_DEPTH", 6),
            human_prob: prob(float("BOT_REACTIVE_HUMAN_PROB", 0.9)),
            bot_prob: prob(float("BOT_TO_BOT_REPLY_PROB", 0.3)),
            proactive_prob: prob(float("BOT_PROACTIVE_PROB", 0.4)),
            dm_lookback: millis("BOT_DM_LOOKBACK_MS", DAY),
            max_dm_replies: int("BOT_MAX_DM_REPLIES_PER_TICK", 4),
            dm_prob: prob(float("BOT_REACTIVE_DM_PROB", 1.0)),
            model: llm::flash_model(),
            reactions: switch("BOT_REACTIONS_ENABLED"),
            refresh: switch("BOT_PROFILE_REFRESH"),
            avatar_days: float("BOT_AVATAR_CHANGE_DAYS", 60.0),
            banner_days: float("BOT_BANNER_CHANGE_DAYS", 90.0),
            bio_days: float("BOT_BIO_CHANGE_DAYS", 45.0),
            name_days: float("BOT_NAME_CHANGE_DAYS", 180.0),
            refresh_images: int("BOT_REFRESH_MAX_IMAGES_PER_TICK", 3).clamp(0, 20),
        }
    }
}

/// `isDeepseekPeak`: 01:00 to 04:00 and 06:00 to 10:00 UTC, Monday to Friday.
pub fn is_peak(at: At) -> bool {
    // 1 January 1970 was a Thursday; 0 is Sunday.
    let day = (at.0.div_euclid(DAY) + 4).rem_euclid(7);
    let hour = at.0.rem_euclid(DAY) / HOUR;
    day != 0 && day != 6 && ((1..4).contains(&hour) || (6..10).contains(&hour))
}

/// `habitPostsPerDay`.
pub fn posts_per_day(persona: &str) -> f64 {
    let activity = persona.split('\n').find(|line| line.starts_with("ACTIVITY:")).unwrap_or(persona).to_lowercase();
    let has = |words: [&str; 2]| words.iter().any(|w| activity.contains(w));
    if has(["very online", "frequently"]) {
        9.0
    } else if has(["rare poster", "only chimes in"]) {
        2.0
    } else if has(["flurry", "goes quiet"]) {
        6.0
    } else {
        5.0
    }
}

pub fn should_post(persona: &str, last: Option<At>, multiplier: f64, tick: i64, now: At, draw: f64) -> bool {
    let per_day = posts_per_day(persona) * multiplier;
    if per_day <= 0.0 {
        return false;
    }
    if let Some(last) = last
        && ((now.0 - last.0) as f64) < DAY as f64 / (per_day * 2.0 + 1.0)
    {
        return false;
    }
    draw < per_day / (DAY as f64 / tick as f64)
}

/// `scaledCount`.
pub fn scaled(expected: f64, draw: f64) -> usize {
    if expected <= 0.0 {
        return 0;
    }
    let whole = expected.floor();
    whole as usize + usize::from(draw < expected - whole)
}

/// The tick the cron of an interval really runs at.
pub fn effective_tick(ms: i64) -> i64 {
    let minutes = ((ms as f64 / MINUTE as f64).round() as i64).max(1);
    if minutes < 60 { minutes * MINUTE } else { ((minutes as f64 / 60.0).round() as i64).min(24) * HOUR }
}

/// The worker's `sanitizeHandle`: what the model suggests, made to fit the rule of handles.
pub fn sanitize_handle(raw: &str) -> String {
    let mut out: String = raw.to_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    if !out.starts_with(|c: char| c.is_ascii_lowercase()) {
        out.insert(0, 'u');
    }
    out.truncate(16);
    if out.len() < 4 {
        out.push_str("user");
    }
    if TABLES.reserved.contains(&out) {
        out.push_str("bot");
    }
    out
}

/// Queued posts to keep for a bot that posts `per_day` times a day.
pub fn buffer_target(per_day: f64) -> i64 {
    if per_day > 0.0 { ((per_day * 0.7) / 24.0 * 5.0).ceil() as i64 + 1 } else { 0 }
}

/// Mean comments written ahead for each queued post.
pub fn comment_mean(proactive: f64, multiplier: f64, reply_tick: i64, posts_per_hour: f64) -> f64 {
    if posts_per_hour <= 0.0 || reply_tick <= 0 {
        return 0.0;
    }
    let seeds = proactive * multiplier * (HOUR as f64 / reply_tick as f64);
    (seeds / posts_per_hour).clamp(0.0, 3.0)
}

pub fn comment_delay(draw: f64) -> i32 {
    ((5.0 + draw * 175.0) * MINUTE as f64).round() as i32
}

pub fn reply_delay(draw: f64) -> i32 {
    ((2.0 + draw * 58.0) * MINUTE as f64).round() as i32
}

// ─── looks ──────────────────────────────────────────────────────────────────

pub const REFRESH_MIN_AGE: i64 = 14 * DAY;

#[derive(PartialEq)]
pub enum AvatarKind {
    Photo,
    Cartoon,
    Initials,
}

pub fn avatar_kind(r: f64) -> AvatarKind {
    if r < 0.72 {
        AvatarKind::Photo
    } else if r < 0.72 + 0.16 {
        AvatarKind::Cartoon
    } else {
        AvatarKind::Initials
    }
}

pub fn wants_banner(r: f64) -> bool {
    r < 0.65
}

const BACKGROUNDS: [&str; 10] =
    ["b6e3f4", "c0aede", "d1d4f9", "ffd5dc", "ffdfbf", "c1f0c1", "f4e1c1", "e0e0e0", "2f3e46", "1d3557"];

/// `items[min(len - 1, floor(r * len))]`.
pub fn pick<T>(items: &[T], r: f64) -> &T {
    &items[((r * items.len() as f64).floor() as usize).min(items.len() - 1)]
}

fn dicebear(style: &str, seed: &str, r: f64) -> String {
    format!(
        "https://api.dicebear.com/9.x/{style}/svg?seed={}&backgroundColor={}",
        js::encode_component(seed),
        pick(&BACKGROUNDS, r)
    )
}

pub fn cartoon_url(seed: &str, style: f64, background: f64) -> String {
    dicebear(pick(&TABLES.avatar_styles, style), seed, background)
}

pub fn initials_url(name: &str, background: f64) -> String {
    dicebear("initials", name, background)
}

/// Still wearing the placeholder every bot used to be made with.
pub fn needs_first_update(image: Option<&str>) -> bool {
    image.is_none_or(|url| {
        url.is_empty() || (url.starts_with("https://api.dicebear.com/") && !url.contains("backgroundColor="))
    })
}

/// The chance in one hourly run of a field that changes every `days` on average, and the draws of `refreshPlan`.
pub fn drifts(days: f64, rng: &Rng) -> bool {
    let chance = if days.is_finite() && days > 0.0 { (1.0 / (days * 24.0)).min(1.0) } else { 0.0 };
    rng.next() < chance
}

// ─── reactions ──────────────────────────────────────────────────────────────

pub const ANNOUNCEMENT_WINDOW_H: f64 = 72.0;
pub const HEADLINE_MAX_AGE_H: f64 = 36.0;
pub const MAX_THREAD_COMMENTS: usize = 40;
pub const MAX_COMMENTS_PER_BOT: usize = 2;
pub const THREAD_REPLY_PROB: f64 = 0.45;
pub const REACTION_LINK_PROB: f64 = 0.5;

pub fn age_hours(now: At, then: At) -> f64 {
    (now.0 - then.0).max(0) as f64 / HOUR as f64
}

/// `postKindPmf`: the shares of the announcement and of the news.
pub fn kinds(announcement_age: Option<f64>, headlines: usize) -> (f64, f64) {
    let announcement = match announcement_age {
        Some(age) if (0.0..=ANNOUNCEMENT_WINDOW_H).contains(&age) => 0.5 * (-age / 18.0).exp(),
        _ => 0.0,
    };
    (announcement, if headlines > 0 { 0.3 * (1.0 - announcement) } else { 0.0 })
}

pub fn headline_weight(age: f64, reactions: f64) -> f64 {
    if !age.is_finite() || !(0.0..=HEADLINE_MAX_AGE_H).contains(&age) {
        return 0.0;
    }
    (-age / 10.0).exp() / (1.0 + reactions.max(0.0)).powf(1.5)
}

/// The index of one item in proportion to its weight.
pub fn pick_weighted(weights: &[f64], u: f64) -> Option<usize> {
    let at = |w: f64| if w.is_finite() && w > 0.0 { w } else { 0.0 };
    let total: f64 = weights.iter().map(|&w| at(w)).sum();
    if total <= 0.0 {
        return None;
    }
    let mut cursor = u * total;
    let mut last = None;
    for (i, &w) in weights.iter().enumerate() {
        let w = at(w);
        if w <= 0.0 {
            continue;
        }
        last = Some(i);
        if cursor < w {
            return last;
        }
        cursor -= w;
    }
    last
}

/// Expected bot comments under the announcement in one tick.
pub fn comments_per_tick(age: f64, tick: i64) -> f64 {
    if !age.is_finite() || !(0.0..=ANNOUNCEMENT_WINDOW_H).contains(&age) {
        return 0.0;
    }
    (0.4 + 7.0 * (-age / 6.0).exp()) * (tick.max(0) as f64 / HOUR as f64)
}

/// A Poisson draw, never above 20.
pub fn poisson(lambda: f64, rng: &Rng) -> usize {
    if !lambda.is_finite() || lambda <= 0.0 {
        return 0;
    }
    let limit = (-lambda.min(30.0)).exp();
    let (mut k, mut p) = (0usize, 1.0);
    loop {
        k += 1;
        p *= rng.next();
        if !(p > limit && k <= 20) {
            return (k - 1).min(20);
        }
    }
}
