//! /admin/bots (`BotAdminPage.tsx`, `TraderBotsPanel.tsx`): the bot worker's pool and posting rate with what it is
//! producing, and the bots that trade. The estimate under the form follows what is typed (`browser/admin_bots.rs`).

use leptos::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;

use super::super::{Answers, Drawn};
use super::desk::{self, Frame, Tone};
use crate::address::Address;
use crate::i18n::use_t;

/// `AVERAGE_HABIT_POSTS_PER_DAY` (`lib/rmhark-ai/bot-stats.ts`).
const AVERAGE_HABIT: f64 = 5.5;

#[derive(Deserialize)]
struct Bots {
    settings: Settings,
    stats: Stats,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    target_bot_count: f64,
    create_batch: f64,
    create_interval_min: f64,
    post_rate_multiplier: f64,
    max_posts_per_tick: f64,
    saved: bool,
    updated_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    total_bots: u64,
    #[serde(rename = "botsCreated24h")]
    created: u64,
    habit_mix: BTreeMap<String, u64>,
    #[serde(rename = "botPosts24h")]
    posts_day: u64,
    #[serde(rename = "botPosts7d")]
    posts_week: u64,
    bot_posts_total: u64,
    #[serde(rename = "humanPosts24h")]
    human_day: u64,
    #[serde(rename = "botComments24h")]
    comments_day: u64,
    #[serde(rename = "botDms24h")]
    dms_day: u64,
    last_bot_post_at: Option<String>,
    base_per_day: f64,
    estimate: Estimate,
    tick_minutes: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Estimate {
    expected_per_day: f64,
    capacity_per_day: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Traders {
    settings: serde_json::Map<String, serde_json::Value>,
    planned_traders: u64,
    pool_size: u64,
    llm_budget: u64,
    llm_calls_today: u64,
    traders: Vec<Trader>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trader {
    bot_id: String,
    name: Option<String>,
    handle: Option<String>,
    tier: String,
    #[serde(default)]
    liquidity: bool,
    #[serde(default)]
    poster: bool,
    strategy_kind: Option<String>,
    equity: Option<String>,
    pnl: Option<String>,
    orders_today: u64,
    strategy_at: Option<String>,
}

pub(in super::super) fn member_asks(_: &Address) -> Vec<String> {
    desk::asks(["/api/admin/bots".to_owned(), "/api/admin/bots/traders".to_owned()])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("admin");
    let worker = match answers.found::<Bots>(1) {
        None => desk::empty(t.s("bots-load-error", "Could not load bot settings.")),
        Some(bots) => worker(&bots),
    };
    let traders = match answers.found::<Traders>(2) {
        None => desk::empty(t.s("bot-traders-load-error", "Could not load the trader bots.")),
        Some(of) => traders(of),
    };
    let frame = Frame::of("/admin/bots").title(t.s("bots-title", "AI Bots"));
    desk::page(address, answers, frame, view! { {worker} {traders} })
}

fn worker(Bots { settings, stats }: &Bots) -> AnyView {
    let t = use_t("admin");
    let share = (100 * stats.posts_day) / (stats.posts_day + stats.human_day).max(1);
    let of =
        |key: &str, english: &'static str, value: String, note: String| (t.s(key, english).to_owned(), value, note);
    let last = stats.last_bot_post_at.as_deref().map_or_else(
        || t.s("bots-never", "Never").to_owned(),
        |at| crate::dates::Moment::read(at).map_or_else(|| at.to_owned(), |m| m.day(crate::dates::Day::Short)),
    );
    let figures = desk::stats(vec![
        of(
            "bots-stat-bots",
            "Bots",
            desk::num(stats.total_bots),
            t.with(
                "bots-stat-bots-sub",
                "+{{added}} in 24h · target {{target}}",
                &[("added", &stats.created), ("target", &desk::decimal(settings.target_bot_count))],
            )
            .into_owned(),
        ),
        of(
            "bots-stat-posts-24h",
            "Bot posts · 24h",
            desk::num(stats.posts_day),
            t.with("bots-stat-posts-share", "{{pct}}% of all posts", &[("pct", &share)]).into_owned(),
        ),
        of(
            "bots-stat-posts-7d",
            "Bot posts · 7d",
            desk::num(stats.posts_week),
            t.with("bots-stat-posts-total", "{{total}} all time", &[("total", &desk::num(stats.bot_posts_total))])
                .into_owned(),
        ),
        of("bots-stat-human-24h", "Human posts · 24h", desk::num(stats.human_day), String::new()),
        of("bots-stat-comments-24h", "Bot replies · 24h", desk::num(stats.comments_day), String::new()),
        of("bots-stat-dms-24h", "Bot DMs · 24h", desk::num(stats.dms_day), String::new()),
        of(
            "bots-stat-expected",
            "Expected posts/day",
            desk::decimal(stats.estimate.expected_per_day.round()),
            t.with(
                "bots-stat-capacity",
                "cap {{cap}}/day",
                &[("cap", &desk::decimal(stats.estimate.capacity_per_day.round()))],
            )
            .into_owned(),
        ),
        of("bots-stat-last-post", "Last bot post", last, String::new()),
    ]);
    let habits = [
        ("lurker", t.s("bots-habit-lurker", "Lurker · 2/day")),
        ("steady", t.s("bots-habit-steady", "Steady · 5/day")),
        ("bursty", t.s("bots-habit-bursty", "Bursty · 6/day")),
        ("chatty", t.s("bots-habit-chatty", "Chatty · 9/day")),
    ];
    let mix = desk::stats(
        habits
            .into_iter()
            .map(|(id, said)| {
                (said.to_owned(), desk::num(stats.habit_mix.get(id).copied().unwrap_or(0)), String::new())
            })
            .collect(),
    );
    let fields = [
        (
            "targetBotCount",
            settings.target_bot_count,
            0.0,
            1000.0,
            "1",
            t.s("bots-target-count", "Target bot count"),
            t.s(
                "bots-target-count-hint",
                "The pool size the worker tops up to. Lowering it stops minting; it never deletes bots.",
            ),
        ),
        (
            "createBatch",
            settings.create_batch,
            1.0,
            50.0,
            "1",
            t.s("bots-create-batch", "Bots per batch"),
            t.s("bots-create-batch-hint", "New bots minted each time the pool is topped up."),
        ),
        (
            "createIntervalMin",
            settings.create_interval_min,
            5.0,
            1440.0,
            "1",
            t.s("bots-create-interval", "Minutes between batches"),
            t.s("bots-create-interval-hint", "How often the worker checks the pool and mints a batch."),
        ),
        (
            "postRateMultiplier",
            settings.post_rate_multiplier,
            0.0,
            10.0,
            "0.1",
            t.s("bots-rate-multiplier", "Posting rate multiplier"),
            t.s(
                "bots-rate-multiplier-hint",
                "Scales every bot's posts per day (and bot chatter with it). 0 pauses posting.",
            ),
        ),
        (
            "maxPostsPerTick",
            settings.max_posts_per_tick,
            1.0,
            60.0,
            "1",
            t.s("bots-max-per-tick", "Max posts per tick"),
            t.s(
                "bots-max-per-tick-hint",
                "Hard cap on posts in one 5-minute tick. Raise it if the estimate says posting is capped.",
            ),
        ),
    ]
    .into_iter()
    .map(|(name, value, min, max, step, label, hint)| {
        let range =
            t.with("bots-range", "({{min}}–{{max}})", &[("min", &desk::decimal(min)), ("max", &desk::decimal(max))]);
        view! {
            <label class="dk-field">
                <span>{label}</span>
                <input
                    type="number"
                    name=name
                    required=""
                    min=min.to_string()
                    max=max.to_string()
                    step=step
                    value=value.to_string()
                />
                <small class="dk-note">{hint} " " {range.into_owned()}</small>
            </label>
        }
    })
    .collect_view();
    let saved = match (&settings.updated_at, settings.saved) {
        (Some(at), true) => view! { {t.s("bots-last-saved", "Last saved")} " " {desk::when(at)} }.into_any(),
        _ => view! {
            {t.s("bots-not-saved", "Not saved yet — the worker is running on its environment defaults, which may differ from the values shown.")}
        }
        .into_any(),
    };
    let preview = view! {
        <div
            class="dk-quote"
            data-bots-preview=""
            data-base=stats.base_per_day.to_string()
            data-bots=stats.total_bots.to_string()
            data-tick=stats.tick_minutes.to_string()
            data-average=AVERAGE_HABIT.to_string()
            data-now=t.s("bots-preview-now", "With the current {{bots}} bots: ≈ {{posts}} posts/day.")
            data-target=t.s("bots-preview-target", "At the target of {{bots}} bots: ≈ {{posts}} posts/day.")
            data-mint=t.s("bots-preview-mint", "Minting ≈ {{perHour}} bots/hour — target reached in about {{hours}} h.")
            data-idle=t.s("bots-preview-mint-idle", "The pool is at or above target, so no bots will be minted.")
            data-capped=t.s("bots-preview-capped", "Posting will hit the per-tick cap ({{cap}}/day). Raise “Max posts per tick” to let the full rate through.")
            data-invalid=t.s("bots-invalid", "Every field needs a value in its range (whole numbers, except the multiplier).")
        >
            <div aria-live="polite"></div>
            <p class="dk-note">
                {t.s("bots-preview-note", "Upper-bound estimates: replies and the minimum gap between posts trim the real number a little. Every post and reply is a paid model call.")}
            </p>
        </div>
    };
    let form = view! {
        <form
            class="dk-form"
            data-send="PUT"
            data-to="/api/admin/bots"
            data-said=t.s("bots-saved", "Saved — the bot worker applies it within a minute.")
        >
            <p class="dk-note">{saved}</p>
            <div class="dk-form__row">{fields}</div>
            {preview}
            <p class="dk-rows__do">
                <button type="reset" class="dk-btn dk-btn--quiet">{t.s("bots-reset", "Reset")}</button>
                <button type="submit" class="dk-btn dk-btn--primary">{t.s("bots-save", "Save settings")}</button>
            </p>
        </form>
    };
    view! {
        {figures}
        {desk::section(t.s("bots-habit-mix", "Pool by posting habit"), mix)}
        {desk::section(t.s("bots-settings", "Worker settings"), form)}
    }
    .into_any()
}

fn traders(of: Traders) -> AnyView {
    let t = use_t("admin");
    let enabled = of.settings.get("enabled").and_then(serde_json::Value::as_bool).unwrap_or(false);
    let value = |name: &str| of.settings.get(name).and_then(serde_json::Value::as_i64).unwrap_or(0);
    let fields = [
        ("sharePct", 0, 100, t.s("bot-traders-share", "% of the bot pool that trades")),
        ("personas", 0, 20, t.s("bot-traders-personas", "New trader personas")),
        ("posters", 0, 10, t.s("bot-traders-posters", "Traders who post about trades")),
        ("tierSloppyPct", 0, 100, t.s("bot-traders-tier-sloppy", "Sloppy %")),
        ("tierAveragePct", 0, 100, t.s("bot-traders-tier-average", "Average %")),
        ("tierSkilledPct", 0, 100, t.s("bot-traders-tier-skilled", "Skilled %")),
        ("botOrdersPerMin", 1, 30, t.s("bot-traders-bot-rate", "Orders per bot per minute")),
        ("maxOpenOrders", 1, 20, t.s("bot-traders-open-orders", "Open orders per bot")),
        ("maxPositionPct", 1, 100, t.s("bot-traders-max-position", "Max position, % of equity")),
        ("globalOrdersPerMin", 1, 600, t.s("bot-traders-global-rate", "Orders per minute, all bots")),
        ("llmCallsPerDay", 0, 2000, t.s("bot-traders-llm", "LLM calls per day (0 = 2 per trader)")),
    ]
    .into_iter()
    .map(|(name, min, max, label)| {
        desk::field(
            label,
            view! {
                <input type="number" name=name required="" min=min max=max step="1" value=value(name).to_string() />
            },
        )
    })
    .collect_view();
    let intro = t
        .with(
            "bot-traders-intro",
            "Bots trade as ordinary members for liquidity: their own accounts, LLM-chosen strategies from a fixed menu, public data only. {{planned}} traders planned from a pool of {{pool}}; LLM calls today {{used}} of {{budget}}.",
            &[("planned", &of.planned_traders), ("pool", &of.pool_size), ("used", &of.llm_calls_today), ("budget", &of.llm_budget)],
        )
        .into_owned();
    let form = view! {
        <form
            class="dk-form"
            data-send="PUT"
            data-to="/api/admin/bots/traders"
            data-said=t.s("bot-traders-saved", "Saved. The trader bots pick it up within a minute.")
        >
            <label class="dk-check">
                <input type="checkbox" name="enabled" role="switch" checked=enabled />
                {if enabled {
                    t.s("bot-traders-on", "Trading is on")
                } else {
                    t.s("bot-traders-off", "Trading is off (kill switch)")
                }}
            </label>
            <div class="dk-form__row">{fields}</div>
            <p class="dk-note">
                {t.s("bot-traders-invalid", "Every field needs a whole number in its range, and the tier mix must add up to 100.")}
            </p>
            <p class="dk-rows__do">
                <button type="reset" class="dk-btn dk-btn--quiet">{t.s("bots-reset", "Reset")}</button>
                <button type="submit" class="dk-btn">{t.s("bot-traders-save", "Save trader settings")}</button>
            </p>
        </form>
    };
    let table = if of.traders.is_empty() {
        desk::empty(t.s("bot-traders-empty", "No trader bots yet. Turn trading on and they enroll within ten minutes."))
    } else {
        let rows = of
            .traders
            .into_iter()
            .map(|r| {
                let name = r.name.clone().or_else(|| r.handle.clone()).unwrap_or_else(|| r.bot_id.clone());
                let handle = r.handle.map(|h| format!("@{h}"));
                let strategy = r.strategy_kind.unwrap_or_else(|| "-".to_owned());
                // The sign says it; the colour only repeats it.
                let pnl = r.pnl.map(|p| {
                    let tone = if p.starts_with('-') { Tone::Bad } else { Tone::Good };
                    desk::badge(p, tone)
                });
                view! {
                    <tr>
                        {desk::cell(view! {
                            <b>{name}</b>
                            " "
                            <span class="dk-note">{handle}</span>
                            {r.poster.then(|| view! { <span class="dk-note">" · " {t.s("bot-traders-poster", "posts")}</span> })}
                        })}
                        {desk::cell(r.tier)}
                        {desk::cell(view! { {strategy} {r.liquidity.then_some(" · LP")} })}
                        <td data-num="">{r.equity.unwrap_or_else(|| "-".to_owned())}</td>
                        <td data-num="">{pnl}</td>
                        {desk::num_cell(r.orders_today as f64)}
                        {desk::cell(desk::when_or(r.strategy_at.as_deref()))}
                    </tr>
                }
                .into_any()
            })
            .collect();
        desk::table(
            t.s("bot-traders-table-label", "Trader bots"),
            vec![
                desk::col(t.s("bot-traders-col-bot", "Bot")),
                desk::col(t.s("bot-traders-col-tier", "Tier")),
                desk::col(t.s("bot-traders-col-strategy", "Strategy")),
                desk::num_col(t.s("bot-traders-col-equity", "Equity")),
                desk::num_col(t.s("bot-traders-col-pnl", "P&L")),
                desk::num_col(t.s("bot-traders-col-orders", "Orders today")),
                desk::col(t.s("bot-traders-col-revised", "Last LLM revision")),
            ],
            rows,
        )
    };
    desk::section(
        t.s("bot-traders-title", "RMexcHange traders"),
        view! { <p class="dk-note">{intro}</p> {form} {table} },
    )
}
