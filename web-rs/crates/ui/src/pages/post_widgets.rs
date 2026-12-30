//! What a post carries that is asked for after the page: its poll once it has been voted on, its vibe and its trade
//! card (`components/rmhvibe/VibeEmbedCard.tsx`, `components/feed/TradeShareCard.tsx`). `browser/post_extras.rs` is
//! what asks and what works on them.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::Value;

use super::{Answers, Drawn};
use crate::address::{Address, segment};
use crate::avatar::UserAvatar;
use crate::calc::trade::{grouped, hold, percent, spark};
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::{Post, Size, Variant};

fn of_post(address: &Address, rest: &str) -> Vec<String> {
    vec![["/api/rmharks/", &segment(address.query("id").unwrap_or_default()), rest].concat()]
}

pub fn poll_asks(address: &Address) -> Vec<String> {
    of_post(address, "")
}

pub fn poll(_: &Address, answers: &Answers) -> Option<Drawn> {
    let post: Post = answers.found(0)?;
    let now = Moment::from_ms(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64),
    );
    super::drawn(Some(crate::ui::post::poll(post.poll.as_ref()?, now)))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Vibe {
    slug: String,
    version_id: String,
    title: Option<String>,
    thumbnail_url: Option<String>,
    kind: String,
}

pub fn vibe_asks(address: &Address) -> Vec<String> {
    of_post(address, "/vibe")
}

pub fn vibe(_: &Address, answers: &Answers) -> Option<Drawn> {
    let vibe: Vibe = answers.found(0)?;
    // The bridge the running vibe talks to (`components/rmhvibe/feed-widget.ts`); none in a build without islands.
    let widget = answers.found::<Value>(1).and_then(|data| data["src"].as_str().map(str::to_owned));
    let t = use_t("c-rmhvibe");
    let title = vibe.title.filter(|title| !title.is_empty()).unwrap_or_else(|| t.s("vibe-untitled", "Vibe").to_owned());
    let shape = if vibe.kind == "widget" { "aspect-[4/3]" } else { "aspect-[16/10]" };
    let to = localized(&["/v/", &segment(&vibe.slug)].concat());
    let view = view! {
        <div
            data-extra="vibe"
            data-watched=""
            class="mt-3 flex flex-col gap-2 arrive"
            data-slug=vibe.slug
            data-version=vibe.version_id
            data-widget=widget
        >
            <div
                data-box
                class=["relative w-full overflow-hidden rounded-site border border-site-border bg-site-bg-subtle ", shape]
                    .concat()
            >
                {vibe
                    .thumbnail_url
                    .filter(|url| !url.is_empty())
                    .map(|url| view! { <img src=url alt="" loading="lazy" decoding="async" class="size-full object-cover" /> })}
            </div>
            <div class="flex items-center justify-between gap-3">
                <p class="t-body min-w-0 truncate font-medium text-site-text">{title.clone()}</p>
                <div class="flex shrink-0 items-center gap-3">
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        data-size="sm"
                        class=Variant::Default.class(Size::Sm)
                        data-vibe-run
                        data-say-run=t.s("vibe-run", "Run")
                        data-say-stop=t.s("vibe-stop", "Stop")
                        data-say-failed=t.s("vibe-run-failed", "Could not load the vibe.")
                        data-say-frame=t.s("vibe-frame-title", "Vibe")
                    >
                        {icon(Icon::Play, "")}
                        <span>{t.s("vibe-run", "Run")}</span>
                    </button>
                    <a href=to class="t-body text-site-text hover:underline">{t.s("vibe-open", "Open")}</a>
                </div>
            </div>
        </div>
    };
    super::drawn(view)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trade {
    id: Option<String>,
    symbol: String,
    name: String,
    status: String,
    qty: Option<String>,
    entry_px: String,
    exit_px: String,
    entry_at: f64,
    exit_at: f64,
    pnl_bp: i64,
    pnl: Option<String>,
    season: String,
    chart: Chart,
    author: Author,
}

#[derive(Deserialize)]
struct Chart {
    points: Vec<(f64, f64)>,
}

#[derive(Deserialize)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

pub fn trade_asks(address: &Address) -> Vec<String> {
    of_post(address, "/trade")
}

/// The day in UTC until the browser says it in the reader's own zone.
fn moment(ms: f64) -> AnyView {
    let at = Moment::from_ms(ms as i64);
    view! { <time data-trade-day=(ms as i64).to_string() datetime=at.iso()>{at.day(crate::dates::Day::Short)}</time> }
        .into_any()
}

pub fn trade(_: &Address, answers: &Answers) -> Option<Drawn> {
    const W: f64 = 320.0;
    const H: f64 = 88.0;
    let card: Trade = answers.found(0)?;
    let t = use_t("rmexchange");
    let tone = if card.pnl_bp >= 0 { "text-site-success" } else { "text-site-danger" };
    let open = card.status == "open";
    let cents = |price: &str| price.parse::<f64>().unwrap_or_default() * 100.0;
    let drawn =
        spark(&card.chart.points, (card.entry_at, cents(&card.entry_px)), (card.exit_at, cents(&card.exit_px)), W, H);
    let author = card.author;
    let handle = author.handle.filter(|h| !h.is_empty());
    let who = author
        .name
        .filter(|n| !n.is_empty())
        .or_else(|| handle.as_ref().map(|h| ["@", h].concat()))
        .unwrap_or_default();
    let amount = card.pnl.map(|pnl| {
        let plus = if card.pnl_bp >= 0 { "+" } else { "" };
        [plus, &grouped(&pnl), " RMHUSD"].concat()
    });
    let open_on = t.with("share.open", "Open {{symbol}} on RMexcHange", &[("symbol", &card.symbol)]).into_owned();
    let chart = t
        .with(
            "share.chart",
            "{{symbol}} price from {{from}} to {{to}}",
            &[("symbol", &card.symbol), ("from", &card.entry_px), ("to", &card.exit_px)],
        )
        .into_owned();
    let to = localized(&["/rmexchange?symbol=", &segment(&card.symbol)].concat());
    let brand = t.with("share.brand", "RMexcHange season {{season}}", &[("season", &card.season)]).into_owned();
    let line = |label: &'static str, price: &str, at: f64| {
        view! {
            <div class="min-w-0">
                <dt class="t-meta text-site-text-muted">{label}</dt>
                <dd class="t-body tabular-nums text-site-text">{grouped(price)}</dd>
                <dd class="t-meta truncate text-site-text-muted">{moment(at)}</dd>
            </div>
        }
    };
    let copy = card.id.filter(|id| !id.is_empty()).map(|id| {
        let label = t.s("share.copy-link", "Copy link");
        let done = use_t("c-ui").s("copied", "Copied");
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="ghost"
                data-size="icon-sm"
                class=Variant::Ghost.class(Size::IconSm)
                aria-label=label
                title=label
                data-trade-copy=["/rmexchange/trade/", &segment(&id)].concat()
                data-say-done=done
            >
                {icon(Icon::Link, "")}
                <span class="sr-only" role="status" aria-live="polite"></span>
            </button>
        }
    });
    let view = view! {
        <figure class="m-0 mt-3 overflow-hidden rounded-site border border-site-border bg-site-bg arrive">
            <a
                href=to
                class="block px-3 pt-3 no-underline focus-visible:outline-2 focus-visible:outline-site-text"
                aria-label=open_on
            >
                <div class="flex items-baseline justify-between gap-3">
                    <p class="min-w-0 truncate">
                        <span class="t-heading text-site-text">{card.symbol.clone()}</span>
                        " "
                        <span class="t-body text-site-text-muted">{card.name}</span>
                    </p>
                    <span class="t-meta shrink-0 text-site-text-muted">
                        {t.s("share.long", "Long")}
                        " · "
                        {if open { t.s("share.status-open", "Open") } else { t.s("share.status-closed", "Closed") }}
                    </span>
                </div>
                <p class=["mt-1 flex flex-wrap items-baseline gap-x-3 ", tone].concat()>
                    <bdi dir="ltr" class="t-title tabular-nums">{percent(card.pnl_bp)}</bdi>
                    {amount.map(|amount| view! { <bdi dir="ltr" class="t-body tabular-nums">{amount}</bdi> })}
                </p>
                <svg
                    viewBox="0 0 320 88"
                    preserveAspectRatio="none"
                    class="mt-2 block h-[88px] w-full"
                    role="img"
                    aria-label=chart
                >
                    {(!drawn.path.is_empty())
                        .then(|| {
                            view! {
                                <path
                                    d=drawn.path
                                    fill="none"
                                    stroke="currentColor"
                                    stroke-width="1.5"
                                    vector-effect="non-scaling-stroke"
                                    class="text-site-text-muted"
                                ></path>
                            }
                        })}
                    <line
                        x1=drawn.entry.0
                        x2=drawn.exit.0
                        y1=drawn.entry.1
                        y2=drawn.exit.1
                        stroke="currentColor"
                        stroke-dasharray="3 3"
                        vector-effect="non-scaling-stroke"
                        class=tone
                    ></line>
                    <circle cx=drawn.entry.0 cy=drawn.entry.1 r="4" class="fill-site-text"></circle>
                    <circle cx=drawn.exit.0 cy=drawn.exit.1 r="4" fill="currentColor" class=tone></circle>
                </svg>
                <dl class="mt-2 grid grid-cols-3 gap-2 border-t border-site-border py-2">
                    {line(t.s("share.bought", "Bought"), &card.entry_px, card.entry_at)}
                    {line(
                        if open { t.s("share.now", "Now") } else { t.s("share.sold", "Sold") },
                        &card.exit_px,
                        card.exit_at,
                    )}
                    <div class="min-w-0">
                        <dt class="t-meta text-site-text-muted">{t.s("share.held", "Held")}</dt>
                        <dd class="t-body tabular-nums text-site-text">{hold((card.exit_at - card.entry_at) as i64)}</dd>
                        {card
                            .qty
                            .map(|qty| {
                                let words = t.with("share.qty", "Qty {{qty}}", &[("qty", &qty)]).into_owned();
                                view! { <dd class="t-meta truncate text-site-text-muted">{words}</dd> }
                            })}
                    </div>
                </dl>
            </a>
            <div class="flex items-center gap-2 border-t border-site-border px-3 py-2">
                <UserAvatar src=author.image size=20 />
                <p class="t-meta min-w-0 flex-1 text-site-text-muted">
                    <span class="block truncate">
                        {match handle {
                            Some(handle) => view! { <bdi>"@" {handle}</bdi> }.into_any(),
                            None => view! { {who} }.into_any(),
                        }}
                        " · "
                        {brand}
                    </span>
                    <span class="block">{t.s("share.play-money", "Simulated, play money")}</span>
                </p>
                {copy}
            </div>
        </figure>
    };
    super::drawn(view)
}
