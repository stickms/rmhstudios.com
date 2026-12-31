//! /wallet (`components/wallet/`): the mint. The balance is the coin struck large, and under it the five drawers:
//! goals, the wheel and the vault, the month's statement, community goals and gifts.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::ledger::{FIELD, button, number, sign_in, submit, tabs};
use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::dates::{Day, Moment};
use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::{EmptyState, Variant};
use crate::viewer::Viewer;

const TABS: [&str; 5] = ["goals", "earn", "statement", "community", "gifts"];
const CUSTOM_MAX: i64 = 1_000_000;
const CSV_MAX_ROWS: i64 = 20_000;

#[derive(Deserialize)]
struct Purse {
    #[serde(default)]
    coins: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    spend_budget: Option<Budget>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Budget {
    monthly_spend_cap: Option<i64>,
    #[serde(default)]
    spent_this_month: i64,
}

#[derive(Deserialize)]
struct Goals {
    #[serde(default)]
    balance: i64,
    goals: Vec<Goal>,
    max: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Goal {
    id: String,
    kind: String,
    title: String,
    target_coins: i64,
    progress: f64,
    projection: Projection,
    eta_date: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Projection {
    status: String,
    days_left: Option<f64>,
    per_day: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wheel {
    segments: Vec<i64>,
    weights: Vec<i64>,
    can_spin: bool,
    today: Option<Spun>,
}

#[derive(Deserialize)]
struct Spun {
    reward: i64,
    segment: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stake {
    principal: i64,
    accrued: i64,
    apr: f64,
    auto_reinvest: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Statement {
    month: String,
    opening_balance: i64,
    closing_balance: i64,
    categories: Vec<Category>,
    net: i64,
    row_count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Category {
    category: String,
    in_total: i64,
    out_total: i64,
    count: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Community {
    goals: Vec<Pot>,
    viewer_is_admin: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pot {
    id: String,
    title: String,
    #[serde(default)]
    description: String,
    unlock: String,
    target_coins: i64,
    raised_coins: i64,
    deadline: String,
    status: String,
    pledgers: i64,
    my_pledge: i64,
    my_refunded: i64,
}

#[derive(Deserialize)]
struct Gifts {
    received: Vec<Received>,
    sent: Vec<Sent>,
}

#[derive(Deserialize)]
struct Party {
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Received {
    id: String,
    item_name: String,
    from: Party,
    unwrapped: bool,
    message: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sent {
    id: String,
    item_name: String,
    price: i64,
    recipient: Option<Party>,
    deliver_at: String,
    status: String,
    unwrapped: bool,
}

fn tab(address: &Address) -> &'static str {
    let asked = address.query("tab");
    TABS.into_iter().find(|tab| Some(*tab) == asked).unwrap_or("goals")
}

/// The last twelve months, this one first, as `2026-12`.
fn months(now: Moment) -> Vec<String> {
    let iso = now.iso();
    let year: i32 = iso.get(..4).and_then(|y| y.parse().ok()).unwrap_or(2026);
    let month: i32 = iso.get(5..7).and_then(|m| m.parse().ok()).unwrap_or(1);
    (0..12)
        .map(|back| {
            let at = year * 12 + month - 1 - back;
            format!("{:04}-{:02}", at.div_euclid(12), at.rem_euclid(12) + 1)
        })
        .collect()
}

fn month(address: &Address) -> String {
    let all = months(Moment::from_ms(now_ms()));
    match address.query("month") {
        Some(asked) if all.iter().any(|m| m == asked) => asked.to_owned(),
        _ => all[0].clone(),
    }
}

pub(super) fn member_asks(address: &Address) -> Vec<String> {
    let mut asks = match tab(address) {
        "earn" => vec!["/api/wheel".to_owned(), "/api/staking".to_owned()],
        "statement" => vec![["/api/coins/statement?month=", &month(address)].concat()],
        "community" => vec!["/api/community-goals".to_owned()],
        "gifts" => vec!["/api/gifts/scheduled".to_owned()],
        _ => vec!["/api/economy/savings-goals".to_owned()],
    };
    asks.push("/api/coins".to_owned());
    asks.push("/api/settings/play-limits".to_owned());
    asks
}

/// The server's clock: only the server draws.
pub(super) fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

fn viewer() -> Viewer {
    use_context::<StoredValue<Viewer>>().map(|v| v.get_value()).unwrap_or_default()
}

fn part_path(address: &Address) -> String {
    match tab(address) {
        "statement" => ["/api/rs/wallet?tab=statement&month=", &month(address)].concat(),
        tab => ["/api/rs/wallet?tab=", tab].concat(),
    }
}

/// What a press changes: the coin, the budget and the open drawer.
fn body(address: &Address, answers: &Answers) -> Option<AnyView> {
    let t = use_t("f-economy-plus");
    let tl = use_t("spending-budget");
    let at = tab(address);
    let tail = if at == "earn" { 2 } else { 1 };
    let coins = answers.found::<Purse>(tail)?.coins;
    // A budget that cannot be read is left out.
    let budget = answers.found::<Limits>(tail + 1).and_then(|l| l.spend_budget);
    let hidden = viewer().risk_hidden;
    let drawer = match at {
        "earn" => earn(answers),
        "statement" => statement(address, answers.found(0)?),
        "community" => community(answers.found(0)?),
        "gifts" => gifts(answers.found(0)?),
        _ => goals(answers.found(0)?),
    };
    let budget = budget.and_then(|b| {
        let cap = b.monthly_spend_cap?;
        let left = (cap - b.spent_this_month).max(0);
        let words = tl.with("left-this-month", "{{left}} of {{cap}} left this month", &[("left", &number(left)), ("cap", &number(cap))]);
        Some(view! {
            <div class="mint-budget">
                <meter aria-label=tl.s("meter-label", "Monthly spending budget") min="0" max=cap value=b.spent_this_month.min(cap)></meter>
                <p>{words.into_owned()}</p>
            </div>
        })
    });
    let names = [
        ("goals", t.s("wallet-tab-goals", "Goals")),
        ("earn", t.s("wallet-tab-earn", "Earn")),
        ("statement", t.s("wallet-tab-statement", "Statement")),
        ("community", t.s("wallet-tab-community", "Community")),
        ("gifts", t.s("wallet-tab-gifts", "Gifts")),
    ];
    Some(
        view! {
            <header class="mint-head">
                <div class="mint-coin" data-coins=coins>
                    <p class="mint-label">{t.s("wallet-balance", "Balance")}</p>
                    <p class="mint-sum" style=format!("--n:{}", number(coins).chars().count())>
                        <bdi>{number(coins)}</bdi>
                    </p>
                    <p class="sr-only">{use_t("c-rmhcoins").s("rmh-coins", "RMH Coins")}</p>
                </div>
                <div class="mint-side">
                    {budget}
                    <a class=button(Variant::Default) href=localized("/store?tab=daily")>{t.s("wallet-link-store", "Store")}</a>
                    {(!hidden).then(|| view! { <a class=button(Variant::Default) href=localized("/predictions")>{t.s("wallet-link-play", "Play & predict")}</a> })}
                </div>
            </header>
            {tabs(t.s("wallet-title", "Wallet"), "/wallet", at, names.to_vec())}
            <div class="mint-drawer">{drawer}</div>
        }
        .into_any(),
    )
}

pub(super) fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-economy-plus");
    let inner = if viewer().user.is_some() {
        view! { <div data-ledger data-part=part_path(address)>{body(address, answers)?}</div> }.into_any()
    } else {
        sign_in(t.s("wallet-signed-out", "Sign in to open your wallet"), "/wallet").into_any()
    };
    drawn(view! {
        <span hidden data-shell-margin="off" data-shell-wide></span>
        <div data-slot="site-main-column" class="lg-page mint-page w-full min-w-0 pb-dock">
            <h1 class="lg-title">{t.s("wallet-title", "Wallet")}</h1>
            {inner}
        </div>
    })
}

pub(super) fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(body(address, answers)?)
}

fn goals(data: Goals) -> AnyView {
    let t = use_t("f-economy-plus");
    let kinds = t;
    let count = data.goals.len();
    let balance = data.balance;
    let rows = data
        .goals
        .into_iter()
        .map(|g| {
            let p = &g.projection;
            let eta = match p.status.as_str() {
                "reached" => t.s("goals-reached", "You have enough for this right now.").to_owned(),
                "stalled" => t
                    .s("goals-stalled-2", "Not enough recent savings to estimate. Earn a little more and check back.")
                    .to_owned(),
                _ => {
                    let days = p.days_left.unwrap_or_default() as usize;
                    let date = g
                        .eta_date
                        .as_deref()
                        .and_then(|d| Moment::read(&[d, "T00:00:00Z"].concat()))
                        .map_or_else(String::new, |d| d.day(Day::Short));
                    t.count(
                        "goals-eta",
                        "About {{days}} day · around {{date}} · +{{perDay}}/day",
                        "About {{days}} days · around {{date}} · +{{perDay}}/day",
                        days,
                    )
                    .replace("{{days}}", &days.to_string())
                    .replace("{{date}}", &date)
                    .replace("{{perDay}}", &number(p.per_day.unwrap_or_default().round() as i64))
                }
            };
            let percent = (g.progress * 100.0).floor() as i64;
            let store = (p.status == "reached" && g.kind != "custom").then(|| {
                let to = if g.kind == "market_cosmetic" { "/store?tab=market" } else { "/store?tab=shop" };
                view! { <a href=localized(to)>{t.s("goals-go-store", "Go to the store")}</a> }
            });
            let remove = t.with("goals-remove-aria", "Remove goal {{title}}", &[("title", &g.title)]).into_owned();
            view! {
                <li class="mint-goal">
                    <span class="mint-ring" style=format!("--p:{percent}")><bdi>{percent}"%"</bdi></span>
                    <div>
                        <p class="lg-name" dir="auto">{g.title}</p>
                        <p><bdi>{number(balance.min(g.target_coins))}" / "{number(g.target_coins)}</bdi></p>
                        <p class="lg-muted">{eta}</p>
                        {store}
                    </div>
                    <button type="button" data-slot="button" class=button(Variant::Ghost) aria-label=remove
                        data-send=["/api/economy/savings-goals/", &g.id].concat() data-method="DELETE"
                        data-fail=t.s("goals-err-delete", "Couldn't remove that goal")>"×"</button>
                </li>
            }
        })
        .collect_view();
    let codes = json!({
        "NO_LISTING": t.s("goals-err-no-listing", "Nobody is selling that on the market right now."),
        "TOO_MANY": t.s("goals-err-too-many", "You have reached the goal limit."),
        "NOT_TRADABLE": t.s("goals-err-not-tradable", "That item cannot be traded."),
    })
    .to_string();
    let form = (count < data.max).then(|| {
        view! {
            <details class="lg-more">
                <summary class=button(Variant::Primary)>{kinds.s("goals-add", "Add a goal")}</summary>
                <form class="lg-form" data-send="/api/economy/savings-goals" data-method="POST" data-codes=codes
                    data-ok=t.s("goals-added", "Goal added") data-fail=t.s("goals-err-generic", "Couldn't save that goal")>
                    <select class=FIELD name="kind" data-kind aria-label=t.s("goals-kind-aria", "What are you saving for?")>
                        <option value="shop_item">{t.s("goals-kind-shop", "A store item")}</option>
                        <option value="market_cosmetic">{t.s("goals-kind-market", "A market item")}</option>
                        <option value="custom">{t.s("goals-kind-custom", "A custom amount")}</option>
                    </select>
                    <div data-for="shop_item">{picker("any", t.s("goals-pick-aria", "Search for an item"))}</div>
                    <div data-for="market_cosmetic" hidden=true>
                        {picker("tradable", t.s("goals-pick-aria", "Search for an item"))}
                        <p class="lg-muted">{t.s("goals-market-note", "The target is the cheapest live listing right now. It does not follow the market afterwards.")}</p>
                    </div>
                    <div data-for="custom" hidden=true class="lg-row">
                        <input class=FIELD name="title" maxlength="80" required=true disabled=true
                            placeholder=t.s("goals-custom-title", "What is it for?") aria-label=t.s("goals-custom-title", "What is it for?")/>
                        <input class=FIELD name="targetCoins" type="number" inputmode="numeric" min="1" max=CUSTOM_MAX step="1" data-int
                            required=true disabled=true placeholder=t.s("goals-custom-amount", "Coins") aria-label=t.s("goals-custom-amount", "Coins")/>
                    </div>
                    {submit(t.s("goals-save", "Save goal"), None)}
                </form>
            </details>
        }
    });
    view! {
        <p class="lg-lead">{t.s("goals-intro-2", "Pick something you want and watch your balance close in on it. Goals never lock your coins. They only show how far away you are.")}</p>
        {(count == 0).then(|| view! { <EmptyState title=t.s("goals-empty-title", "No goals yet") description=t.s("goals-empty-desc", "Set a goal for a store item, a market item, or any amount.")/> })}
        <ul class="mint-goals">{rows}</ul>
        {form}
    }
    .into_any()
}

/// A search of the store's items: what is picked goes into the form as `itemId`.
fn picker(mode: &'static str, label: &'static str) -> impl IntoView {
    let t = use_t("f-economy-plus");
    view! {
        <div class="lg-picker" data-picker=mode data-none=t.s("picker-none", "No items match that search.")>
            <input class=FIELD type="search" maxlength="60" autocomplete="off" aria-label=label
                placeholder=t.s("picker-placeholder", "Search items by name…")/>
            <input type="hidden" name="itemId" required=true/>
            <p class="lg-picked" hidden=true>
                <span></span>
                <button type="button" data-slot="button" class=button(Variant::Ghost) data-unpick>{t.s("picker-change", "Change")}</button>
            </p>
            <ul class="lg-found"></ul>
        </div>
    }
}

fn earn(answers: &Answers) -> AnyView {
    let wheel = (!viewer().risk_hidden).then(|| answers.found::<Wheel>(0).map(wheel)).flatten();
    let stake = answers.found::<Stake>(1).map(vault);
    view! { <div class="mint-earn">{wheel}{stake}</div> }.into_any()
}

/// The coin wheel: its prizes and their chances, and one spin a day.
pub(super) fn wheel_view(segments: Vec<i64>, weights: Vec<i64>, can_spin: bool, won: Option<(i64, usize)>) -> AnyView {
    let t = use_t("f-discovery");
    let total: i64 = weights.iter().sum::<i64>().max(1);
    // Where each segment starts, in parts of a turn of `total`.
    let mut from = 0;
    let mut stops = Vec::new();
    let mut at = Vec::new();
    for (i, weight) in weights.iter().enumerate() {
        let to = from + weight;
        let tone = if i % 2 == 0 { "var(--site-accent)" } else { "var(--site-surface-hover, var(--site-border))" };
        stops.push(format!(
            "{tone} {:.2}% {:.2}%",
            from as f64 * 100.0 / total as f64,
            to as f64 * 100.0 / total as f64
        ));
        at.push((from + to) as f64 * 180.0 / total as f64);
        from = to;
    }
    let turn = won.and_then(|(_, segment)| at.get(segment)).map_or(0.0, |mid| -mid);
    let mut prizes: Vec<(i64, i64)> = Vec::new();
    for (coins, weight) in segments.iter().zip(&weights) {
        match prizes.iter_mut().find(|p| p.0 == *coins) {
            Some(p) => p.1 += weight,
            None => prizes.push((*coins, *weight)),
        }
    }
    let title = match won {
        None => t.s("wheel-title", "The coin wheel").to_owned(),
        Some((reward, _)) => t
            .count("wheel-won", "You won {{formatted}} coin", "You won {{formatted}} coins", reward as usize)
            .replace("{{formatted}}", &number(reward)),
    };
    let line = match won {
        None => t.s("wheel-body", "One spin a day. A hundred spokes, one for each chance in a hundred."),
        Some(_) => t.s("wheel-next-utc", "It turns again at midnight UTC."),
    };
    view! {
        <section class="mint-wheel" aria-labelledby="wheel-title">
            <div class="mint-dial" aria-hidden="true">
                <span class="mint-disc" style=format!("--turn:{turn:.1}deg;background:conic-gradient({})", stops.join(","))></span>
                <span class="mint-needle"></span>
            </div>
            <div>
                <h2 id="wheel-title">{title}</h2>
                <p class="lg-muted">{line}</p>
                {can_spin.then(|| view! {
                    <button type="button" data-slot="button" class=button(Variant::Primary) data-send="/api/wheel/spin" data-method="POST" data-spin
                        data-fail=t.s("wheel-failed", "The spin did not reach us, so it is still yours. Try again.")>
                        {t.s("wheel-spin", "Spin")}
                    </button>
                })}
                <ul class="mint-odds">
                    {prizes.into_iter().map(|(coins, weight)| view! { <li><bdi>{number(coins)}</bdi><span>{format!("{}%", weight * 100 / total)}</span></li> }).collect_view()}
                </ul>
            </div>
        </section>
    }
    .into_any()
}

fn wheel(w: Wheel) -> AnyView {
    wheel_view(w.segments, w.weights, w.can_spin, w.today.map(|s| (s.reward, s.segment)))
}

fn vault(stake: Stake) -> AnyView {
    let t = use_t("feed");
    let apr = stake.apr * 100.0;
    let amount = t.s("amount-placeholder", "Amount");
    view! {
        <section class="mint-vault" aria-labelledby="vault-title">
            <h2 id="vault-title">{t.s("coin-vault", "Coin vault")}</h2>
            <p class="lg-muted">{format!("{apr:.0}% APR")}</p>
            <p class="mint-sum mint-sum-small"><bdi>{number(stake.principal)}</bdi></p>
            <form class="lg-form lg-row" data-send="/api/staking/deposit" data-method="POST">
                <input class=FIELD name="amount" type="number" inputmode="numeric" min="1" step="1" data-int required=true
                    placeholder=amount aria-label=t.s("coins-aria-label", "Coins to stake or unstake")/>
                {submit(t.s("stake", "Stake"), None)}
                <button type="button" data-slot="button" class=button(Variant::Default) disabled=true
                    data-send="/api/staking/withdraw" data-method="POST" data-from="amount" data-most=stake.principal>
                    {t.s("unstake", "Unstake")}
                </button>
            </form>
            <button type="button" role="switch" class="lg-switch" aria-checked=if stake.auto_reinvest { "true" } else { "false" }
                data-send="/api/staking/settings" data-method="POST" data-body=json!({"autoReinvest": !stake.auto_reinvest}).to_string()>
                <span>{t.s("auto-reinvest", "Auto-reinvest")}</span><small>{t.s("auto-reinvest-hint", "Interest compounds into your stake daily")}</small>
            </button>
            {(stake.accrued > 0).then(|| view! {
                <button type="button" data-slot="button" class=button(Variant::Default) data-send="/api/staking/withdraw" data-method="POST" data-body=r#"{"amount":0}"#>
                    {t.with("claim-interest", "Claim {{accrued}} interest", &[("accrued", &number(stake.accrued))]).into_owned()}
                </button>
            })}
        </section>
    }
    .into_any()
}

fn statement(address: &Address, data: Statement) -> AnyView {
    let t = use_t("f-economy-plus");
    let asked = month(address);
    let name =
        |m: &str| Moment::read(&[m, "-01T00:00:00Z"].concat()).map_or_else(|| m.to_owned(), |d| d.day(Day::Month));
    let options = months(Moment::from_ms(now_ms()))
        .into_iter()
        .map(|m| view! { <option value=m.clone() selected={m == asked}>{name(&m)}</option> })
        .collect_view();
    let signed = |n: i64| if n > 0 { ["+", &number(n)].concat() } else { number(n) };
    let rows = data
        .categories
        .into_iter()
        .map(|c| {
            let (label, hint) = match c.category.as_str() {
                "earned" => (t.s("stmt-earned", "Earned"), t.s("stmt-earned-hint", "Rewards, quests, market sales, refunds")),
                "spent" => (t.s("stmt-spent", "Spent"), t.s("stmt-spent-hint", "Shop, memberships, fees")),
                "gifted" => (t.s("stmt-gifted", "Gifted"), t.s("stmt-gifted-hint", "Tips, gifts and pledges, given and received")),
                _ => (t.s("stmt-staked", "Staked"), t.s("stmt-staked-hint", "Stakes placed and payouts returned")),
            };
            view! {
                <tr><th scope="row">{label}<small>{hint}</small></th>
                    <td><bdi>{number(c.in_total)}</bdi></td><td><bdi>{number(c.out_total)}</bdi></td><td><bdi>{number(c.count)}</bdi></td></tr>
            }
        })
        .collect_view();
    view! {
        <div class="lg-row">
            <label for="stmt-month">{t.s("stmt-month", "Statement month")}</label>
            <select id="stmt-month" class=FIELD data-go=localized("/wallet?tab=statement&month=")>{options}</select>
            <a class=button(Variant::Default) href=format!("/api/coins/statement?month={}&format=csv", data.month) download="">{t.s("stmt-download", "Download CSV")}</a>
        </div>
        <dl class="mint-balances">
            <div><dt>{t.s("stmt-opening", "Opening balance")}</dt><dd><bdi>{number(data.opening_balance)}</bdi></dd></div>
            <div><dt>{t.s("stmt-closing", "Closing balance")}</dt><dd><bdi>{number(data.closing_balance)}</bdi></dd></div>
        </dl>
        <div class="lg-scroll">
            <table class="lg-table">
                <caption class="sr-only">{t.s("stmt-table-caption", "Coin movement by category")}</caption>
                <thead><tr>
                    <th scope="col">{t.s("stmt-col-category", "Category")}</th><th scope="col">{t.s("stmt-col-in", "In")}</th>
                    <th scope="col">{t.s("stmt-col-out", "Out")}</th><th scope="col">{t.s("stmt-col-count", "Entries")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
                <tfoot><tr><th scope="row">{t.s("stmt-total", "Net change")}</th><td colspan="3"><bdi>{signed(data.net)}</bdi></td></tr></tfoot>
            </table>
        </div>
        {(data.row_count > CSV_MAX_ROWS).then(|| view! {
            <p>{t.count("stmt-truncated", "This month has more than {{max}} entry; the CSV contains the first {{max}}.", "This month has more than {{max}} entries; the CSV contains the first {{max}}.", CSV_MAX_ROWS as usize).replace("{{max}}", &number(CSV_MAX_ROWS))}</p>
        })}
        <p class="lg-muted">{t.s("stmt-note", "Months run from the 1st at 00:00 UTC. The opening balance is the closing balance less the month’s net change.")}</p>
    }
    .into_any()
}

fn community(data: Community) -> AnyView {
    let t = use_t("f-economy-plus");
    let admin = data.viewer_is_admin;
    let now = now_ms();
    let empty = data.goals.is_empty();
    let cards = data.goals.into_iter().map(|g| pot(g, admin, now)).collect_view();
    let create = admin.then(|| {
        view! {
            <details class="lg-more">
                <summary class=button(Variant::Default)>{t.s("cg-new", "New community goal")}</summary>
                <p class="lg-muted">{t.s("cg-create-desc", "Members pledge coins toward it. If the target is not met by the deadline, every pledge is refunded.")}</p>
                <form class="lg-form" data-send="/api/community-goals" data-method="POST"
                    data-codes=json!({"BAD_DEADLINE": t.s("cg-err-deadline", "The deadline must be between 1 hour and 1 year away.")}).to_string()
                    data-ok=t.s("cg-created", "Goal opened") data-fail=t.s("cg-err-create", "Couldn't open that goal")>
                    <input class=FIELD name="title" minlength="3" maxlength="120" required=true placeholder=t.s("cg-f-title", "Title") aria-label=t.s("cg-f-title", "Title")/>
                    <input class=FIELD name="unlock" minlength="2" maxlength="160" required=true placeholder=t.s("cg-f-unlock", "What it unlocks") aria-label=t.s("cg-f-unlock", "What it unlocks")/>
                    <textarea class=FIELD name="description" maxlength="600" rows="3" placeholder=t.s("cg-f-desc", "Description (optional)") aria-label=t.s("cg-f-desc", "Description (optional)")></textarea>
                    <input class=FIELD name="targetCoins" type="number" inputmode="numeric" min="100" max="10000000" data-int required=true placeholder=t.s("cg-f-target", "Target (coins)") aria-label=t.s("cg-f-target", "Target (coins)")/>
                    <label class="lg-label">{t.s("cg-f-deadline", "Deadline")}<input class=FIELD name="deadline" type="datetime-local" data-iso required=true/></label>
                    {submit(t.s("cg-open", "Open goal"), None)}
                </form>
            </details>
        }
    });
    view! {
        <p class="lg-lead">{t.s("cg-intro", "Pool coins with everyone toward something for the whole site. All or nothing: if a goal misses its deadline, every pledge is refunded in full.")}</p>
        {create}
        {empty.then(|| view! { <EmptyState title=t.s("cg-empty-title", "No community goals right now") description=t.s("cg-empty-desc", "When a goal opens, you will be able to pledge coins toward it here.")/> })}
        <ul class="mint-pots">{cards}</ul>
    }
    .into_any()
}

fn pot(g: Pot, admin: bool, now: i64) -> impl IntoView + use<> {
    let t = use_t("f-economy-plus");
    let remaining = (g.target_coins - g.raised_coins).max(0);
    let deadline = Moment::read(&g.deadline);
    let open = g.status == "OPEN" && deadline.is_some_and(|d| d.ms() > now) && remaining > 0;
    let percent = (g.raised_coins * 100 / g.target_coins.max(1)).min(100);
    let status = match g.status.as_str() {
        "OPEN" => t.s("cg-status-open", "Open"),
        "FUNDED" => t.s("cg-status-funded", "Funded"),
        "FULFILLED" => t.s("cg-status-fulfilled", "Delivered"),
        _ => t.s("cg-status-refunded", "Refunded"),
    };
    let counted = |key: &str, one: &'static str, other: &'static str, n: i64| {
        t.count(key, one, other, n as usize).replace("{{n}}", &number(n)).replace("{{count}}", &number(n))
    };
    let pledgers = counted("cg-pledgers", "{{n}} pledger", "{{n}} pledgers", g.pledgers);
    let ends = (g.status == "OPEN")
        .then(|| deadline.map(|d| d.day(Day::Medium)))
        .flatten()
        .map(|d| t.with("cg-deadline", "ends {{date}}", &[("date", &d)]).into_owned());
    let base = ["/api/community-goals/", &g.id].concat();
    let codes = json!({
        "INSUFFICIENT_COINS": t.s("cg-err-coins", "Not enough coins"),
        "EXCEEDS_REMAINING": t.s("cg-err-remaining", "That is more than the goal still needs ({{remaining}})."),
        "CLOSED": t.s("cg-err-closed", "This goal is no longer taking pledges."),
    })
    .to_string();
    let form = open.then(|| {
        let chips = [50, 250].into_iter().filter(|v| *v <= remaining).chain([remaining]).map(|v| {
            let label = if v == remaining { t.s("cg-rest", "Fund the rest").to_owned() } else { number(v) };
            view! { <button type="button" data-slot="button" class=button(Variant::Default) data-fill="coins" data-value=v>{label}</button> }
        }).collect_view();
        view! {
            <form class="lg-form lg-row" data-send=[&base, "/pledge"].concat() data-method="POST" data-idem data-codes=codes
                data-ok=t.s("cg-pledge-ok", "Pledged. Thank you!") data-flag="funded" data-flag-ok=t.s("cg-pledge-funded-2", "Pledged, and that fully funds the goal.")
                data-fail=t.s("cg-err-generic", "Couldn't pledge right now")>
                <input class=FIELD name="coins" type="number" inputmode="numeric" min="1" max=remaining step="1" data-int required=true
                    placeholder=t.s("cg-amount", "Coins") aria-label=t.with("cg-amount-aria", "Coins to pledge to {{title}}", &[("title", &g.title)]).into_owned()/>
                {chips}
                {submit(t.s("cg-pledge", "Pledge"), Some(t.s("cg-pledge-priced", "Pledge {{n}}")))}
            </form>
        }
    });
    let manage = (admin && (g.status == "OPEN" || g.status == "FUNDED")).then(|| {
        let fulfil = (g.status == "FUNDED").then(|| view! {
            <button type="button" data-slot="button" class=button(Variant::Default) data-send=[&base, "/admin"].concat() data-method="POST" data-body=r#"{"action":"fulfil"}"#
                data-confirm=t.s("cg-fulfil-title", "Mark as delivered?") data-confirm-desc=t.s("cg-fulfil-desc", "Pledgers will be told the unlock has shipped.")
                data-confirm-label=t.s("cg-fulfil", "Mark delivered") data-fail=t.s("cg-err-admin", "Couldn't update the goal")>{t.s("cg-fulfil", "Mark delivered")}</button>
        });
        view! {
            <div class="lg-row">
                {fulfil}
                <button type="button" data-slot="button" class=button(Variant::Danger) data-send=[&base, "/admin"].concat() data-method="POST" data-body=r#"{"action":"cancel"}"#
                    data-confirm=t.s("cg-cancel-title", "Cancel and refund?") data-confirm-desc=t.s("cg-cancel-desc", "Every pledge is returned to its member. This cannot be undone.")
                    data-confirm-label=t.s("cg-cancel-confirm", "Cancel and refund") data-danger data-fail=t.s("cg-err-admin", "Couldn't update the goal")>
                    {t.s("cg-cancel", "Cancel and refund")}
                </button>
            </div>
        }
    });
    let note = match g.status.as_str() {
        "FUNDED" => {
            Some(t.s("cg-funded-note-2", "Funded. The team is building it. You will be notified when it ships."))
        }
        "REFUNDING" | "REFUNDED" => {
            Some(t.s("cg-missed-note", "This goal did not go ahead. Every pledge is returned in full."))
        }
        _ => None,
    };
    view! {
        <li class="mint-pot">
            <header><h2 dir="auto">{g.title.clone()}</h2><span class="lg-tag">{status}</span></header>
            {(!g.description.is_empty()).then(|| view! { <p dir="auto">{g.description}</p> })}
            <p dir="auto">{t.with("cg-unlocks", "Unlocks: {{unlock}}", &[("unlock", &g.unlock)]).into_owned()}</p>
            <div class="lg-bar" role="progressbar" aria-valuemin="0" aria-valuemax=g.target_coins aria-valuenow=g.raised_coins.min(g.target_coins) aria-label=g.title.clone() style=format!("--p:{percent}")></div>
            <p><bdi>{format!("{} / {} ({percent}%)", number(g.raised_coins), number(g.target_coins))}</bdi></p>
            <p class="lg-muted">{pledgers}{ends.map(|e| format!(" · {e}"))}</p>
            {(g.my_pledge > 0).then(|| view! { <p>{counted("cg-mine", "Your pledge: {{n}} coin", "Your pledge: {{n}} coins", g.my_pledge)}</p> })}
            {(g.my_refunded > 0).then(|| view! { <p>{counted("cg-refunded", "Refunded to you: {{n}} coin", "Refunded to you: {{n}} coins", g.my_refunded)}</p> })}
            {note.map(|n| view! { <p class="lg-muted">{n}</p> })}
            {form}
            {manage}
        </li>
    }
}

fn who(party: Option<&Party>) -> String {
    match party {
        Some(p) => match (&p.handle, &p.name) {
            (Some(handle), _) => ["@", handle].concat(),
            (None, Some(name)) => name.clone(),
            _ => "–".to_owned(),
        },
        None => "–".to_owned(),
    }
}

fn gifts(data: Gifts) -> AnyView {
    let t = use_t("f-economy-plus");
    let g = use_t("f-gifting");
    let none = data.received.is_empty();
    let mut received = data.received;
    received.sort_by_key(|r| r.unwrapped);
    let inbox = received
        .into_iter()
        .map(|r| {
            let from = who(Some(&r.from));
            if r.unwrapped {
                let note = r.message.filter(|m| !m.is_empty()).map(|m| format!(" · “{m}”")).unwrap_or_default();
                view! {
                    <li class="mint-gift">
                        <div><p class="lg-name" dir="auto">{r.item_name}</p>
                            <p class="lg-muted" dir="auto">{t.with("gifts-from", "From {{name}}", &[("name", &from)]).into_owned()}{note}</p></div>
                    </li>
                }
                .into_any()
            } else {
                view! {
                    <li class="mint-gift mint-wrapped">
                        <p dir="auto">{t.with("gifts-wrapped", "A wrapped gift from {{name}}", &[("name", &from)]).into_owned()}</p>
                        <button type="button" data-slot="button" class=button(Variant::Primary) data-send=["/api/gifts/scheduled/", &r.id, "/unwrap"].concat() data-method="POST"
                            data-ok=t.s("gifts-added-2", "It is in your inventory. Equip it from the shop.") data-fail=t.s("gifts-unwrap-err", "Couldn't open that gift")>
                            {t.s("gifts-unwrap", "Unwrap")}
                        </button>
                    </li>
                }
                .into_any()
            }
        })
        .collect_view();
    let none_sent = data.sent.is_empty();
    let sent = data
        .sent
        .into_iter()
        .map(|s| {
            let status = match s.status.as_str() {
                "SCHEDULED" => t.s("gifts-st-scheduled", "Scheduled"),
                "DELIVERED" if s.unwrapped => t.s("gifts-st-opened", "Opened"),
                "DELIVERED" => t.s("gifts-st-delivered", "Delivered"),
                "CANCELLED" => t.s("gifts-st-cancelled", "Cancelled"),
                _ => t.s("gifts-st-refunded", "Refunded"),
            };
            let day = Moment::read(&s.deliver_at).map_or_else(String::new, |d| d.day(Day::Medium));
            let cancel = (s.status == "SCHEDULED").then(|| view! {
                <button type="button" data-slot="button" class=button(Variant::Default) data-send=["/api/gifts/scheduled/", &s.id].concat() data-method="DELETE"
                    data-ok=t.s("gifts-cancelled-2", "Gift cancelled. Coins refunded") data-fail=t.s("gifts-cancel-err", "Couldn't cancel that gift") data-reread>
                    {t.s("gifts-cancel", "Cancel")}
                </button>
            });
            view! {
                <li class="mint-gift">
                    <div><p class="lg-name" dir="auto">{s.item_name}" → "{who(s.recipient.as_ref())}</p>
                        <p class="lg-muted"><time datetime=s.deliver_at.clone() data-when>{day}</time>" · "<bdi>{number(s.price)}</bdi></p></div>
                    <span class="lg-tag">{status}</span>
                    {cancel}
                </li>
            }
        })
        .collect_view();
    let codes = json!({
        "INSUFFICIENT_COINS": t.s("send-err-coins", "Not enough coins"),
        "NO_SUCH_MEMBER": t.s("send-err-member", "We could not find that member."),
        "SELF": t.s("send-err-self", "You cannot gift yourself."),
        "BLOCKED": t.s("send-err-blocked", "You cannot send a gift to that member."),
        "RECIPIENT_OWNS": t.s("send-err-owns", "They already own that item."),
        "DUPLICATE": t.s("send-err-dup", "They already have that gift on the way."),
        "BAD_DATE": t.s("send-err-date", "Pick a time at least 5 minutes from now, and within a year."),
        "TOO_MANY": t.s("send-err-many", "You have too many gifts waiting to be delivered."),
        "NOT_GIFTABLE": t.s("send-err-ungiftable", "That item cannot be gifted."),
    })
    .to_string();
    view! {
        <div class="mint-gifts">
            <section>
                <h2>{t.s("gifts-for-you", "Gifts for you")}</h2>
                {none.then(|| view! { <EmptyState title=t.s("gifts-none-title", "Nothing waiting for you") description=t.s("gifts-none-desc", "When someone schedules a gift for you, it arrives here wrapped.")/> })}
                <ul>{inbox}</ul>
            </section>
            <section>
                <h2>{t.s("gifts-send", "Send a gift")}</h2>
                <form class="lg-form" data-send="/api/gifts/scheduled" data-method="POST" data-idem data-codes=codes
                    data-ok=t.s("send-ok", "Gift scheduled") data-fail=t.s("send-err-generic", "Couldn't schedule that gift")>
                    {picker("giftable", t.s("send-pick-aria", "Search for an item to gift"))}
                    <input class=FIELD name="recipient" maxlength="40" required=true autocomplete="off" placeholder=t.s("send-recipient", "Their @handle") aria-label=t.s("send-recipient", "Their @handle")/>
                    <label class="lg-label">{t.s("send-when", "Arrives on")}<input class=FIELD name="deliverAt" type="datetime-local" data-iso required=true/></label>
                    <button type="button" data-slot="button" class=button(Variant::Ghost) data-birthday="deliverAt" data-fail=g.s("birthday-gift-none", "They haven't shared a birthday")>
                        {g.s("birthday-gift-use", "Use their birthday")}
                    </button>
                    <textarea class=FIELD name="message" maxlength="200" rows="2" placeholder=t.s("send-message", "A note for the card (optional)") aria-label=t.s("send-message", "A note for the card (optional)")></textarea>
                    <p class="lg-muted">{t.s("send-note", "You pay now. If you cancel before it arrives, you are refunded in full.")}</p>
                    {submit(t.s("send-submit", "Send gift"), Some(t.s("send-submit-price-n", "Send for {{n}} coins")))}
                </form>
                <ul class="mint-links">
                    <li><a href=localized("/advent")>{g.s("links-advent", "Advent calendar: a free door every day in December")}</a></li>
                    <li><a href=localized("/exchange")>{g.s("links-exchange", "Gift and mixtape exchanges with friends")}</a></li>
                </ul>
            </section>
            <section>
                <h2>{t.s("gifts-sent", "Gifts you scheduled")}</h2>
                {none_sent.then(|| view! { <p class="lg-muted">{t.s("gifts-sent-none", "You have not scheduled any gifts yet.")}</p> })}
                <ul>{sent}</ul>
            </section>
        </div>
    }
    .into_any()
}
