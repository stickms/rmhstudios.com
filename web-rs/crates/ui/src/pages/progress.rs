//! /progress and its six tabs (`components/journey/`, `components/today/`, `AchievementsColumn.tsx`), and
//! /progress/compare: the logbook. One number stands large on each tab, and what made it is drawn under it.

use std::collections::BTreeMap;

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::ledger::{FIELD, button, number, sign_in, tabs};
use super::wallet::{now_ms, wheel_view};
use super::{Answers, Drawn, Head, Said, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::{EmptyState, Variant};
use crate::viewer::Viewer;

const TABS: [&str; 6] = ["progress", "streaks", "achievements", "today", "week", "year"];
const FREEZE_COST: i64 = 150;
const MAX_FREEZES: i64 = 3;
const DAY_MS: i64 = 86_400_000;
const KINDS: [&str; 6] = ["checkIns", "posts", "likes", "comments", "followers", "achievements"];
const CATEGORIES: [(&str, &str); 5] =
    [("social", "Social"), ("games", "Games"), ("creator", "Creator"), ("economy", "Economy"), ("special", "Special")];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    level: Level,
    #[serde(default)]
    coins: i64,
    quests: Vec<Quest>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Level {
    level: i64,
    xp: i64,
    xp_into_level: i64,
    xp_for_next_level: i64,
    progress: f64,
}

#[derive(Deserialize)]
struct Quest {
    id: String,
    period: String,
    name: String,
    #[serde(default)]
    description: String,
    target: i64,
    xp: i64,
    coins: i64,
    progress: i64,
    completed: bool,
    claimed: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pass {
    season: Season,
    tiers: Vec<Tier>,
    season_xp: i64,
    current_tier: i64,
    premium: bool,
    claimed_free: Vec<i64>,
    claimed_paid: Vec<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Season {
    name: String,
    ends_at: String,
    premium_price: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tier {
    tier: i64,
    xp_required: i64,
    free: Option<Reward>,
    premium: Option<Reward>,
}

#[derive(Deserialize)]
struct Reward {
    #[serde(rename = "type")]
    kind: String,
    amount: Option<i64>,
    #[serde(default)]
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Streak {
    current: i64,
    #[serde(default)]
    longest: i64,
    #[serde(default)]
    total_check_ins: i64,
    checked_in_today: bool,
    freeze_tokens: i64,
    days: Vec<Checked>,
    next_reward: i64,
}

#[derive(Deserialize)]
struct Checked {
    day: String,
    coins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wheel {
    segments: Vec<i64>,
    weights: Vec<i64>,
    signed_in: bool,
    can_spin: bool,
    today: Option<Spun>,
}

#[derive(Deserialize)]
struct Spun {
    reward: i64,
    segment: usize,
}

#[derive(Deserialize)]
struct Today {
    puzzles: Vec<Puzzle>,
}

#[derive(Deserialize)]
struct Puzzle {
    mode: String,
    done: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Digest {
    top_posts: Vec<Linked>,
    new_builds: Vec<Linked>,
    new_library: Vec<Linked>,
    news: Vec<Linked>,
    trending_tags: Vec<Linked>,
}

#[derive(Deserialize)]
struct Linked {
    title: String,
    href: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Week {
    range_start: String,
    marks: BTreeMap<String, Vec<(i64, i64)>>,
    before: BTreeMap<String, i64>,
    top_post: Option<TopPost>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Year {
    year: i32,
    marks: BTreeMap<String, Vec<(i64, i64)>>,
    longest_streak: i64,
    coins_earned: i64,
    top_post: Option<TopPost>,
    play: Option<Play>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TopPost {
    id: String,
    content: String,
    like_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Play {
    seconds: i64,
    top: Vec<Game>,
    card_drops: i64,
    badges: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Game {
    game_id: String,
    title: String,
    seconds: i64,
}

#[derive(Deserialize)]
struct Album {
    stats: Stats,
    achievements: Vec<Achievement>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    unlocked: i64,
    total: i64,
    coins_earned: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Achievement {
    id: String,
    name: String,
    description: String,
    icon: String,
    category: String,
    target: i64,
    coin_reward: i64,
    secret: bool,
    unlocked: bool,
    unlocked_at: Option<String>,
    progress: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Tracked {
    tracked: Vec<String>,
    rarity: BTreeMap<String, f64>,
    max: usize,
}

fn tab(address: &Address) -> &'static str {
    let asked = address.query("tab");
    TABS.into_iter().find(|tab| Some(*tab) == asked).unwrap_or("progress")
}

fn viewer() -> Viewer {
    use_context::<StoredValue<Viewer>>().map(|v| v.get_value()).unwrap_or_default()
}

fn owned(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| (*p).to_owned()).collect()
}

/// Today is everybody's: the last day's digest and the wheel's prizes.
pub(super) fn asks(address: &Address) -> Vec<String> {
    match tab(address) {
        "today" => owned(&["/api/discovery/today", "/api/wheel"]),
        _ => Vec::new(),
    }
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    owned(match tab(address) {
        "streaks" => &["/api/streak"][..],
        "achievements" => &["/api/achievements/mine", "/api/achievements/tracked"],
        "today" => &["/api/streak", "/api/today", "/api/progress"],
        "week" => &["/api/recap"],
        "year" => &["/api/wrapped"],
        _ => &["/api/progress", "/api/battlepass"],
    })
}

/// The open tab's own query, so a part is read for the same view.
fn part_path(address: &Address) -> String {
    let mut path = ["/api/rs/progress?tab=", tab(address)].concat();
    for name in ["state", "category", "sort"] {
        if let Some(value) = address.query(name)
            && value.chars().all(|c| c.is_ascii_alphabetic())
        {
            path.extend(["&", name, "=", value]);
        }
    }
    path
}

fn nothing(words: &'static str) -> AnyView {
    view! { <EmptyState description=words/> }.into_any()
}

fn body(address: &Address, answers: &Answers) -> Option<AnyView> {
    let at = tab(address);
    let member = viewer().user.is_some();
    Some(match at {
        "today" => today(answers, member),
        "streaks" => streaks(answers.found(0)?),
        "achievements" => achievements(address, answers.found(0)?, answers.found(1).unwrap_or_default()),
        "week" => week(answers.found(0)?),
        "year" => year(answers.found(0)?),
        _ => level(answers.found(0)?, answers.found(1)),
    })
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("feed");
    let site = use_t("site");
    let at = tab(address);
    let names = vec![
        ("progress", t.s("journey-tab-progress", "Progress")),
        ("streaks", t.s("journey-tab-streaks", "Streaks")),
        ("achievements", t.s("journey-tab-achievements", "Achievements")),
        ("today", site.s("progress-tab-today", "Today")),
        ("week", site.s("progress-tab-week", "Week")),
        ("year", site.s("progress-tab-year", "Year")),
    ];
    let inner = if viewer().user.is_some() || at == "today" {
        view! { <div data-ledger data-part=part_path(address)>{body(address, answers)?}</div> }.into_any()
    } else {
        let words = match at {
            "achievements" => site.s("sign-in-to-track-achievements", "Sign in to track achievements"),
            "year" => site.s("sign-in-to-see-wrapped", "Sign in to see your Wrapped"),
            _ => site.s("sign-in-to-track-progress", "Sign in to track your progress"),
        };
        sign_in(words, &["/progress?tab=", at].concat()).into_any()
    };
    drawn(view! {
        <span hidden data-shell-margin="off" data-shell-wide></span>
        <div data-slot="site-main-column" class="lg-page log-page w-full min-w-0 pb-dock">
            <h1 class="lg-title">{t.s("progress-heading", "Progress")}</h1>
            {tabs(t.s("journey-sections-label", "Journey sections"), "/progress", at, names)}
            {inner}
        </div>
    })
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(body(address, answers)?)
}

fn big(figure: String, words: String) -> impl IntoView {
    let n = format!("--n:{}", figure.chars().count().max(2));
    view! { <p class="log-big"><bdi style=n>{figure}</bdi><span>{words}</span></p> }
}

fn counted(t: crate::i18n::T, key: &str, one: &'static str, other: &'static str, n: i64) -> String {
    t.count(key, one, other, n as usize).replace("{{formatted}}", &number(n)).replace("{{count}}", &number(n))
}

/// Where each quest is done.
fn place(id: &str) -> Option<&'static str> {
    match id {
        "d.post" | "d.like" | "d.comment" | "w.posts" | "w.likes" => Some("/"),
        "d.game" | "w.games" => Some("/games"),
        "d.study" => Some("/study"),
        "d.checkin" => Some("/progress?tab=today"),
        _ => None,
    }
}

fn quests(list: Vec<Quest>, xp: bool) -> impl IntoView {
    let t = use_t("f-discovery");
    let rows = list
        .into_iter()
        .map(|q| {
            let name = match place(&q.id).filter(|_| !q.completed) {
                Some(to) => view! { <a href=localized(to)>{q.name}</a> }.into_any(),
                None => view! { <span>{q.name}</span> }.into_any(),
            };
            let end = if q.claimed {
                view! { <span class="lg-tag">"✓ "{t.s("today-quest-claimed", "Claimed")}</span> }.into_any()
            } else if q.completed {
                view! {
                    <button type="button" data-slot="button" class=button(Variant::Primary) data-method="POST"
                        data-send=["/api/quests/", &q.id, "/claim"].concat()
                        data-fail=t.s("quest-claim-failed", "That claim did not reach us. Try again.") data-reread>
                        {counted(t, "today-quest-claim", "Claim {{formatted}} coin", "Claim {{formatted}} coins", q.coins)}
                    </button>
                }
                .into_any()
            } else {
                view! { <span><bdi>{format!("{} / {}", number(q.progress), number(q.target))}</bdi></span> }.into_any()
            };
            let percent = (q.progress * 100 / q.target.max(1)).min(100);
            view! {
                <li class="log-quest" style=format!("--p:{percent}")>
                    <div>{name}<small>{q.description}{xp.then(|| format!(" +{} XP", q.xp))}</small></div>
                    {end}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="log-quests">{rows}</ul> }
}

fn level(data: Progress, pass: Option<Pass>) -> AnyView {
    let t = use_t("f-discovery");
    let l = data.level;
    let left = l.xp_for_next_level - l.xp_into_level;
    let (daily, weekly): (Vec<_>, Vec<_>) = data.quests.into_iter().partition(|q| q.period == "daily");
    let group = |title: &'static str, list: Vec<Quest>| {
        (!list.is_empty()).then(|| view! { <section><h2>{title}</h2>{quests(list, true)}</section> })
    };
    view! {
        <section class="log-level">
            {big(number(l.level), t.s("level-word", "Level").to_owned())}
            <div class="lg-bar" role="progressbar" aria-valuemin="0" aria-valuemax="100" aria-valuenow=(l.progress * 100.0) as i64
                aria-label=t.s("level-word", "Level") style=format!("--p:{}", l.progress * 100.0)></div>
            <p>{t.with("level-left", "{{xp}} XP to level {{next}}", &[("xp", &number(left)), ("next", &number(l.level + 1))]).into_owned()}</p>
            <p class="lg-muted">
                {t.with("level-total", "{{total}} XP in all", &[("total", &number(l.xp))]).into_owned()}
                " · "
                {counted(t, "level-coins", "{{formatted}} coin", "{{formatted}} coins", data.coins)}
            </p>
        </section>
        {pass.map(tickets)}
        <div class="log-two">
            {group(t.s("quests-daily", "Quests for today"), daily)}
            {group(t.s("quests-weekly", "Quests for the week"), weekly)}
        </div>
    }
    .into_any()
}

/// The season's pass: a ticket a tier, the free half over the paid one.
fn tickets(pass: Pass) -> AnyView {
    let t = use_t("f-discovery");
    let claim_fail = t.s("pass-claim-failed", "That ticket was not punched. Try again.");
    let next = pass.tiers.get(pass.current_tier.max(0) as usize);
    let days = Moment::read(&pass.season.ends_at).map_or(0, |at| ((at.ms() - now_ms()).max(0) + DAY_MS - 1) / DAY_MS);
    let last = pass.tiers.last().map_or(0, |tier| tier.xp_required);
    let mut said = Vec::new();
    if let Some(next) = next {
        said.push(
            t.with(
                "pass-next",
                "{{xp}} XP to ticket {{tier}}",
                &[("xp", &number(next.xp_required - pass.season_xp)), ("tier", &number(next.tier))],
            )
            .into_owned(),
        );
    }
    said.push(counted(t, "pass-days", "{{formatted}} day left", "{{formatted}} days left", days));
    let daily = if days > 0 { ((last - pass.season_xp).max(0) + days - 1) / days } else { 0 };
    if daily > 0 {
        said.push(t.with("pass-pace", "{{xp}} XP a day reaches the end", &[("xp", &number(daily))]).into_owned());
    }
    let mut ready = Vec::new();
    let rows = pass
        .tiers
        .iter()
        .map(|tier| {
            let halves = [("free", &tier.free, &pass.claimed_free), ("paid", &tier.premium, &pass.claimed_paid)]
                .into_iter()
                .map(|(track, reward, claimed)| {
                    let Some(reward) = reward else { return view! { <span class="log-half">"–"</span> }.into_any() };
                    let words = match (reward.kind.as_str(), reward.amount) {
                        ("coins", Some(n)) => counted(t, "level-coins", "{{formatted}} coin", "{{formatted}} coins", n),
                        ("xp", Some(n)) => format!("{} XP", number(n)),
                        _ => reward.label.clone(),
                    };
                    let taken = claimed.contains(&tier.tier);
                    let reached = tier.tier <= pass.current_tier;
                    let locked = track == "paid" && !pass.premium;
                    if reached && !locked && !taken {
                        let body = json!({"tier": tier.tier, "track": track}).to_string();
                        ready.push(body.clone());
                        view! {
                            <button type="button" class="log-half log-ready" data-send="/api/battlepass/claim" data-method="POST" data-body=body
                                data-fail=claim_fail data-reread>{words}</button>
                        }
                        .into_any()
                    } else {
                        let mark = if taken { "✓ " } else if locked { "🔒 " } else { "" };
                        view! { <span class="log-half" data-taken=taken.then_some("")>{mark}{words}</span> }.into_any()
                    }
                })
                .collect_view();
            view! {
                <li class="log-ticket" data-at=(tier.tier == pass.current_tier + 1).then_some("")>
                    <b>{number(tier.tier)}</b>
                    {halves}
                </li>
            }
        })
        .collect_view();
    let all = (ready.len() > 1).then(|| {
        let bodies = ["[", &ready.join(","), "]"].concat();
        view! {
            <button type="button" data-slot="button" class=button(Variant::Primary) data-send="/api/battlepass/claim" data-method="POST" data-bodies=bodies
                data-fail=claim_fail data-reread>
                {counted(t, "pass-claim-all", "Claim {{formatted}}", "Claim all {{formatted}}", ready.len() as i64)}
            </button>
        }
    });
    let premium = (!pass.premium).then(|| {
        view! {
            <div class="lg-row">
                <p>{t.s("pass-premium", "Premium opens the lower half of every ticket, the ones you have passed too.")}</p>
                <button type="button" data-slot="button" class=button(Variant::Default) data-send="/api/battlepass/unlock" data-method="POST"
                    data-fail=t.s("pass-unlock-failed", "Premium was not unlocked. Try again.")>
                    {t.with("pass-unlock", "Unlock for {{coins}}", &[("coins", &number(pass.season.premium_price))]).into_owned()}
                </button>
            </div>
        }
    });
    view! {
        <section class="log-pass">
            <div class="lg-row"><h2 dir="auto">{pass.season.name}</h2>{all}</div>
            <p class="lg-muted">{said.join(" · ")}</p>
            <div class="lg-scroll" tabindex="0" role="region" aria-label=t.s("pass-strip", "Season tickets")><ol>{rows}</ol></div>
            {premium}
        </section>
    }
    .into_any()
}

fn today_ms() -> i64 {
    now_ms().div_euclid(DAY_MS) * DAY_MS
}

/// The run of days and the press that adds one.
fn run_of(streak: &Streak) -> impl IntoView + use<> {
    let t = use_t("f-discovery");
    let check = (!streak.checked_in_today).then(|| {
        view! {
            <p>{t.count("pad-pays", "Day {{day}} pays {{formatted}} coin.", "Day {{day}} pays {{formatted}} coins.", streak.next_reward as usize)
                .replace("{{day}}", &number(streak.current + 1)).replace("{{formatted}}", &number(streak.next_reward))}</p>
            <button type="button" data-slot="button" class=button(Variant::Primary) data-send="/api/streak" data-method="POST"
                data-fail=t.s("streak-check-in-failed", "That did not reach us. Try again.")>{t.s("pad-check-in", "Check in")}</button>
        }
    });
    let kept = streak
        .checked_in_today
        .then(|| view! { <p class="lg-muted">{t.s("pad-next-utc", "The next sheet opens at midnight UTC.")}</p> });
    let words = t.count("pad-in-a-row", "day in a row", "days in a row", streak.current as usize).into_owned();
    view! { <div class="log-run">{big(number(streak.current), words)}{check}{kept}</div> }
}

fn streaks(streak: Streak) -> AnyView {
    let t = use_t("f-discovery");
    let year = today_ms() - 365 * DAY_MS;
    let at = |day: &str| Moment::read(&[day, "T00:00:00Z"].concat());
    let earned: i64 = streak.days.iter().filter(|d| at(&d.day).is_some_and(|m| m.ms() > year)).map(|d| d.coins).sum();
    // A pile is days that follow one another.
    let mut piles: Vec<Vec<(i64, i64)>> = Vec::new();
    for day in &streak.days {
        let Some(ms) = at(&day.day).map(Moment::ms) else { continue };
        match piles.last_mut() {
            Some(pile) if pile.last().is_some_and(|last| ms - last.0 == DAY_MS) => pile.push((ms, day.coins)),
            _ => piles.push(vec![(ms, day.coins)]),
        }
    }
    let tallest = piles.iter().map(Vec::len).max().unwrap_or(1).max(7);
    let columns = piles
        .into_iter()
        .map(|pile| {
            let first = Moment::from_ms(pile[0].0).day(Day::Medium);
            let last = Moment::from_ms(pile[pile.len() - 1].0).day(Day::Medium);
            let coins: i64 = pile.iter().map(|d| d.1).sum();
            let label = format!("{first} – {last}: {}, {}", number(pile.len() as i64), counted(t, "level-coins", "{{formatted}} coin", "{{formatted}} coins", coins));
            let height = format!("--h:{}", pile.len() * 100 / tallest);
            let title = label.clone();
            view! { <li style=height title=title><span>{number(pile.len() as i64)}</span><span class="sr-only">{label}</span></li> }
        })
        .collect_view();
    let facts = [
        (t.s("streak-longest", "Longest run"), streak.longest),
        (t.s("streak-total", "Days in all"), streak.total_check_ins),
        (t.s("streak-earned", "Coins this year"), earned),
    ];
    let held = streak.freeze_tokens;
    view! {
        {run_of(&streak)}
        <ul class="log-piles" aria-label=t.s("streak-piles", "Days checked in") tabindex="0">{columns}</ul>
        <dl class="log-facts">{facts.into_iter().map(|(label, value)| view! { <div><dt>{label}</dt><dd>{number(value)}</dd></div> }).collect_view()}</dl>
        <section class="log-freezes">
            <h2>{counted(t, "freezes-held", "{{formatted}} freeze held", "{{formatted}} freezes held", held)}</h2>
            <p aria-hidden="true" class="log-tokens">{(0..MAX_FREEZES).map(|i| view! { <span>{if i < held { "●" } else { "○" }}</span> }).collect_view()}</p>
            <p class="lg-muted">{t.with("freezes-body", "A freeze covers one missed day, by itself. You can hold {{most}}.", &[("most", &number(MAX_FREEZES))]).into_owned()}</p>
            {(held < MAX_FREEZES).then(|| view! {
                <button type="button" data-slot="button" class=button(Variant::Default) data-send="/api/streak/freeze" data-method="POST"
                    data-fail=t.s("freeze-buy-failed", "The freeze was not bought. Try again.") data-reread>
                    {t.with("freezes-buy", "Buy for {{coins}}", &[("coins", &number(FREEZE_COST))]).into_owned()}
                </button>
            })}
        </section>
    }
    .into_any()
}

fn today(answers: &Answers, member: bool) -> AnyView {
    let t = use_t("f-discovery");
    let digest = answers.found::<Option<Digest>>(0).flatten();
    let wheel = (!viewer().risk_hidden).then(|| answers.found::<Wheel>(1)).flatten().map(|w| {
        let won = w.today.map(|s| (s.reward, s.segment));
        wheel_view(w.segments, w.weights, w.signed_in && w.can_spin, won)
    });
    let mut list = None;
    let pad = if member {
        let run = match answers.found::<Streak>(2) {
            Some(streak) => run_of(&streak).into_any(),
            None => nothing(t.s("streak-load-failed", "Your streak did not load. Reload the page to try again.")),
        };
        let daily: Vec<Quest> = answers
            .found::<Progress>(4)
            .map(|p| {
                p.quests.into_iter().filter(|q| q.period == "daily" && (q.id != "d.checkin" || q.completed)).collect()
            })
            .unwrap_or_default();
        list = answers.found::<Today>(3).map(|today| {
            let names = use_t("c-daily-puzzles");
            let solved = today.puzzles.iter().filter(|p| p.done).count();
            let puzzles = today
                .puzzles
                .into_iter()
                .map(|p| {
                    let name = match p.mode.as_str() {
                        "lights-out" => names.s("mode-title-lights-out", "Lights Out"),
                        "alibi" => names.s("mode-title-alibi", "Alibi"),
                        "spectrum" => names.s("mode-title-spectrum", "Spectrum"),
                        "outcast" => names.s("mode-title-outcast", "Outcast"),
                        "chainlink" => names.s("mode-title-chainlink", "Chainlink"),
                        "impostor" => names.s("mode-title-impostor", "Impostor"),
                        _ => names.s("mode-title-globeset", "GlobeSet"),
                    };
                    let to = localized(&["/daily/", &p.mode].concat());
                    view! { <li data-done=p.done.then_some("")><a href=to>{name}<span>{if p.done { " ✓" } else { "" }}</span></a></li> }
                })
                .collect_view();
            view! {
                <section>
                    <h2>{t.s("today-puzzles-title", "Seven puzzles")}</h2>
                    <p class="lg-muted">{format!("{}/7 · {}", number(solved as i64), t.s("today-solved", "Solved"))}</p>
                    <ul class="log-puzzles">{puzzles}</ul>
                </section>
                {(!daily.is_empty()).then(|| view! { <section><h2>{t.s("today-quests-title", "Quests")}</h2>{quests(daily, false)}</section> })}
            }
        });
        run
    } else {
        sign_in(
            t.s("pad-loose-body", "Each day you keep in a row adds a sheet, and the coins grow with the pile."),
            "/progress?tab=today",
        )
        .into_any()
    };
    view! {
        <div class="log-two">{pad}{wheel}</div>
        <div class="log-two">{list}</div>
        {digest.map(last_day)}
    }
    .into_any()
}

fn linked(items: Vec<Linked>) -> impl IntoView {
    view! { <ul>{items.into_iter().map(|i| view! { <li><a href=localized(&i.href) dir="auto">{i.title}</a></li> }).collect_view()}</ul> }
}

fn last_day(d: Digest) -> impl IntoView {
    let t = use_t("f-discovery");
    let empty = d.top_posts.is_empty() && d.new_builds.is_empty() && d.new_library.is_empty() && d.news.is_empty();
    let column = |title: &'static str, items: Vec<Linked>| {
        (!items.is_empty()).then(|| view! { <div><h3>{title}</h3>{linked(items)}</div> })
    };
    view! {
        <section class="log-last">
            <h2>{t.s("last-day-title", "The last 24 hours")}</h2>
            {empty.then(|| view! { <p>{t.s("last-day-empty", "Nothing new in the last day. The page is written again at 05:05 UTC.")}</p> })}
            <div class="log-two">
                {column(t.s("today-posts", "Top posts"), d.top_posts)}
                {column(t.s("today-news", "News"), d.news)}
                {column(t.s("today-builds", "New builds"), d.new_builds)}
                {column(t.s("today-library", "New in the library"), d.new_library)}
            </div>
            <div class="log-tags">{linked(d.trending_tags)}</div>
        </section>
    }
}

fn kind_name(kind: &str) -> &'static str {
    let t = use_t("f-discovery");
    match kind {
        "checkIns" => t.s("mark-check-ins", "Check-ins"),
        "posts" => t.s("mark-posts", "Posts"),
        "likes" => t.s("mark-likes", "Likes"),
        "comments" => t.s("mark-comments", "Comments"),
        "followers" => t.s("mark-followers", "Followers"),
        _ => t.s("mark-achievements", "Achievements"),
    }
}

fn top_post(post: Option<TopPost>) -> Option<impl IntoView> {
    let t = use_t("f-discovery");
    post.filter(|p| p.like_count > 0).map(|p| {
        let words = if p.content.is_empty() { t.s("top-post-media", "A post without words").to_owned() } else { p.content };
        view! {
            <section class="log-top">
                <h2>{t.s("top-post", "Your most liked post")}</h2>
                <a href=localized(&["/u/me/post/", &p.id].concat()) dir="auto">{words}</a>
                <p class="lg-muted">{counted(t, "top-post-likes", "{{formatted}} like", "{{formatted}} likes", p.like_count)}</p>
            </section>
        }
    })
}

fn total(marks: &BTreeMap<String, Vec<(i64, i64)>>, kind: &str) -> i64 {
    marks.get(kind).map_or(0, |m| m.iter().map(|m| m.1).sum())
}

/// Seven days of two-hour slots, a lane a kind.
fn week(week: Week) -> AnyView {
    let t = use_t("f-discovery");
    let start = Moment::read(&week.range_start).map_or(0, Moment::ms);
    let date = |d: i64| Moment::from_ms(start + d * DAY_MS).day(Day::Short);
    let any = KINDS.iter().any(|k| total(&week.marks, k) > 0);
    let head = (0..7).map(|d| view! { <th scope="col" data-day=d>{date(d)}</th> }).collect_view();
    let rows = KINDS
        .into_iter()
        .map(|kind| {
            let marks = week.marks.get(kind);
            let days = (0..7)
                .map(|d| {
                    let slots = (0..12)
                        .map(|s| {
                            let n = marks.map_or(0, |m| m.iter().filter(|m| m.0 == d * 12 + s).map(|m| m.1).sum::<i64>());
                            view! { <i style=format!("--v:{}", n.min(4))></i> }
                        })
                        .collect_view();
                    let n = marks.map_or(0, |m| m.iter().filter(|m| m.0.div_euclid(12) == d).map(|m| m.1).sum::<i64>());
                    view! { <td data-day=d><span class="log-slots" aria-hidden="true">{slots}</span><bdi>{number(n)}</bdi></td> }
                })
                .collect_view();
            let was = week.before.get(kind).copied().unwrap_or(0);
            view! {
                <tr>
                    <th scope="row">{kind_name(kind)}<strong>{number(total(&week.marks, kind))}</strong>
                        <small>{t.with("week-before", "was {{formatted}}", &[("formatted", &number(was))]).into_owned()}</small></th>
                    {days}
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="lg-row">
            <h2>{format!("{} – {}", date(0), date(6))}</h2>
            <button type="button" data-slot="button" class=button(Variant::Primary) data-play data-stop=t.s("week-stop", "Stop") disabled=!any>
                {t.s("week-play", "Play the week")}
            </button>
        </div>
        <div class="lg-scroll"><table class="lg-table log-week"><thead><tr><td></td>{head}</tr></thead><tbody>{rows}</tbody></table></div>
        {(!any).then(|| view! { <p class="lg-muted">{t.s("week-blank", "A blank strip so far. A check-in, a post or a like punches the first hole.")}</p> })}
        {top_post(week.top_post)}
    }
    .into_any()
}

fn month_of(year: i32, day: i64) -> usize {
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let lengths = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut left = day;
    for (month, length) in lengths.into_iter().enumerate() {
        if left < length {
            return month;
        }
        left -= length;
    }
    11
}

fn year(data: Year) -> AnyView {
    let t = use_t("f-discovery");
    let mut months = [0i64; 12];
    for list in data.marks.values() {
        for (day, n) in list {
            months[month_of(data.year, *day)] += n;
        }
    }
    let most = months.into_iter().max().unwrap_or(0);
    let name = |m: usize| {
        let at = Moment::read(&format!("{}-{:02}-01T00:00:00Z", data.year, m + 1));
        at.map_or_else(String::new, |at| at.day(Day::Month).replace(&data.year.to_string(), "").trim().to_owned())
    };
    let top = (most > 0).then(|| months.iter().position(|m| *m == most)).flatten();
    let line = match top {
        Some(m) => t.with("year-top", "{{month}} was your busiest month", &[("month", &name(m))]).into_owned(),
        None => t.s("year-flat", "Nothing has bent the paper yet.").to_owned(),
    };
    let bars = months
        .into_iter()
        .enumerate()
        .map(|(m, n)| {
            view! {
                <li style=format!("--h:{}", n * 100 / most.max(1)) data-lit=(Some(m) == top).then_some("")>
                    <bdi>{number(n)}</bdi><span>{name(m)}</span>
                </li>
            }
        })
        .collect_view();
    let mut facts: Vec<(&'static str, i64)> =
        KINDS.into_iter().map(|k| (kind_name(k), total(&data.marks, k))).collect();
    facts.push((t.s("year-streak", "Days, longest run"), data.longest_streak));
    facts.push((t.s("year-coins", "Coins earned"), data.coins_earned));
    let mut played = None;
    if let Some(play) = data.play {
        facts.push((t.s("year-hours", "Hours played"), (play.seconds + 1800) / 3600));
        if play.card_drops > 0 {
            facts.push((t.s("year-cards", "Cards dropped"), play.card_drops));
        }
        if play.badges > 0 {
            facts.push((t.s("year-badges", "Badges crafted"), play.badges));
        }
        played = (!play.top.is_empty()).then(|| {
            let rows = play
                .top
                .into_iter()
                .map(|g| {
                    let time = if g.seconds < 3600 {
                        format!("{} min", ((g.seconds + 30) / 60).max(1))
                    } else {
                        format!("{:.1} h", g.seconds as f64 / 3600.0)
                    };
                    view! { <li><a href=localized(&["/games/", &g.game_id].concat())>{g.title}</a><bdi>{time}</bdi></li> }
                })
                .collect_view();
            view! { <section><h2>{t.s("year-played", "Most played")}</h2><ol class="log-played">{rows}</ol></section> }
        });
    }
    view! {
        {big(data.year.to_string(), line)}
        <ol class="log-months">{bars}</ol>
        <dl class="log-facts">{facts.into_iter().map(|(label, value)| view! { <div><dt>{label}</dt><dd>{number(value)}</dd></div> }).collect_view()}</dl>
        {played}
        {top_post(data.top_post)}
    }
    .into_any()
}

fn select(
    name: &str,
    label: &'static str,
    chosen: &str,
    to: &str,
    options: Vec<(&'static str, &'static str)>,
) -> impl IntoView + use<> {
    let go = localized(&[to, name, "="].concat());
    view! {
        <select class=FIELD aria-label=label data-go=go>
            {options.into_iter().map(|(value, words)| view! { <option value=value selected={value == chosen}>{words}</option> }).collect_view()}
        </select>
    }
}

/// One of the choices a query names, else the first.
fn chosen<'a>(address: &Address, name: &str, all: &[(&'a str, &'a str)]) -> &'a str {
    let asked = address.query(name);
    all.iter().map(|o| o.0).find(|value| Some(*value) == asked).unwrap_or(all[0].0)
}

/// What a refused Track says.
fn limit_codes(max: usize) -> String {
    let words = use_t("achievement-tracker").count(
        "track-limit",
        "You can track up to {{count}} achievement. Untrack one first.",
        "You can track up to {{count}} achievements. Untrack one first.",
        if max == 0 { 5 } else { max },
    );
    json!({"limit": words}).to_string()
}

fn achievements(address: &Address, album: Album, tracked: Tracked) -> AnyView {
    let t = use_t("achievement-tracker");
    let d = use_t("f-discovery");
    let c = use_t("achievement-compare");
    let states = vec![
        ("all", t.s("state-all", "All achievements")),
        ("locked", t.s("state-locked", "Locked")),
        ("unlocked", t.s("state-unlocked", "Unlocked")),
        ("tracked", t.s("state-tracked", "Tracked")),
    ];
    let sorts = vec![
        ("catalog", t.s("sort-catalog", "Catalog order")),
        ("closest", t.s("sort-closest", "Closest to unlocking")),
        ("rarest", t.s("sort-rarest", "Rarest")),
        ("recent", t.s("sort-recent", "Recently unlocked")),
    ];
    let mut categories = vec![("all", c.s("category-all", "All categories"))];
    categories.extend(CATEGORIES);
    let state = chosen(address, "state", &states);
    let sort = chosen(address, "sort", &sorts);
    let category = chosen(address, "category", &categories);
    let rare = |id: &str| tracked.rarity.get(id).copied().unwrap_or(1.0);
    let done = |a: &Achievement| (a.progress as f64 / a.target.max(1) as f64).clamp(0.0, 1.0);

    // Nearly there: what is tracked, then what is closest.
    let near: Vec<&Achievement> = if state == "all" && category == "all" && sort == "catalog" {
        let mut close: Vec<&Achievement> =
            album.achievements.iter().filter(|a| !a.secret && a.target > 1 && !a.unlocked && a.progress >= 1).collect();
        close.sort_by(|a, b| done(b).total_cmp(&done(a)).then(rare(&a.id).total_cmp(&rare(&b.id))));
        let mut ids: Vec<&str> = tracked.tracked.iter().map(String::as_str).collect();
        ids.extend(close.iter().take(4).map(|a| a.id.as_str()));
        let mut seen = Vec::new();
        ids.retain(|id| {
            let new = !seen.contains(id);
            seen.push(*id);
            new
        });
        ids.into_iter()
            .filter_map(|id| album.achievements.iter().find(|a| a.id == id && !a.unlocked))
            .take(tracked.tracked.len().max(4))
            .collect()
    } else {
        Vec::new()
    };
    let mut shown: Vec<&Achievement> = album
        .achievements
        .iter()
        .filter(|a| category == "all" || a.category == category)
        .filter(|a| match state {
            "locked" => !a.unlocked,
            "unlocked" => a.unlocked,
            "tracked" => tracked.tracked.contains(&a.id),
            _ => true,
        })
        .collect();
    match sort {
        "closest" => shown.sort_by(|a, b| {
            let left = |a: &Achievement| if a.unlocked { 2.0 } else { 1.0 - done(a) };
            left(a).total_cmp(&left(b))
        }),
        "rarest" => shown.sort_by(|a, b| rare(&a.id).total_cmp(&rare(&b.id))),
        "recent" => {
            shown.sort_by_key(|a| std::cmp::Reverse(a.unlocked_at.as_deref().and_then(Moment::read).map(Moment::ms)))
        }
        _ => {}
    }
    let codes = limit_codes(tracked.max);
    let stamp = |a: &Achievement| {
        let held = tracked.tracked.contains(&a.id);
        let id = ["/api/achievements/tracked/", &a.id].concat();
        let when = a.unlocked_at.as_deref().and_then(Moment::read).map(|at| at.day(Day::Medium));
        let how = match when {
            Some(day) => day,
            None if a.target > 1 => format!("{} / {}", number(a.progress), number(a.target)),
            None => String::new(),
        };
        let toggle = (!a.unlocked).then(|| {
            view! {
                <button type="button" data-slot="button" class=button(Variant::Default) data-send=id data-method=if held { "DELETE" } else { "PUT" }
                    aria-pressed=if held { "true" } else { "false" }
                    aria-label=t.with("track-named", "Track {{name}}", &[("name", &a.name)]).into_owned()
                    data-codes=codes.clone() data-fail=t.s("track-failed", "Could not update your tracked achievements.")>
                    {if held { t.s("untrack", "Untrack") } else { t.s("track", "Track") }}
                </button>
            }
        });
        let holders = tracked.rarity.get(&a.id).map(|p| {
            d.with("stamp-holders", "{{share}} of members have it", &[("share", &format!("{:.1}%", p * 100.0))])
                .into_owned()
        });
        view! {
            <li class="log-stamp" data-got=a.unlocked.then_some("") style=format!("--p:{}", (done(a) * 100.0) as i64)>
                <details>
                    <summary><span aria-hidden="true">{a.icon.clone()}</span><b dir="auto">{a.name.clone()}</b><small><bdi>{how}</bdi>{held.then_some(" 📌")}</small></summary>
                    <p dir="auto">{a.description.clone()}</p>
                    <p class="lg-muted">{counted(d, "level-coins", "{{formatted}} coin", "{{formatted}} coins", a.coin_reward)}{holders.map(|h| format!(" · {h}"))}</p>
                    {toggle}
                </details>
            </li>
        }
    };
    let page =
        |list: &[&Achievement]| view! { <ul class="log-stamps">{list.iter().map(|a| stamp(a)).collect_view()}</ul> };
    let groups = if sort == "catalog" {
        CATEGORIES
            .into_iter()
            .filter_map(|(id, label)| {
                let list: Vec<&Achievement> = shown.iter().copied().filter(|a| a.category == id).collect();
                (!list.is_empty()).then(|| {
                    let got = list.iter().filter(|a| a.unlocked).count() as i64;
                    let count = d
                        .with(
                            "album-count",
                            "{{done}} of {{all}}",
                            &[("done", &number(got)), ("all", &number(list.len() as i64))],
                        )
                        .into_owned();
                    view! { <section><h2>{label}<small>{count}</small></h2>{page(&list)}</section> }
                })
            })
            .collect_view()
            .into_any()
    } else {
        page(&shown).into_any()
    };
    let of = d.with("album-of", "of {{total}} unlocked", &[("total", &number(album.stats.total))]).into_owned();
    let to = |skip: &str| {
        let mut url = "/progress?tab=achievements&".to_owned();
        for (name, value) in [("state", state), ("category", category), ("sort", sort)] {
            if name != skip {
                url.extend([name, "=", value, "&"]);
            }
        }
        url
    };
    let compare = c.s("compare-with-label", "Compare with…");
    view! {
        {big(number(album.stats.unlocked), of)}
        <p class="lg-muted">{counted(d, "album-coins", "{{formatted}} coin from them", "{{formatted}} coins from them", album.stats.coins_earned)}</p>
        <form class="lg-row" action=localized("/progress/compare") method="get">
            <input class=FIELD name="with" required=true maxlength="40" aria-label=compare placeholder=compare/>
            <button type="submit" data-slot="button" class=button(Variant::Default)>{c.s("compare-submit", "Compare")}</button>
        </form>
        {(!near.is_empty()).then(|| view! { <section><h2>{d.s("album-near", "Nearly there")}</h2>{page(&near)}</section> })}
        <div class="lg-row">
            {select("state", t.s("filter-state", "Show"), state, &to("state"), states)}
            {select("category", t.s("filter-category", "Category"), category, &to("category"), categories)}
            {select("sort", t.s("filter-sort", "Sort by"), sort, &to("sort"), sorts)}
        </div>
        {shown.is_empty().then(|| view! { <EmptyState description=t.s("no-matches", "No achievements match these filters.")/> })}
        {groups}
    }
    .into_any()
}

#[derive(Deserialize)]
struct Compared {
    you: Member,
    them: Member,
    rows: Vec<Row>,
}

#[derive(Deserialize)]
struct Member {
    name: Option<String>,
    handle: Option<String>,
    unlocked: i64,
    total: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    id: String,
    masked: bool,
    name: String,
    description: String,
    icon: String,
    category: String,
    target: i64,
    rarity: Option<f64>,
    you: Side,
    them: Side,
    bucket: String,
    trackable: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Side {
    unlocked: bool,
    unlocked_at: Option<String>,
    progress: i64,
}

/// The member named in the address: an id or a handle (`HANDLE_OR_ID`).
fn other(address: &Address) -> Option<String> {
    let typed = address.query("with")?.trim();
    let typed = typed.strip_prefix('@').unwrap_or(typed);
    let fine = !typed.is_empty()
        && typed.len() <= 64
        && typed.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    fine.then(|| typed.to_owned())
}

pub(super) fn compare_asks(address: &Address) -> Vec<String> {
    match other(address) {
        Some(handle) => {
            vec![["/api/achievements/compare?with=", &handle].concat(), "/api/achievements/tracked".to_owned()]
        }
        None => Vec::new(),
    }
}

fn compare_body(address: &Address, answers: &Answers) -> Option<AnyView> {
    let c = use_t("achievement-compare");
    let none = || {
        view! {
            <EmptyState title=c.s("no-one-title", "No one to compare with")
                description=c.s("no-one-description", "Choose a member from Compare with… on the achievements tab, or check the handle.")/>
        }
        .into_any()
    };
    let Some(handle) = other(address) else { return Some(none()) };
    let data = match answers.said::<Compared>(0)? {
        Said::Found(data) => data,
        Said::Missing => return Some(none()),
    };
    let tracked: Option<Tracked> = answers.found(1);
    Some(comparison(address, &handle, data, tracked))
}

pub(super) fn compare(address: &Address, answers: &Answers) -> Option<Drawn> {
    let c = use_t("achievement-compare");
    let title = c.s("title", "Compare achievements");
    let inner = if viewer().user.is_some() {
        let mut part = "/api/rs/progress-compare?".to_owned();
        if let Some(handle) = other(address) {
            part.extend(["with=", &handle]);
        }
        for name in ["filter", "category"] {
            if let Some(value) = address.query(name).filter(|v| v.chars().all(|c| c.is_ascii_alphabetic())) {
                part.extend(["&", name, "=", value]);
            }
        }
        view! { <div data-ledger data-part=part>{compare_body(address, answers)?}</div> }.into_any()
    } else {
        let back =
            other(address).map_or_else(|| "/progress/compare".to_owned(), |h| ["/progress/compare?with=", &h].concat());
        sign_in(c.s("sign-in-title", "Sign in to compare achievements"), &back).into_any()
    };
    let head = Head {
        title: title.to_owned(),
        description: "Your achievements beside another member's, with what each of you has and how rare it is."
            .to_owned(),
        path: "/progress/compare".to_owned(),
        hidden: true,
        ..Head::default()
    };
    drawn(view! {
        <span hidden data-shell-margin="off" data-shell-wide></span>
        <div data-slot="site-main-column" class="lg-page log-page w-full min-w-0 pb-dock">
            <p><a href=localized("/progress?tab=achievements")>"← "{use_t("feed").s("journey-tab-achievements", "Achievements")}</a></p>
            <h1 class="lg-title">{title}</h1>
            {inner}
        </div>
    })
    .map(|page| page.with_head(head))
}

pub(super) fn compare_part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(compare_body(address, answers)?)
}

fn comparison(address: &Address, handle: &str, data: Compared, tracked: Option<Tracked>) -> AnyView {
    let c = use_t("achievement-compare");
    let t = use_t("achievement-tracker");
    let them_name = data
        .them
        .name
        .clone()
        .filter(|n| !n.is_empty())
        .or_else(|| data.them.handle.clone())
        .unwrap_or_else(|| c.s("them-fallback", "Them").to_owned());
    let filters = [
        ("all", c.s("filter-all", "All")),
        ("both", c.s("filter-both", "Both")),
        ("you", c.s("filter-you", "Only you")),
        ("them", c.s("filter-them", "Only them")),
        ("neither", c.s("filter-neither", "Neither")),
    ];
    let mut categories = vec![("all", c.s("category-all", "All categories"))];
    categories.extend(CATEGORIES);
    let filter = chosen(address, "filter", &filters);
    let category = chosen(address, "category", &categories);
    let count = |bucket: &str| data.rows.iter().filter(|r| bucket == "all" || r.bucket == bucket).count() as i64;
    let tabs = filters
        .into_iter()
        .map(|(id, label)| {
            let to = localized(&["/progress/compare?with=", handle, "&filter=", id, "&category=", category].concat());
            view! { <a href=to aria-current=(id == filter).then_some("page")>{label}" "<bdi>{number(count(id))}</bdi></a> }
        })
        .collect_view();
    let member = |m: &Member, fallback: &'static str| {
        let name = m
            .name
            .clone()
            .filter(|n| !n.is_empty())
            .or_else(|| m.handle.clone())
            .unwrap_or_else(|| fallback.to_owned());
        let line = c
            .with(
                "unlocked-of",
                "{{unlocked}} of {{total}}",
                &[("unlocked", &number(m.unlocked)), ("total", &number(m.total))],
            )
            .into_owned();
        view! { <p class="log-member"><b dir="auto">{name}</b><bdi style=format!("--n:{}", number(m.unlocked).len().max(2))>{number(m.unlocked)}</bdi><span>{line}</span></p> }
    };
    let can_track = tracked.is_some();
    let tracked = tracked.unwrap_or_default();
    let codes = limit_codes(tracked.max);
    let state = |side: &Side, target: i64| {
        let words = match side.unlocked_at.as_deref().and_then(Moment::read) {
            Some(at) if side.unlocked => ["✓ ", &at.day(Day::Medium)].concat(),
            _ if side.unlocked => "✓".to_owned(),
            _ if target > 1 => c
                .with(
                    "progress-of",
                    "{{progress}} / {{target}}",
                    &[("progress", &number(side.progress)), ("target", &number(target))],
                )
                .into_owned(),
            _ => "–".to_owned(),
        };
        view! { <td><bdi>{words}</bdi></td> }
    };
    let rows: Vec<_> = data
        .rows
        .iter()
        .filter(|r| (filter == "all" || r.bucket == filter) && (category == "all" || r.category == category))
        .map(|r| {
            let held = tracked.tracked.contains(&r.id);
            let name = if r.masked { c.s("secret-name", "A secret achievement").to_owned() } else { r.name.clone() };
            let about = if r.masked { c.s("secret-description", "Unlock it yourself to see what it is.").to_owned() } else { r.description.clone() };
            let rare = r.rarity.map(|share| {
                let percent = if share > 0.0 && share < 0.001 { "<0.1%".to_owned() } else { format!("{:.1}%", share * 100.0) };
                c.with("rarity", "{{percent}} of players", &[("percent", &percent)]).into_owned()
            });
            let toggle = (can_track && r.trackable).then(|| {
                view! {
                    <button type="button" data-slot="button" class=button(Variant::Default) data-send=["/api/achievements/tracked/", &r.id].concat()
                        data-method=if held { "DELETE" } else { "PUT" } aria-pressed=if held { "true" } else { "false" }
                        aria-label=t.with("track-named", "Track {{name}}", &[("name", &name)]).into_owned()
                        data-codes=codes.clone() data-fail=t.s("track-failed", "Could not update your tracked achievements.")>
                        {if held { t.s("untrack", "Untrack") } else { t.s("track", "Track") }}
                    </button>
                }
            });
            view! {
                <tr>
                    <th scope="row"><span aria-hidden="true">{r.icon.clone()}</span>" "<b dir="auto">{name.clone()}</b><small dir="auto">{about}</small><small>{rare}</small>{toggle}</th>
                    {state(&r.you, r.target)}
                    {state(&r.them, r.target)}
                </tr>
            }
        })
        .collect();
    let you_name = c.s("you-fallback", "You");
    let select_to = ["/progress/compare?with=", handle, "&filter=", filter, "&"].concat();
    view! {
        <section class="log-versus" aria-label=c.s("summary-label", "Summary")>
            {member(&data.you, you_name)}
            {member(&data.them, c.s("them-fallback", "Them"))}
        </section>
        <nav class="lg-tabs" aria-label=c.s("filter-label", "Show")>{tabs}</nav>
        {select("category", c.s("category-label", "Category"), category, &select_to, categories)}
        {rows.is_empty().then(|| view! { <EmptyState description=c.s("no-matches", "No achievements match these filters.")/> })}
        <div class="lg-scroll">
            <table class="lg-table log-compare">
                <caption class="sr-only">{c.with("table-caption", "Your achievements beside {{name}}’s", &[("name", &them_name)]).into_owned()}</caption>
                <thead><tr><th scope="col">{c.s("col-achievement", "Achievement")}</th><th scope="col">{c.s("col-you", "You")}</th><th scope="col" dir="auto">{them_name.clone()}</th></tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
    .into_any()
}
