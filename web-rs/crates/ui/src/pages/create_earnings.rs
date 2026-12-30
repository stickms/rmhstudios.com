//! /create/earnings (`app/routes/_site/create/earnings.tsx`, `StudioDashboard.tsx`, `EarningsTab.tsx`, `TierEditor.tsx`):
//! the box office. What can be redeemed is the ticket, the takings are counted under it, the tiers are the admission
//! tickets and redeeming is the cash window.

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, segment};
use crate::calc::earnings::{MAX_TIERS, MIN_PAYOUT_COINS, MIN_REDEMPTION_COINS, TIER_PRICE_MAX, TIER_PRICE_MIN, cost};
use crate::calc::html::{apart, isolated};
use crate::calc::store::coins;
use crate::dates::{Day, Moment};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::layout::{Waiting, early};
use crate::link::localized;
use crate::ui::button::{Size, Variant};
use crate::viewer::Viewer;

#[derive(Deserialize)]
struct Studio {
    overview: Overview,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Overview {
    by_source: Sources,
    monthly: Vec<Month>,
    supporter_count: i64,
    tiers: Vec<Tier>,
    recent_tips: Vec<Tip>,
}

#[derive(Deserialize)]
struct Sources {
    tips: i64,
    memberships: i64,
    sales: i64,
}

#[derive(Deserialize)]
struct Month {
    month: String,
    tips: i64,
    memberships: i64,
    sales: i64,
    total: i64,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Tier {
    id: String,
    name: String,
    price_coins: i64,
    perks: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    amount: i64,
    note: Option<String>,
    created_at: String,
    sender: Option<Sender>,
}

#[derive(Deserialize)]
struct Sender {
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
struct Till {
    earnings: Earnings,
    requests: Vec<Request>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Earnings {
    lifetime_earned: i64,
    redeemable: i64,
    spendable: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Request {
    kind: String,
    amount_coins: i64,
    status: String,
    tier_granted: Option<String>,
    months_granted: Option<i64>,
    created_at: String,
}

fn signed_in() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

pub(super) fn member_asks(_: &Address) -> Vec<String> {
    vec!["/api/creator/studio-overview".to_owned(), "/api/creator/redeem".to_owned()]
}

fn grouped(n: i64) -> String {
    coins(Locale::current().code, n)
}

fn date(at: &str, style: Day) -> String {
    Moment::read(at).map_or_else(String::new, |at| at.day(style))
}

/// The ticket, the cash window and what was asked before: all a redemption changes.
fn money(till: Till, supporters: i64, tiered: bool) -> impl IntoView + use<> {
    let t = use_t("c-creator");
    let s = use_t("site");
    let e = till.earnings;
    let stub = |label: &'static str, n: i64| {
        view! { <div><dt>{label}</dt><dd><bdi>{grouped(n)}</bdi></dd></div> }
    };
    view! {
        <section class="bx-ticket" aria-labelledby="bx-redeemable">
            <div class="bx-ticket__main">
                <h2 id="bx-redeemable">{t.s("redeemable", "Redeemable")}</h2>
                <p class="bx-ticket__figure"><bdi>{grouped(e.redeemable)}</bdi></p>
                <p>{t.s("earnings-desc", "Coins you earned from tips, memberships and sales can be redeemed for subscription credit, merch, or a payout.")}</p>
                // With nothing earned and no tier to earn it by, the first thing to do is one press away.
                {(!tiered && e.lifetime_earned == 0)
                    .then(|| {
                        view! {
                            <a data-slot="button" data-variant="primary" class=Variant::Primary.class(Size::Default) href="#tiers">
                                {t.s("ticket-start", "Set up a membership tier")}
                            </a>
                        }
                    })}
            </div>
            <dl class="bx-ticket__stub">
                {stub(s.s("lifetime-earned", "Lifetime earned"), e.lifetime_earned)}
                {stub(s.s("coin-balance", "Coin balance"), e.spendable)}
                {stub(s.s("supporters", "Supporters"), supporters)}
            </dl>
        </section>
        {window(e.redeemable)}
        {history(till.requests)}
    }
}

fn window(redeemable: i64) -> impl IntoView + use<> {
    let t = use_t("c-creator");
    let start = cost("SUB_CREDIT", "starter", 1, 0);
    let choice = |value: &'static str, label: &'static str| {
        view! {
            <label>
                <input type="radio" name="kind" value=value checked={value == "SUB_CREDIT"}/>
                <span>{label}</span>
            </label>
        }
    };
    let payout = t
        .count(
            "payout-note",
            "Payouts require a verified creator account and admin review (min {{n}} coin).",
            "Payouts require a verified creator account and admin review (min {{n}} coins).",
            MIN_PAYOUT_COINS as usize,
        )
        .replace("{{n}}", &apart(grouped(MIN_PAYOUT_COINS)));
    view! {
        <section class="bx-card bx-window" aria-labelledby="bx-redeem">
            <h2 id="bx-redeem">{t.s("redeem", "Redeem coins")}</h2>
            <form data-redeem data-redeemable=redeemable novalidate>
                <fieldset class="bx-kinds">
                    <legend class="sr-only">{t.s("redeem", "Redeem coins")}</legend>
                    {choice("SUB_CREDIT", t.s("sub-credit", "Sub credit"))}
                    {choice("MERCH", t.s("merch", "Merch"))}
                    {choice("PAYOUT", t.s("payout", "Payout"))}
                </fieldset>
                <div class="bx-fields" data-for="SUB_CREDIT">
                    <label>
                        <span>{t.s("tier", "Tier")}</span>
                        <select data-slot="select" name="tier">
                            <option value="starter">"Pro"</option>
                            <option value="pro">"Max"</option>
                        </select>
                    </label>
                    <label>
                        <span>{t.s("months", "Months")}</span>
                        <input data-slot="input" type="number" name="months" min="1" max="12" value="1" inputmode="numeric"/>
                    </label>
                </div>
                <div class="bx-fields" data-for="MERCH PAYOUT" hidden>
                    <label>
                        <span>{t.s("amount", "Amount (coins)")}</span>
                        <input
                            data-slot="input"
                            type="number"
                            name="amount"
                            min=MIN_REDEMPTION_COINS
                            value=MIN_REDEMPTION_COINS
                            inputmode="numeric"
                        />
                    </label>
                    <label>
                        <span>{t.s("note", "Details")}</span>
                        <input
                            data-slot="input"
                            name="note"
                            maxlength="500"
                            autocomplete="off"
                            dir="auto"
                            placeholder=t.s("merch-ph", "What you’d like + size")
                            data-merch=t.s("merch-ph", "What you’d like + size")
                            data-payout=t.s("payout-ph", "Payout account reference")
                        />
                    </label>
                </div>
                <p class="bx-note" data-for="PAYOUT" hidden dir="auto" inner_html=isolated(&payout)></p>
                <div class="bx-run">
                    <p>{t.s("cost", "Cost")} ": " <strong><bdi data-cost>{grouped(start)}</bdi></strong></p>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Primary.class(Size::Default)
                        disabled={start > redeemable}
                    >
                        {t.s("request", "Request redemption")}
                    </button>
                </div>
                <p class="bx-over" data-over hidden={start <= redeemable}>
                    {icon(Icon::TriangleAlert, "")} {t.s("over-max", "That exceeds your redeemable earnings.")}
                </p>
                <p
                    class="bx-said"
                    role="status"
                    data-redeem-said
                    data-done=t.s("redeem-submitted", "Redemption requested — an admin will review it")
                    data-failed=t.s("redeem-failed", "Could not submit request")
                ></p>
            </form>
        </section>
    }
}

fn history(requests: Vec<Request>) -> Option<impl IntoView + use<>> {
    let t = use_t("c-creator");
    (!requests.is_empty()).then(|| {
        view! {
            <section class="bx-card bx-history" aria-labelledby="bx-history">
                <h2 id="bx-history">{t.s("history", "Requests")}</h2>
                <ul>
                    {requests
                        .into_iter()
                        .map(|r| {
                            let what = match r.kind.as_str() {
                                "SUB_CREDIT" => {
                                    let months = r.months_granted.unwrap_or(1).to_string();
                                    let tier = r.tier_granted.unwrap_or_default();
                                    t.with(
                                            "sub-summary",
                                            "{{months}}mo {{tier}}",
                                            &[("months", &apart(months)), ("tier", &apart(tier))],
                                        )
                                        .into_owned()
                                }
                                "MERCH" => t.s("merch", "Merch").to_owned(),
                                _ => t.s("payout", "Payout").to_owned(),
                            };
                            let (mark, said) = match r.status.as_str() {
                                "FULFILLED" => (Icon::CircleCheck, t.s("fulfilled", "Fulfilled")),
                                "APPROVED" => (Icon::Check, t.s("approved", "Approved")),
                                "REJECTED" => (Icon::X, t.s("rejected", "Declined")),
                                _ => (Icon::Clock, t.s("pending", "Pending")),
                            };
                            view! {
                                <li>
                                    <span dir="auto" inner_html=isolated(&what)></span>
                                    <bdi class="bx-amount">{grouped(r.amount_coins)}</bdi>
                                    <small><bdi>{date(&r.created_at, Day::Medium)}</bdi></small>
                                    <span class="bx-status" data-status=r.status>{icon(mark, "")} {said}</span>
                                </li>
                            }
                        })
                        .collect_view()}
                </ul>
            </section>
        }
    })
}

/// The last six months: each source's total, then each month as one bar of three parts, told apart by their fill's
/// pattern as well as its ink.
fn takings(by: Sources, monthly: Vec<Month>) -> impl IntoView + use<> {
    let t = use_t("site");
    let sources = [
        ("tips", t.s("tips", "Tips"), by.tips),
        ("memberships", t.s("memberships", "Memberships"), by.memberships),
        ("sales", t.s("sales", "Sales"), by.sales),
    ];
    let most = monthly.iter().map(|m| m.total).max().unwrap_or(0).max(1);
    let months = if by.tips + by.memberships + by.sales == 0 {
        view! { <p class="bx-note">{t.s("no-earnings-window", "No earnings in this window yet.")}</p> }.into_any()
    } else {
        view! {
            <ol class="bx-months">
                {monthly
                    .into_iter()
                    .map(|m| {
                        let parts = [(m.tips, sources[0]), (m.memberships, sources[1]), (m.sales, sources[2])];
                        let said = parts
                            .iter()
                            .map(|(n, (_, label, _))| [label, " ", &grouped(*n)].concat())
                            .collect::<Vec<_>>()
                            .join(", ");
                        view! {
                            <li>
                                <span><bdi>{date(&[&m.month, "-01T12:00:00Z"].concat(), Day::Month)}</bdi></span>
                                <span class="bx-bar" aria-hidden="true">
                                    {parts
                                        .into_iter()
                                        .filter(|(n, _)| *n > 0)
                                        .map(|(n, (key, _, _))| {
                                            let wide = (n * 1000 / most).to_string();
                                            view! { <i data-source=key style=["--w:", &wide].concat()></i> }
                                        })
                                        .collect_view()}
                                </span>
                                <strong><bdi>{grouped(m.total)}</bdi></strong>
                                <span class="sr-only">{said}</span>
                            </li>
                        }
                    })
                    .collect_view()}
            </ol>
        }
        .into_any()
    };
    view! {
        <section class="bx-card bx-takings" aria-labelledby="bx-takings">
            <h2 id="bx-takings">{t.s("earnings-by-source", "Earnings by source")}</h2>
            <p class="bx-note">{t.s("last-6-months", "Last 6 months")}</p>
            <dl class="bx-sources">
                {sources
                    .map(|(key, label, n)| {
                        view! { <div><dt><i data-source=key aria-hidden="true"></i> {label}</dt><dd><bdi>{grouped(n)}</bdi></dd></div> }
                    })}
            </dl>
            {months}
        </section>
    }
}

fn tips(tips: Vec<Tip>) -> impl IntoView + use<> {
    let t = use_t("site");
    let body = if tips.is_empty() {
        view! { <p class="bx-note">{t.s("no-tips-yet", "No tips yet — supporters who tip will show up here.")}</p> }
            .into_any()
    } else {
        view! {
            <ul class="bx-tips">
                {tips
                    .into_iter()
                    .map(|tip| {
                        let someone = || t.s("someone", "Someone").to_owned();
                        let (name, handle, image) = match tip.sender {
                            Some(s) => (s.name.or_else(|| s.handle.clone()).unwrap_or_else(someone), s.handle, s.image),
                            None => (someone(), None, None),
                        };
                        let who = match handle {
                            Some(handle) => view! {
                                <a href=localized(&["/u/", &segment(&handle)].concat()) dir="auto">{name}</a>
                            }
                            .into_any(),
                            None => view! { <span dir="auto">{name}</span> }.into_any(),
                        };
                        view! {
                            <li>
                                <span inner_html=crate::avatar::html(image.as_deref(), "", 36, "bx-face")></span>
                                <span class="bx-tips__who">
                                    {who}
                                    {tip.note.filter(|n| !n.is_empty()).map(|n| view! { <q dir="auto">{n}</q> })}
                                    <small><bdi>{date(&tip.created_at, Day::Medium)}</bdi></small>
                                </span>
                                <strong class="bx-amount"><bdi>{["+", &grouped(tip.amount)].concat()}</bdi></strong>
                            </li>
                        }
                    })
                    .collect_view()}
            </ul>
        }
        .into_any()
    };
    view! {
        <section class="bx-card bx-recent" aria-labelledby="bx-tips">
            <h2 id="bx-tips">{t.s("recent-tips", "Recent tips")}</h2>
            {body}
        </section>
    }
}

/// `PERK_KEYS`, with what each is called.
fn perks() -> [(&'static str, &'static str, Option<&'static str>, Icon); 4] {
    let t = use_t("site");
    [
        (
            "badge",
            t.s("perk-badge", "Supporter badge"),
            Some(t.s("perk-badge-desc", "A badge by their name in your threads")),
            Icon::BadgeCheck,
        ),
        ("posts", t.s("perk-posts", "Supporters-only posts"), None, Icon::Lock),
        ("chat", t.s("perk-chat", "Supporters chat"), None, Icon::MessagesSquare),
        ("early_builds", t.s("perk-early-builds", "Early access to builds"), None, Icon::Rocket),
    ]
}

/// One admission ticket to fill in. With no tier it is the blank the browser copies.
fn admission(tier: Option<&Tier>, at: usize) -> impl IntoView + use<> {
    let t = use_t("site");
    let name = tier.map(|t| t.name.clone()).unwrap_or_else(|| t.s("new-tier-name", "Supporter").to_owned());
    let price = tier.map_or(500, |t| t.price_coins);
    // The number is an element of its own, for the browser to keep in step, wherever the language puts it.
    let (before, after) = t.s("tier-n", "Tier {{n}}").split_once("{{n}}").unwrap_or(("", ""));
    let (before, after) = (before.trim(), after.trim());
    let has = |key: &str| tier.map_or(key == "badge", |t| t.perks.iter().any(|p| p == key));
    let range = t
        .count(
            "tier-price-range",
            "Between {{min}} and {{max}} coin",
            "Between {{min}} and {{max}} coins",
            TIER_PRICE_MAX as usize,
        )
        .replace("{{min}}", &apart(grouped(TIER_PRICE_MIN)))
        .replace("{{max}}", &apart(grouped(TIER_PRICE_MAX)));
    view! {
        <li class="bx-admit" data-id=tier.map(|t| t.id.clone())>
            <fieldset>
                <legend><span dir="auto">{before} " " <bdi data-n>{at + 1}</bdi> " " {after}</span></legend>
                <button type="button" class="bx-remove" data-remove aria-label=t.s("remove-tier", "Remove tier")>
                    {icon(Icon::Trash2, "")}
                </button>
                <label>
                    <span>{t.s("tier-name", "Name")}</span>
                    <input data-slot="input" name="name" maxlength="40" value=name placeholder=t.s("tier-name-ph", "e.g. Supporter") dir="auto"/>
                </label>
                <label>
                    <span>{t.s("tier-price", "Price (coins / 30 days)")}</span>
                    <input
                        data-slot="input"
                        type="number"
                        name="price"
                        min=TIER_PRICE_MIN
                        max=TIER_PRICE_MAX
                        step="50"
                        value=price
                        inputmode="numeric"
                    />
                </label>
                <p class="bx-over" data-range hidden dir="auto" inner_html=isolated(&range)></p>
                <div class="bx-perks" role="group" aria-label=t.s("tier-perks", "Perks")>
                    {perks()
                        .map(|(key, label, said, glyph)| {
                            view! {
                                <label>
                                    <input type="checkbox" name="perk" value=key checked={has(key)}/>
                                    {icon(glyph, "")}
                                    <span>{label} {said.map(|said| view! { <small>{said}</small> })}</span>
                                </label>
                            }
                        })}
                </div>
            </fieldset>
        </li>
    }
}

fn tiers(held: Vec<Tier>) -> impl IntoView + use<> {
    let t = use_t("site");
    let count = held.len();
    view! {
        <section class="bx-tiers" id="tiers" aria-labelledby="bx-tiers">
            <h2 id="bx-tiers">{t.s("membership-tiers", "Membership tiers")}</h2>
            <p class="bx-note">
                {t.s("membership-tiers-desc", "Offer up to three tiers. Supporters pay coins every 30 days to unlock the perks you choose.")}
            </p>
            <form data-tiers novalidate>
                <p class="bx-none" data-none hidden={count > 0}>
                    {t.s("no-tiers-yet", "No tiers yet. Add your first tier to start earning from supporters.")}
                </p>
                <ol class="bx-admits">{held.iter().enumerate().map(|(n, tier)| admission(Some(tier), n)).collect_view()}</ol>
                <div class="bx-run">
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-add
                        disabled={count >= MAX_TIERS}
                    >
                        {icon(Icon::Plus, "")} " " {t.s("add-tier", "Add tier")} " "
                        <bdi><span data-count>{count}</span> "/" {MAX_TIERS}</bdi>
                    </button>
                    <button
                        type="submit"
                        data-slot="button"
                        data-variant="primary"
                        class=Variant::Primary.class(Size::Default)
                        disabled={count == 0}
                    >
                        {t.s("save-tiers", "Save tiers")}
                    </button>
                </div>
                <p
                    class="bx-said"
                    role="status"
                    data-tiers-said
                    data-done=t.s("tiers-saved", "Tiers saved")
                    data-failed=t.s("tiers-save-failed", "Could not save tiers")
                ></p>
            </form>
            <template data-blank>{admission(None, 0)}</template>
        </section>
    }
}

fn signed_out() -> impl IntoView + use<> {
    let t = use_t("c-creator");
    view! {
        <section class="bx-ticket bx-ticket--shut">
            <div class="bx-ticket__main">
                <h2>{t.s("earnings-signed-out", "Sign in to see your earnings")}</h2>
                <p>{t.s("earnings-desc", "Coins you earned from tips, memberships and sales can be redeemed for subscription credit, merch, or a payout.")}</p>
                <a
                    data-slot="button"
                    data-variant="primary"
                    class=Variant::Primary.class(Size::Default)
                    href="/login?callbackURL=%2Fcreate%2Fearnings"
                >
                    {use_t("common").s("sign-in", "Sign in")}
                </a>
            </div>
        </section>
    }
}

/// The money alone, after a request.
pub(super) fn part(_: &Address, answers: &Answers) -> Option<Drawn> {
    let studio: Studio = answers.found(0)?;
    drawn(money(answers.found(1)?, studio.overview.supporter_count, !studio.overview.tiers.is_empty()))
}

pub(super) fn page(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("c-creator");
    let body = if !signed_in() {
        signed_out().into_any()
    } else if early() {
        view! { <Waiting count=3 class="bx-floor" height="14rem"/> }.into_any()
    } else {
        let studio: Studio = answers.found(0)?;
        let o = studio.overview;
        let till: Till = answers.found(1)?;
        view! {
            <div class="bx-floor" data-earnings="/api/rs/earnings">
                <div class="bx-money" data-money>{money(till, o.supporter_count, !o.tiers.is_empty())}</div>
                {takings(o.by_source, o.monthly)}
                {tips(o.recent_tips)}
                {tiers(o.tiers)}
            </div>
        }
        .into_any()
    };
    let head = Head {
        title: "Earnings | RMH Studios".to_owned(),
        description: "Your creator dashboard — views, coins earned, and payouts.".to_owned(),
        path: "/create/earnings".to_owned(),
        noindex: true,
        ..Head::default()
    };
    Some(
        drawn(view! {
            <div data-slot="site-main-column" class="cr-page st-page w-full min-w-0 pb-dock">
                <span hidden data-shell-margin="off" data-shell-wide=""></span>
                <header data-slot="page-header" class="cr-head">
                    <h1 class="cr-title" style=crate::layout::poster(use_t("feed").s("create", "Create"))>{use_t("feed").s("create", "Create")}</h1>
                </header>
                {super::create::studio_tabs("/create/earnings")}
                <div class="cr-body">
                    <h2 class="sr-only">{t.s("earnings", "Creator earnings")}</h2>
                    {body}
                </div>
            </div>
        })?
        .with_head(head),
    )
}
