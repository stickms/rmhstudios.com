//! A shared RMexcHange trade (`app/routes/_site/rmexchange.trade.$id.tsx`, `components/feed/TradeShareCard.tsx`): the
//! card a member posted, at its own address. A card the viewer may not read is not found, as React says it.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, Image, Said, drawn};
use crate::address::{Address, segment};
use crate::avatar;
use crate::calc::trade::{grouped, held, percent, spark};
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::icons::{Icon, icon};
use crate::link::localized;
use crate::ui::astray::{Kind, astray};
use crate::ui::{Size, Variant};

const W: f64 = 320.0;
const H: f64 = 88.0;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    card: Card,
    is_public: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    id: String,
    post_id: String,
    symbol: String,
    name: String,
    status: String,
    qty: Option<String>,
    entry_px: String,
    exit_px: String,
    entry_at: i64,
    exit_at: i64,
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

pub fn asks(address: &Address) -> Vec<String> {
    vec![["/api/rmexchange/trade/", &segment(address.param("id"))].concat()]
}

/// `components/errors/NotFound.tsx`.
fn missing(path: String) -> Option<Drawn> {
    let t = use_t("c-ui");
    let title = t.s("astray-missing-title", "Nothing is at this address");
    let said = t.s("astray-missing-body", "It may have moved or been removed.");
    let head = Head { title: "RMH Studios".to_owned(), path, noindex: true, no_canonical: true, ..Head::default() };
    Some(drawn(astray(Kind::Missing, title, said, None))?.with_head(head).with_status(404))
}

/// A time as the server writes it; `browser/gifting.rs` writes it again in the reader's own.
fn at(ms: i64) -> impl IntoView + use<> {
    let moment = Moment::from_ms(ms);
    let minute = ms.rem_euclid(86_400_000) / 60_000;
    let said = format!("{}, {:02}:{:02} UTC", moment.day(Day::Short), minute / 60, minute % 60);
    view! { <time datetime=moment.iso() data-at="short">{said}</time> }
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let Said::Found(found) = answers.said::<Answer>(0)? else { return missing(address.path.to_string()) };
    let card = found.card;
    let t = use_t("rmexchange");
    let open = card.status == "open";
    let pct = percent(card.pnl_bp);
    let gain = card.pnl_bp >= 0;
    let amount = card.pnl.as_ref().map(|pnl| format!("{}{} RMHUSD", if gain { "+" } else { "" }, grouped(pnl)));
    let who =
        card.author.name.clone().or_else(|| card.author.handle.as_ref().map(|h| format!("@{h}"))).unwrap_or_default();
    let px = |s: &str| s.parse::<f64>().unwrap_or(0.0) * 100.0;
    let drawn_line = spark(
        &card.chart.points,
        (card.entry_at as f64, px(&card.entry_px)),
        (card.exit_at as f64, px(&card.exit_px)),
        W,
        H,
    );
    let chart_said = t
        .with(
            "share.chart",
            "{{symbol}} price from {{from}} to {{to}}",
            &[("symbol", &card.symbol), ("from", &card.entry_px), ("to", &card.exit_px)],
        )
        .into_owned();
    let market = localized(&["/rmexchange?symbol=", &segment(&card.symbol)].concat());
    let share = format!("https://rmhstudios.com/rmexchange/trade/{}", segment(&card.id));
    // The dots are boxes, not circles in the stretched picture: they stay round.
    let dot = |(x, y): (f64, f64), class: &'static str| {
        view! { <i class=class style=format!("left:{}%;top:{}%", x / W * 100.0, y / H * 100.0) aria-hidden="true"></i> }
    };
    let season = t.with("share.brand", "RMexcHange season {{season}}", &[("season", &card.season)]).into_owned();
    let view = view! {
        <div data-slot="site-main-column" class="trd w-full min-w-0 pb-dock">
            <span hidden="" data-shell-margin="off" data-shell-wide=""></span>
            <header class="trd-head">
                <h1>
                    <b>{card.symbol.clone()}</b>
                    <span>{card.name.clone()}</span>
                </h1>
                <p class="trd-state">
                    <span>{t.s("share.long", "Long")}</span>
                    <span>{if open { t.s("share.status-open", "Open") } else { t.s("share.status-closed", "Closed") }}</span>
                </p>
            </header>
            <figure class="trd-card" data-tone=if gain { "gain" } else { "loss" } data-gift="trade">
                <p class="trd-pnl">
                    <bdi dir="ltr" class="trd-pct" style=format!("--n:{}", pct.chars().count())>{pct.clone()}</bdi>
                    {amount.map(|a| view! { <bdi dir="ltr" class="trd-amount">{a}</bdi> })}
                </p>
                <a class="trd-chart" href=market.clone() aria-label=t.with("share.open", "Open {{symbol}} on RMexcHange", &[("symbol", &card.symbol)]).into_owned()>
                    <svg viewBox=format!("0 0 {W} {H}") preserveAspectRatio="none" role="img" aria-label=chart_said>
                        <path class="trd-line" d=drawn_line.line.clone() fill="none" vector-effect="non-scaling-stroke"></path>
                        <line
                            class="trd-hold"
                            x1=drawn_line.entry.0.to_string()
                            y1=drawn_line.entry.1.to_string()
                            x2=drawn_line.exit.0.to_string()
                            y2=drawn_line.exit.1.to_string()
                            vector-effect="non-scaling-stroke"
                        ></line>
                    </svg>
                    {dot(drawn_line.entry, "trd-dot")}
                    {dot(drawn_line.exit, "trd-dot trd-dot--end")}
                </a>
                <dl class="trd-facts">
                    <div>
                        <dt>{t.s("share.bought", "Bought")}</dt>
                        <dd><bdi dir="ltr">{grouped(&card.entry_px)}</bdi></dd>
                        <dd class="trd-small">{at(card.entry_at)}</dd>
                    </div>
                    <div>
                        <dt>{if open { t.s("share.now", "Now") } else { t.s("share.sold", "Sold") }}</dt>
                        <dd><bdi dir="ltr">{grouped(&card.exit_px)}</bdi></dd>
                        <dd class="trd-small">{at(card.exit_at)}</dd>
                    </div>
                    <div>
                        <dt>{t.s("share.held", "Held")}</dt>
                        <dd><bdi dir="ltr">{held(card.exit_at - card.entry_at)}</bdi></dd>
                        {card.qty.as_ref().map(|qty| view! { <dd class="trd-small">{t.with("share.qty", "Qty {{qty}}", &[("qty", qty)]).into_owned()}</dd> })}
                    </div>
                </dl>
                <figcaption class="trd-by">
                    <span inner_html=avatar::html(card.author.image.as_deref(), "", 32, "")></span>
                    <span>
                        <span>
                            {match &card.author.handle {
                                Some(handle) => view! { <a href=localized(&["/u/", &segment(handle)].concat())><bdi dir="ltr">{format!("@{handle}")}</bdi></a> }.into_any(),
                                None => view! { <bdi>{who}</bdi> }.into_any(),
                            }}
                            " \u{b7} "
                            {season}
                        </span>
                        // The small print is never cut: it is what makes the card honest.
                        <span class="trd-play">{t.s("share.play-money", "Simulated, play money")}</span>
                    </span>
                </figcaption>
                <div class="trd-acts">
                    <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href=market>
                        {t.with("share.trade-it", "Open {{symbol}} on RMexcHange", &[("symbol", &card.symbol)]).into_owned()}
                    </a>
                    {card
                        .author
                        .handle
                        .as_ref()
                        .map(|handle| {
                            view! {
                                <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href=localized(&["/u/", &segment(handle), "/post/", &segment(&card.post_id)].concat())>
                                    {t.s("share.view-post", "View the post")}
                                </a>
                            }
                        })}
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-act="copy-link"
                        data-copy=share
                        data-done=use_t("c-ui").s("copied", "Copied")
                        data-fail=use_t("c-ui").s("copy-failed", "Couldn't copy")
                    >
                        {icon(Icon::Link2, "")}
                        {t.s("share.copy-link", "Copy link")}
                    </button>
                </div>
            </figure>
        </div>
    };
    let path = address.path.to_string();
    let author =
        card.author.handle.map_or_else(|| card.author.name.unwrap_or_else(|| "A member".into()), |h| format!("@{h}"));
    let bought = if open { "now" } else { "sold at" };
    Some(drawn(view)?.with_head(Head {
        title: format!("{} {pct} by {author} | RMexcHange", card.symbol),
        description: format!(
            "{}: bought at {}, {bought} {}. Simulated, play money.",
            card.name, card.entry_px, card.exit_px
        ),
        image: Some(Image {
            url: format!("/api/og/rmexchange-trade/{}", segment(address.param("id"))),
            size: Some((1200, 630)),
            alt: Some(format!("{} trade card, {pct}", card.symbol)),
        }),
        path,
        noindex: false,
        hidden: !found.is_public,
        ..Head::default()
    }))
}
