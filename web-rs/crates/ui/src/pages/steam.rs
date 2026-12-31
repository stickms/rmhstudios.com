//! The games' own frame (`components/steam/SteamShell.tsx`) and the pages kept in it: the store's points shop,
//! marketplace and membership, the community market and trade offers, and a game's updates. React's look, from its own
//! sheet (`components/steam/steam.css`); `browser/steam.rs` does what they do.
//!
//! An action sends one request and draws the page again from the server: nothing is counted here.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Answers, Drawn, Head, drawn};
use crate::address::{Address, href};
use crate::calc::html::esc;
use crate::calc::trade::grouped;
use crate::dates::{Day, Moment};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::viewer::{User, use_user};

/// The member's offers, asked for on every page of the frame: how many wait for them is in its bar.
pub const TRADES: &str = "/api/games/trades";

pub(super) const SITE: &str = "https://rmhstudios.com";

pub(super) fn login(back: &str) -> String {
    href("/login", &[("callbackURL", Some(back))])
}

/// `count` of something, for a key written with `{{n}}`.
pub(super) fn counted(t: T, key: &str, one: &'static str, other: &'static str, n: i64) -> String {
    t.count(key, one, other, n.unsigned_abs() as usize).replace("{{n}}", &n.to_string())
}

pub(super) fn profile(handle: Option<&str>, id: &str) -> String {
    format!("/games/profile/{}", handle.unwrap_or(id))
}

pub(super) fn avatar(image: Option<&str>, name: &str) -> AnyView {
    match image.filter(|i| !i.is_empty()) {
        Some(src) => {
            view! { <img class="stm-avatar" src=src.to_owned() alt="" width="32" height="32" loading="lazy" /> }
                .into_any()
        }
        None => {
            let initial: String = name.chars().take(1).flat_map(char::to_uppercase).collect();
            view! { <span class="stm-avatar stm-avatar-fallback" aria-hidden="true">{initial}</span> }.into_any()
        }
    }
}

fn coin() -> impl IntoView {
    view! {
        <svg class="h-4 w-4" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
            <circle cx="8" cy="8" r="7" fill="#F5A623" stroke="#D4920B" stroke-width="1"></circle>
            <text x="8" y="11.5" text-anchor="middle" fill="#8B6914" font-size="9" font-weight="bold" font-family="sans-serif">
                "R"
            </text>
        </svg>
    }
}

/// How many offers wait for the reader. Nothing when it could not be asked.
pub(super) fn waiting(answers: &Answers, at: usize) -> usize {
    answers.found::<Trades>(at).map_or(0, |trades| trades.incoming.len())
}

fn badge(t: T, n: usize) -> Option<impl IntoView> {
    let said = t.s("steam-pending-trades", "Pending trade offers: {{n}}").replace("{{n}}", &n.to_string());
    let short = if n > 9 { "9+".to_owned() } else { n.to_string() };
    (n > 0).then(|| view! { <span class="stm-nav-badge" role="status" aria-label=said>{short}</span> })
}

/// The whole frame: `tab` is which of the bar's four the address belongs to.
pub(super) fn shell(path: &str, tab: &'static str, pending: usize, body: AnyView) -> AnyView {
    let t = use_t("games-hub");
    let user = use_user();
    let items = [
        ("store", "/games/store", t.s("steam-nav-store", "Store")),
        ("library", "/games", t.s("steam-nav-library", "Library")),
        ("community", "/games/market", t.s("steam-nav-community", "Community")),
        ("arcade", "/arcade", t.s("steam-nav-arcade", "Arcade")),
    ];
    let links = || {
        items
            .iter()
            .map(|(id, to, label)| {
                let on = *id == tab;
                view! {
                    <a href=*to data-tab-current=on.then_some("true") aria-current=(on && path.starts_with(to)).then_some("page")>
                        {*label}
                        {(*id == "community").then(|| badge(t, pending))}
                    </a>
                }
            })
            .collect_view()
    };
    let name = |user: &User| user.name.clone().or_else(|| user.handle.clone()).unwrap_or_default();
    let me = |class: Option<&'static str>| match &user {
        Some(user) => {
            let name = name(user);
            view! {
                <a href=profile(user.handle.as_deref(), &user.id) class=class>
                    {avatar(user.image.as_deref(), &name)}
                    <span>{name.clone()}</span>
                </a>
            }
            .into_any()
        }
        None => view! { <a href=login(path)>{t.s("steam-sign-in", "Sign in")}</a> }.into_any(),
    };
    let logo = || {
        view! {
            <img src="/favicon.svg" alt="" width="36" height="36" />
            <span>"RMH Studios"</span>
        }
    };
    let main = t.s("steam-nav", "Main");
    let shut = t.s("steam-menu-close", "Close menu");
    view! {
        <div class="steam" data-steam="">
            <header class="stm-topbar">
                <button type="button" class="stm-burger" data-burger="" aria-expanded="false" aria-controls="stm-drawer" aria-label=t.s("steam-menu", "Menu")>
                    {icon(Icon::Menu, "")}
                </button>
                <a href="/" class="stm-logo" aria-label=t.s("steam-home", "RMH Studios home")>{logo()}</a>
                <nav class="stm-nav" aria-label=main>{links()}</nav>
                <div class="stm-user">{me(None)}</div>
                <div id="stm-drawer" class="stm-drawer" data-open="false" inert="">
                    <button type="button" class="stm-drawer-backdrop" tabindex="-1" data-shut="" aria-label=shut></button>
                    <nav class="stm-drawer-panel" aria-label=main>
                        <div class="stm-drawer-head">
                            <a href="/" class="stm-logo">{logo()}</a>
                            <button type="button" class="stm-burger" data-shut="" aria-label=shut>{icon(Icon::X, "")}</button>
                        </div>
                        {links()}
                        <hr />
                        {me(Some("stm-drawer-user"))}
                        <a href="/settings/privacy">{t.s("steam-playtime-settings", "Playtime settings")}</a>
                        <a href="/messages">{t.s("steam-friends-chat", "Friends & Chat")}</a>
                    </nav>
                </div>
            </header>
            <div class="stm-body">{body}</div>
            <footer class="stm-bottombar">
                <a href="/create/builds">{icon(Icon::Plus, "")}{t.s("steam-add-game", "Add a Game")}</a>
                <a href="/settings/privacy">{icon(Icon::Settings, "")}{t.s("steam-playtime-settings", "Playtime settings")}</a>
                <a href="/messages">{icon(Icon::MessageSquare, "")}{t.s("steam-friends-chat", "Friends & Chat")}</a>
            </footer>
        </div>
    }
    .into_any()
}

fn store_nav(path: &str) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    let links = [
        ("/games/store", t.s("steam-store-nav-catalog", "Games and apps")),
        ("/games/shop", t.s("steam-store-nav-shop", "Points shop")),
        ("/games/marketplace", t.s("steam-store-nav-market", "Marketplace")),
        ("/games/membership", t.s("steam-store-nav-membership", "Membership")),
    ]
    .map(|(to, label)| view! { <a href=to aria-current=(to == path).then_some("page")>{label}</a> })
    .collect_view();
    let search = t.s("steam-search-store", "Search the store");
    view! {
        <div class="stm-storebar">
            <div class="stm-storebar-in">
                <nav class="stm-storebar-links" aria-label=t.s("steam-nav-store", "Store")>{links}</nav>
                <form class="stm-storebar-search" role="search" action="/games/store">
                    <label>
                        <span class="stm-sr">{search}</span>
                        <input type="search" name="q" class="field-bare" placeholder=search />
                    </label>
                    <button type="submit" aria-label=t.s("steam-search-go", "Search")>{icon(Icon::Search, "")}</button>
                </form>
            </div>
        </div>
    }
}

pub(super) fn community_nav(path: &str, pending: usize) -> impl IntoView + use<> {
    let t = use_t("games-hub");
    let here = |to: &str| (to == path).then_some("page");
    view! {
        <nav class="stm-subnav" aria-label=t.s("steam-community-nav", "Community")>
            <a href="/games/inventory" aria-current=here("/games/inventory")>{t.s("steam-inventory", "Inventory")}</a>
            <a href="/games/trades" aria-current=here("/games/trades")>
                {t.s("steam-trades", "Trade Offers")}
                {badge(t, pending)}
            </a>
            <a href="/games/market" aria-current=here("/games/market")>{t.s("steam-market", "Community Market")}</a>
            <a href="/communities">{t.s("steam-nav-communities", "Communities")}</a>
        </nav>
    }
}

/// The words for a refusal's code, read by the browser. The empty code is everything else.
pub(super) fn refusals(list: &[(&'static str, &'static str)]) -> impl IntoView + use<> {
    let list = list.iter().map(|(code, text)| view! { <li data-code=*code>{*text}</li> }).collect_view();
    view! { <ul hidden="" data-refusals="">{list}</ul> }
}

pub(super) fn hidden_head(title: &str, description: &str, path: &str) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: path.to_owned(),
        hidden: true,
        ..Head::default()
    }
}

// ─── Points shop ─────────────────────────────────────────────────────────────

/// `KIND_ORDER` and `KIND_LABELS` (`lib/shop/`).
const KINDS: [(&str, &str); 8] = [
    ("NAME_COLOR", "Name Colors"),
    ("AVATAR_FRAME", "Avatar Frames"),
    ("BADGE", "Badges"),
    ("POST_FLAIR", "Post Flair"),
    ("BANNER", "Profile Banners"),
    ("PET", "Pets"),
    ("THEME", "Profile Themes"),
    ("SITE_THEME", "Site Themes"),
];
const RARITIES: [(&str, &str); 7] = [
    ("common", "#9ca3af"),
    ("uncommon", "#22c55e"),
    ("rare", "#3b82f6"),
    ("epic", "#a855f7"),
    ("legendary", "#f59e0b"),
    ("mythic", "#ec4899"),
    ("exotic", "#06b6d4"),
];

fn rarity(name: &str) -> (usize, &'static str) {
    RARITIES.iter().enumerate().find(|(_, r)| r.0 == name).map_or((0, RARITIES[0].1), |(at, r)| (at, r.1))
}

#[derive(Default, Deserialize)]
struct Look {
    emoji: Option<String>,
    color: Option<String>,
    gradient: Option<String>,
}

fn swatch(look: &Look) -> AnyView {
    if let Some(emoji) = look.emoji.clone().filter(|e| !e.is_empty()) {
        return view! { <span class="stm-shop-swatch" aria-hidden="true">{emoji}</span> }.into_any();
    }
    let ground = look.gradient.as_deref().or(look.color.as_deref()).unwrap_or("var(--stm-web-bg-2)");
    let style = format!("background:{ground}");
    view! { <span class="stm-shop-swatch" aria-hidden="true" style=style></span> }.into_any()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shop {
    coins: f64,
    items: Vec<Good>,
    signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Good {
    id: String,
    kind: String,
    name: String,
    description: String,
    price: i64,
    rarity: String,
    #[serde(default)]
    data: Look,
    requires_tier: Option<String>,
    owned: bool,
    equipped: bool,
}

pub fn shop(_: &Address, answers: &Answers) -> Option<Drawn> {
    const PATH: &str = "/games/shop";
    let mut shop: Shop = answers.found(0)?;
    if use_user().is_some() && !shop.signed_in {
        return None;
    }
    let t = use_t("games-hub");
    shop.items.sort_by_key(|item| (rarity(&item.rarity).0, item.price));
    let (coins, signed) = (shop.coins as i64, shop.signed_in);
    let chips = KINDS
        .iter()
        .enumerate()
        .map(|(at, (kind, label))| {
            let class = if at == 0 { "stm-btn stm-btn-blue" } else { "stm-btn stm-btn-ghost" };
            view! {
                <button type="button" class=class aria-pressed=if at == 0 { "true" } else { "false" } data-act="kind" data-kind=*kind>
                    {*label}
                </button>
            }
        })
        .collect_view();
    let failed = t.s("steam-shop-failed", "That purchase did not go through.");
    let unequipped = t.s("steam-shop-equip-failed", "Could not change what is equipped.");
    let panels = KINDS
        .iter()
        .enumerate()
        .map(|(at, (kind, _))| {
            let goods: Vec<&Good> = shop.items.iter().filter(|i| i.kind == *kind).collect();
            let body = if goods.is_empty() {
                view! { <p class="stm-muted">{t.s("steam-shop-empty", "Nothing in this category yet.")}</p> }.into_any()
            } else {
                let list = goods
                    .into_iter()
                    .map(|item| {
                        let act = if !signed {
                            view! { <a class="stm-btn stm-btn-blue" href=login(PATH)>{t.s("steam-shop-signin", "Sign in to buy")}</a> }.into_any()
                        } else if item.owned {
                            let on = item.equipped;
                            let class = if on { "stm-btn stm-btn-blue" } else { "stm-btn stm-btn-ghost" };
                            let label = if on { t.s("steam-shop-equipped", "Equipped") } else { t.s("steam-shop-equip", "Equip") };
                            view! {
                                <button type="button" class=class data-act="equip" data-id=item.id.clone() data-on=if on { "false" } else { "true" } data-failed=unequipped>
                                    {label}
                                </button>
                            }
                            .into_any()
                        } else {
                            let label = t
                                .count("steam-shop-buy-aria", "Buy {{name}} for {{price}} coin", "Buy {{name}} for {{price}} coins", item.price.unsigned_abs() as usize)
                                .replace("{{name}}", &item.name)
                                .replace("{{price}}", &item.price.to_string());
                            let done = t.s("steam-shop-bought", "Purchased {{name}}").replace("{{name}}", &item.name);
                            view! {
                                <button type="button" class="stm-btn stm-btn-blue" disabled=coins < item.price aria-label=label data-act="buy" data-id=item.id.clone() data-done=done data-failed=failed>
                                    {coin()} " " {item.price}
                                </button>
                            }
                            .into_any()
                        };
                        let plan = item.requires_tier.as_ref().map(|tier| {
                            [" · ", &t.s("steam-shop-plan", "{{tier}} plan").replace("{{tier}}", tier)].concat()
                        });
                        view! {
                            <li class="stm-web-card stm-shop-item" style=format!("border-top:2px solid {}", rarity(&item.rarity).1)>
                                {swatch(&item.data)}
                                <div class="stm-shop-body">
                                    <p class="stm-shop-name">{item.name.clone()}</p>
                                    <p class="stm-muted stm-shop-meta">{item.rarity.clone()}{plan}</p>
                                    <p class="stm-muted stm-shop-desc">{item.description.clone()}</p>
                                </div>
                                <div class="stm-shop-act">{act}</div>
                            </li>
                        }
                    })
                    .collect_view();
                view! { <ul class="stm-shop-grid">{list}</ul> }.into_any()
            };
            view! { <div data-kind-panel=*kind hidden=at != 0>{body}</div> }
        })
        .collect_view();
    let purse = signed.then(|| {
        let said = t.s("steam-shop-coins", "Coins: {{n}}").replace("{{n}}", &coins.to_string());
        view! { <span class="stm-shop-coins" aria-label=said>{coin()} " " {grouped(&coins.to_string())}</span> }
    });
    let body = view! {
        <div class="stm-web" data-live="">
            {store_nav(PATH)}
            <div class="stm-shop">
                <header class="stm-shop-head">
                    <h1 class="stm-web-title">{t.s("steam-shop-title", "Points shop")}</h1>
                    {purse}
                </header>
                <div class="stm-shop-kinds" role="group" aria-label=t.s("steam-shop-kinds", "Shop categories")>{chips}</div>
                {panels}
            </div>
        </div>
    };
    let head = hidden_head(
        "Points shop",
        "Spend points on cosmetics for your profile and games, then choose which to wear.",
        PATH,
    );
    drawn(shell(PATH, "store", waiting(answers, 1), body.into_any())).map(|d| d.with_head(head))
}

// ─── Player marketplace ──────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Browse {
    listings: Vec<Listing>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Listing {
    id: String,
    item_id: String,
    price_coins: i64,
    status: Option<String>,
    item: Option<Ware>,
    seller: Seller,
}

#[derive(Deserialize)]
struct Ware {
    name: String,
    rarity: String,
    #[serde(default)]
    data: Look,
}

#[derive(Deserialize)]
struct Seller {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

pub fn marketplace(_: &Address, answers: &Answers) -> Option<Drawn> {
    const PATH: &str = "/games/marketplace";
    let found: Browse = answers.found(0)?;
    let t = use_t("games-hub");
    let viewer = use_user().map(|u| u.id);
    // The page offers what is on sale: a listing held for review is its seller's business (`/store`).
    let listings: Vec<Listing> = found.listings.into_iter().filter(|l| l.status.as_deref() != Some("HELD")).collect();
    let body = if listings.is_empty() {
        view! { <p class="stm-muted">{t.s("steam-marketplace-empty", "Nothing is listed right now.")}</p> }.into_any()
    } else {
        let list = listings
            .into_iter()
            .map(|l| {
                let name = l.item.as_ref().map_or(l.item_id.clone(), |i| i.name.clone());
                let kind = l.item.as_ref().map_or("common", |i| i.rarity.as_str()).to_owned();
                let seller = l.seller.name.clone().or_else(|| l.seller.handle.clone()).unwrap_or_default();
                let act = match &viewer {
                    None => view! { <a class="stm-btn stm-btn-blue" href=login(PATH)>{t.s("steam-shop-signin", "Sign in to buy")}</a> }.into_any(),
                    Some(me) if *me == l.seller.id => view! {
                        <span class="stm-btn stm-btn-ghost" aria-disabled="true">{t.s("steam-marketplace-yours", "Your listing")}</span>
                    }
                    .into_any(),
                    Some(_) => {
                        let label = t
                            .count("steam-shop-buy-aria", "Buy {{name}} for {{price}} coin", "Buy {{name}} for {{price}} coins", l.price_coins.unsigned_abs() as usize)
                            .replace("{{name}}", &name)
                            .replace("{{price}}", &l.price_coins.to_string());
                        let done = t.s("steam-marketplace-bought", "Bought {{name}}").replace("{{name}}", &name);
                        view! {
                            <button type="button" class="stm-btn stm-btn-blue" aria-label=label data-act="listing" data-id=l.id.clone()
                                data-done=done data-held=t.s("steam-marketplace-held", "This listing is under review.")
                                data-failed=t.s("steam-shop-failed", "That purchase did not go through.")>
                                {coin()} " " {l.price_coins}
                            </button>
                        }
                        .into_any()
                    }
                };
                view! {
                    <li class="stm-web-card stm-shop-item" style=format!("border-top:2px solid {}", rarity(&kind).1)>
                        {l.item.as_ref().map_or_else(|| swatch(&Look::default()), |i| swatch(&i.data))}
                        <div class="stm-shop-body">
                            <p class="stm-shop-name">{name.clone()}</p>
                            <p class="stm-muted stm-shop-meta">{l.item.as_ref().map(|i| i.rarity.clone())}</p>
                            <a href=profile(l.seller.handle.as_deref(), &l.seller.id) class="stm-person stm-seller">
                                {avatar(l.seller.image.as_deref(), if seller.is_empty() { "?" } else { &seller })}
                                <span class="stm-person-name">{seller.clone()}</span>
                            </a>
                        </div>
                        <div class="stm-shop-act">{act}</div>
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-shop-grid">{list}</ul> }.into_any()
    };
    let body = view! {
        <div class="stm-web" data-live="">
            {store_nav(PATH)}
            <div class="stm-shop">
                <h1 class="stm-web-title">{t.s("steam-marketplace-title", "Player marketplace")}</h1>
                <p class="stm-muted">{t.s("steam-marketplace-sub", "Cosmetics other players are selling for coins. A tenth of each sale is burned.")}</p>
                {body}
                <p class="stm-muted">
                    <a href="/store?tab=market" class="stm-link">{t.s("steam-marketplace-sell", "Sell your own items on the main site")}</a>
                </p>
            </div>
        </div>
    };
    let head = hidden_head(
        "Player marketplace",
        "Cosmetics other players are selling for coins. A tenth of each sale is burned.",
        PATH,
    );
    drawn(shell(PATH, "store", waiting(answers, 1), body.into_any())).map(|d| d.with_head(head))
}

// ─── Membership ──────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Membership {
    tier: Option<String>,
}

pub fn membership(address: &Address, answers: &Answers) -> Option<Drawn> {
    const PATH: &str = "/games/membership";
    const TIERS: [&str; 4] = ["free", "starter", "pro", "enterprise"];
    let found: Membership = answers.found(0)?;
    let tier = found.tier.as_deref();
    if use_user().is_some() && tier.is_none() {
        return None;
    }
    let t = use_t("games-hub");
    let rank = |tier: &str| TIERS.iter().position(|x| *x == tier);
    let held = match tier {
        Some(tier) => Some(rank(tier)?),
        None => None,
    };
    let portal = held.is_some_and(|h| h > 0).then(|| {
        view! {
            <button type="button" class="stm-btn stm-btn-ghost" data-act="portal">{t.s("steam-membership-billing", "Manage billing")}</button>
        }
    });
    let status = address.query("status").and_then(|s| match s {
        "success" => {
            Some(t.s("steam-membership-success", "Thanks. Your membership is being set up and will show here shortly."))
        }
        "cancelled" => Some(t.s("steam-membership-cancelled", "Checkout was cancelled. You were not charged.")),
        _ => None,
    });
    let plans = (0..4)
        .map(|at| {
            let (name, period, holds) = super::store_member::plan(at);
            // `planAction` (`components/steam/store-view.ts`).
            let action = if at == 3 {
                view! { <a class="stm-btn stm-btn-ghost" href="mailto:team@rmhstudios.com?subject=Enterprise%20plan">{t.s("steam-membership-contact", "Contact us")}</a> }.into_any()
            } else {
                match held {
                    None => view! { <a class="stm-btn stm-btn-blue" href=login(PATH)>{t.s("steam-membership-signin", "Sign in")}</a> }.into_any(),
                    Some(held) if held == at => view! { <span class="stm-btn stm-btn-ghost" aria-disabled="true">{t.s("steam-membership-current", "Current plan")}</span> }.into_any(),
                    Some(held) if held > at || at == 0 => view! { <span class="stm-btn stm-btn-ghost" aria-disabled="true">{t.s("steam-membership-included", "Included")}</span> }.into_any(),
                    Some(held) => {
                        let label = if held == 0 { t.s("steam-membership-subscribe", "Subscribe") } else { t.s("steam-membership-upgrade", "Upgrade") };
                        view! { <button type="button" class="stm-btn stm-btn-blue" data-act="plan" data-plan=TIERS[at]>{label}</button> }.into_any()
                    }
                }
            };
            let price = ["$0", "$20", "$100", "Custom"][at];
            let holds = holds
                .into_iter()
                .map(|h| view! { <li>{icon(Icon::Check, "h-3.5 w-3.5")} " " {h}</li> })
                .collect_view();
            view! {
                <li class="stm-web-card stm-shop-item" style=(at == 2).then_some("border-top:2px solid var(--stm-blue)")>
                    <div class="stm-shop-body">
                        <p class="stm-shop-name">{name}</p>
                        <p class="stm-membership-price">{price}<span class="stm-muted">{period}</span></p>
                        <ul class="stm-membership-features">{holds}</ul>
                    </div>
                    <div class="stm-shop-act">{action}</div>
                </li>
            }
        })
        .collect_view();
    let failed = use_t("site").s("membership-action-failed", "Could not reach billing. Try again.");
    let body = view! {
        <div class="stm-web" data-live="" data-billing-failed=failed>
            {store_nav(PATH)}
            <div class="stm-shop">
                <header class="stm-shop-head">
                    <h1 class="stm-web-title">{t.s("steam-membership-title", "Membership")}</h1>
                    {portal}
                </header>
                <p class="stm-muted">{t.s("steam-membership-sub", "Billed monthly, cancel anytime. Checkout is handled by Stripe.")}</p>
                {status.map(|s| view! { <p class="stm-web-card stm-web-pad" role="status" data-status="">{s}</p> })}
                <ul class="stm-shop-grid">{plans}</ul>
            </div>
        </div>
    };
    let head = hidden_head(
        "Membership",
        "What an RMH Studios membership includes and what it costs, billed monthly and yours to cancel at any time.",
        PATH,
    );
    drawn(shell(PATH, "store", waiting(answers, 1), body.into_any())).map(|d| d.with_head(head))
}

// ─── Trading cards ───────────────────────────────────────────────────────────

/// `cardName` (`lib/cards/cards.ts`): a title's own order of the pool of names.
fn card_name(game: &str, card: i64) -> &'static str {
    const NAMES: [&str; 8] = [
        "The Opening",
        "The Rival",
        "The Relic",
        "The Pursuit",
        "The Breakthrough",
        "The Hazard",
        "The Ally",
        "The Finale",
    ];
    let hash = |text: &str| {
        text.encode_utf16().fold(0x811c_9dc5_u32, |h, unit| (h ^ u32::from(unit)).wrapping_mul(0x0100_0193))
    };
    let mut order: [usize; 8] = std::array::from_fn(|i| i);
    for i in (1..8).rev() {
        let j = hash(&format!("names|{game}:{i}")) as usize % (i + 1);
        order.swap(i, j);
    }
    NAMES[order[card.rem_euclid(6) as usize]]
}

/// `CardArt.tsx`, as markup. `n` tells one drawing's gradients from another's.
fn card_art(game: &str, title: &str, hue: i64, card: i64, foil: bool, n: usize) -> impl IntoView + use<> {
    sized_card(game, title, hue, card, (true, foil), 56, n)
}

/// [`card_art`] at `width`, and a card the reader lacks (`owned` false) as its silhouette.
pub(super) fn sized_card(
    game: &str,
    title: &str,
    hue: i64,
    card: i64,
    (owned, foil): (bool, bool),
    width: u32,
    n: usize,
) -> impl IntoView + use<> {
    let (name, title) = (card_name(game, card), title);
    let (fill, stroke) = match owned {
        true => (format!("hsl({hue} 70% 62%)"), format!("hsl({} 80% 82%)", (hue + 40) % 360)),
        false => ("#3a3f47".to_owned(), "#4b515a".to_owned()),
    };
    let ground = match owned {
        true => [format!("hsl({hue} 45% 26%)"), format!("hsl({hue} 38% 16%)")],
        false => ["#24282f".to_owned(), "#1b1e23".to_owned()],
    };
    let foil = foil && owned;
    let paint = format!(r#"fill="{fill}" stroke="{stroke}" stroke-width="3""#);
    let motif = match card.rem_euclid(6) {
        0 => format!(r#"<circle cx="100" cy="120" r="46" {paint}/>"#),
        1 => format!(r#"<polygon points="100,70 148,160 52,160" {paint}/>"#),
        2 => format!(r#"<polygon points="100,66 152,120 100,174 48,120" {paint}/>"#),
        3 => format!(r#"<polygon points="100,68 144,94 144,146 100,172 56,146 56,94" {paint}/>"#),
        4 => format!(
            r#"<polygon points="100,66 112,104 152,104 120,128 132,166 100,142 68,166 80,128 48,104 88,104" {paint}/>"#
        ),
        _ => format!(
            r#"<circle cx="100" cy="120" r="48" fill="none" stroke="{fill}" stroke-width="12"/><circle cx="100" cy="120" r="22" fill="{stroke}"/>"#
        ),
    };
    let short = if title.chars().count() > 24 {
        title.chars().take(23).chain(['…']).collect::<String>()
    } else {
        title.to_owned()
    };
    let label = esc(&match owned {
        true => format!("{name}, {title}{}", if foil { " (foil)" } else { "" }),
        false => format!("{title}: missing card"),
    });
    let (edge, line) = match (foil, owned) {
        (true, _) => (format!("url(#c{n}f)"), 5),
        (false, true) => (stroke.clone(), 2),
        (false, false) => ("#3a3f47".to_owned(), 2),
    };
    let stops = ["#ff5f6d", "#ffc371", "#7be495", "#5fc8ff", "#b388ff"]
        .iter()
        .enumerate()
        .map(|(i, c)| format!(r#"<stop offset="{}" stop-color="{c}"/>"#, i as f32 / 4.0))
        .collect::<String>();
    let face = match owned {
        true => format!(
            r##"{motif}<text x="100" y="222" text-anchor="middle" font-size="17" font-weight="600" fill="#fff">{name}</text><text x="100" y="246" text-anchor="middle" font-size="12" fill="{stroke}">{short}</text>"##,
            short = esc(&short),
        ),
        false => r##"<text x="100" y="140" text-anchor="middle" font-size="56" fill="#3a3f47">?</text>"##.to_owned(),
    };
    let [from, to] = ground;
    let art = format!(
        r##"<svg viewBox="0 0 200 280" width="{width}" height="{height}" role="img" aria-label="{label}" class="stm-card-art"{foil} data-owned="{owned}"><defs><linearGradient id="c{n}b" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{from}"/><stop offset="1" stop-color="{to}"/></linearGradient><linearGradient id="c{n}f" x1="0" y1="0" x2="1" y2="1">{stops}</linearGradient></defs><rect x="2" y="2" width="196" height="276" rx="6" fill="url(#c{n}b)"/><rect x="2" y="2" width="196" height="276" rx="6" fill="none" stroke="{edge}" stroke-width="{line}"/>{face}</svg>"##,
        height = f64::from(width) * 1.4,
        foil = if foil { r#" data-foil="true""# } else { "" },
    );
    view! { <span class="contents" inner_html=art></span> }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Market {
    groups: Vec<Group>,
    mine: Vec<Mine>,
    signed_in: bool,
    balance: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Group {
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    lowest_price: i64,
    count: i64,
    buy_listing_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mine {
    id: String,
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    price_coins: i64,
}

pub fn market(_: &Address, answers: &Answers) -> Option<Drawn> {
    const PATH: &str = "/games/market";
    let market: Market = answers.found(0)?;
    if use_user().is_some() != market.signed_in {
        return None;
    }
    let t = use_t("games-hub");
    let pending = waiting(answers, 1);
    let balance = market.balance.map(|n| {
        view! {
            <span class="stm-balance">
                {icon(Icon::Coins, "h-4 w-4")}
                {counted(t, "steam-market-balance", "{{n}} coin", "{{n}} coins", n)}
            </span>
        }
    });
    let mine = (!market.mine.is_empty()).then(|| {
        let rows = market
            .mine
            .iter()
            .enumerate()
            .map(|(n, l)| {
                view! {
                    <li class="stm-market-row">
                        {card_art(&l.game_id, &l.title, l.hue, l.card_index, l.foil, n)}
                        <span class="stm-person-body">
                            <span class="stm-person-name">{card_name(&l.game_id, l.card_index)}</span>
                            <span class="stm-person-sub">
                                {l.title.clone()} " · " {counted(t, "steam-market-price", "{{n}} coin", "{{n}} coins", l.price_coins)}
                            </span>
                        </span>
                        <button type="button" class="stm-btn" data-act="card-cancel" data-id=l.id.clone()
                            data-done=t.s("steam-market-canceled", "Listing removed. The card is back in your inventory.")>
                            {t.s("steam-market-cancel", "Cancel")}
                        </button>
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="stm-web-card" aria-labelledby="stm-my-listings">
                <h2 id="stm-my-listings" class="stm-web-head">
                    {t.s("steam-my-listings", "Your listings")}
                    <span class="stm-count">{market.mine.len()}</span>
                </h2>
                <ul class="stm-market-list">{rows}</ul>
            </section>
        }
    });
    let mut titles: Vec<(&str, &str)> = Vec::new();
    for g in &market.groups {
        if !titles.iter().any(|x| x.0 == g.game_id) {
            titles.push((&g.game_id, &g.title));
        }
    }
    let options = titles
        .into_iter()
        .map(|(id, name)| view! { <option value=id.to_owned()>{name.to_owned()}</option> })
        .collect_view();
    let for_sale = if market.groups.is_empty() {
        view! { <p class="stm-web-pad stm-muted">{t.s("steam-market-empty", "Nothing is for sale yet. List a card from your inventory.")}</p> }.into_any()
    } else {
        let rows = market
            .groups
            .iter()
            .enumerate()
            .map(|(n, g)| {
                let one = format!("/games/market/{}/{}{}", g.game_id, g.card_index, if g.foil { "?foil=true" } else { "" });
                let foil = g.foil.then(|| format!(" ({})", t.s("steam-market-foil", "foil")));
                let buy = if market.signed_in {
                    view! {
                        <button type="button" class="stm-btn stm-btn-blue" data-act="card-buy" data-id=g.buy_listing_id.clone()
                            data-done=t.s("steam-market-bought", "Purchased. The card is in your inventory.")>
                            {t.s("steam-market-buy", "Buy")}
                        </button>
                    }
                    .into_any()
                } else {
                    view! { <a class="stm-btn stm-btn-blue" href=login(PATH)>{t.s("steam-sign-in", "Sign in")}</a> }.into_any()
                };
                view! {
                    <li class="stm-market-row" data-game=g.game_id.clone()>
                        {card_art(&g.game_id, &g.title, g.hue, g.card_index, g.foil, market.mine.len() + n)}
                        <span class="stm-person-body">
                            <a href=one class="stm-person-name stm-link">{card_name(&g.game_id, g.card_index)}{foil}</a>
                            <span class="stm-person-sub">
                                {g.title.clone()} " · " {t.s("steam-market-qty", "For sale: {{n}}").replace("{{n}}", &g.count.to_string())}
                            </span>
                        </span>
                        <span class="stm-market-price">{counted(t, "steam-market-from", "From {{n}} coin", "From {{n}} coins", g.lowest_price)}</span>
                        {buy}
                    </li>
                }
            })
            .collect_view();
        view! { <ul class="stm-market-list">{rows}</ul> }.into_any()
    };
    let words = refusals(&[
        ("INSUFFICIENT_COINS", use_t("common").s("steam-market-err-coins", "You do not have enough coins.")),
        ("NOT_AVAILABLE", use_t("common").s("steam-market-err-gone", "That listing is no longer available.")),
        ("NOT_FOUND", use_t("common").s("steam-market-err-gone", "That listing is no longer available.")),
        ("SELF_BUY", use_t("common").s("steam-market-err-self", "You cannot buy your own listing.")),
        ("NOT_OWNED", use_t("common").s("steam-market-err-owned", "You do not hold that card.")),
        ("", use_t("common").s("steam-market-err", "Something went wrong. Try again.")),
    ]);
    let body = view! {
        <div class="stm-web" data-live="">
            {community_nav(PATH, pending)}
            <div class="stm-web-single">
                <div class="stm-market-head">
                    <h1 class="stm-web-title">{t.s("steam-market", "Community Market")}</h1>
                    {balance}
                </div>
                <p class="stm-muted">{t.s("steam-market-blurb", "Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.")}</p>
                {words}
                {mine}
                <section class="stm-web-card" aria-labelledby="stm-for-sale">
                    <h2 id="stm-for-sale" class="stm-web-head">
                        {t.s("steam-market-for-sale", "For sale")}
                        <label class="stm-market-filter">
                            <span class="stm-sr">{t.s("steam-market-filter", "Filter by title")}</span>
                            <select class="stm-input" data-filter="">
                                <option value="">{t.s("steam-market-all", "All titles")}</option>
                                {options}
                            </select>
                        </label>
                    </h2>
                    {for_sale}
                </section>
                <p><a href="/games/inventory" class="stm-link">{t.s("steam-view-inventory", "Inventory")}</a></p>
            </div>
        </div>
    };
    let head = hidden_head(
        "Community Market",
        "Buy and sell trading cards with RMH coins. A 10% fee is burned on every sale.",
        PATH,
    );
    drawn(shell(PATH, "community", pending, body.into_any())).map(|d| d.with_head(head))
}

#[derive(Deserialize)]
struct Trades {
    incoming: Vec<Trade>,
    outgoing: Vec<Trade>,
    history: Vec<Trade>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Trade {
    id: String,
    status: String,
    partner: Partner,
    your_cards: Vec<Held>,
    their_cards: Vec<Held>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Partner {
    user_id: String,
    handle: Option<String>,
    name: String,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    game_id: String,
    title: String,
    hue: i64,
    card_index: i64,
    foil: bool,
    qty: i64,
}

fn strip(t: T, cards: &[Held], drawn: &mut usize) -> AnyView {
    if cards.is_empty() {
        return view! { <span class="stm-muted">{t.s("steam-trade-nothing", "Nothing")}</span> }.into_any();
    }
    let list = cards
        .iter()
        .map(|c| {
            *drawn += 1;
            view! {
                <li title=format!("{} · {}", card_name(&c.game_id, c.card_index), c.title)>
                    {card_art(&c.game_id, &c.title, c.hue, c.card_index, c.foil, *drawn)}
                    {(c.qty > 1).then(|| view! { <span class="stm-cardcount">"×" {c.qty}</span> })}
                </li>
            }
        })
        .collect_view();
    view! { <ul class="stm-cardset stm-cardset-tight">{list}</ul> }.into_any()
}

pub fn trades(_: &Address, answers: &Answers) -> Option<Drawn> {
    const PATH: &str = "/games/trades";
    // React sends a visitor to sign in.
    use_user()?;
    let found: Trades = answers.found(0)?;
    let t = use_t("games-hub");
    let pending = found.incoming.len();
    let mut drawn_cards = 0;
    let mut row = |trade: &Trade, actions: AnyView| {
        let p = &trade.partner;
        view! {
            <li class="stm-trade">
                <a href=profile(p.handle.as_deref(), &p.user_id) class="stm-person">
                    {avatar(p.image.as_deref(), &p.name)}
                    <span class="stm-person-name">{p.name.clone()}</span>
                </a>
                <div class="stm-trade-sides">
                    <div>
                        <h3 class="stm-subhead">{t.s("steam-trade-you-give", "You give")}</h3>
                        {strip(t, &trade.your_cards, &mut drawn_cards)}
                    </div>
                    <div>
                        <h3 class="stm-subhead">{t.s("steam-trade-you-get", "You get")}</h3>
                        {strip(t, &trade.their_cards, &mut drawn_cards)}
                    </div>
                </div>
                <div class="stm-trade-actions">{actions}</div>
            </li>
        }
        .into_any()
    };
    let button = |id: &str, act: &'static str, class: &'static str, label: &'static str, done: &'static str| {
        view! { <button type="button" class=class data-act=act data-id=id.to_owned() data-done=done>{label}</button> }
    };
    let section = |id: &'static str,
                   title: &'static str,
                   count: Option<usize>,
                   empty: &'static str,
                   rows: Vec<AnyView>| {
        let body = if rows.is_empty() {
            view! { <p class="stm-web-pad stm-muted">{empty}</p> }.into_any()
        } else {
            view! { <ul class="stm-trade-list">{rows}</ul> }.into_any()
        };
        view! {
            <section class="stm-web-card" aria-labelledby=id>
                <h2 id=id class="stm-web-head">{title}{count.map(|n| view! { <span class="stm-count">{n}</span> })}</h2>
                {body}
            </section>
        }
    };
    let incoming = found
        .incoming
        .iter()
        .map(|tr| {
            let actions = view! {
                {button(&tr.id, "trade-accept", "stm-btn stm-btn-blue", t.s("steam-trade-accept", "Accept"), t.s("steam-trade-accepted", "Trade complete."))}
                {button(&tr.id, "trade-decline", "stm-btn", t.s("steam-trade-decline", "Decline"), t.s("steam-trade-declined", "Offer declined."))}
            };
            row(tr, actions.into_any())
        })
        .collect::<Vec<_>>();
    let outgoing = found
        .outgoing
        .iter()
        .map(|tr| {
            let actions = button(
                &tr.id,
                "trade-cancel",
                "stm-btn",
                t.s("steam-trade-cancel", "Cancel offer"),
                t.s("steam-trade-canceled", "Offer withdrawn."),
            );
            row(tr, actions.into_any())
        })
        .collect::<Vec<_>>();
    let history = found
        .history
        .iter()
        .map(|tr| {
            let status = match tr.status.as_str() {
                "ACCEPTED" => t.s("steam-trade-status-accepted", "Accepted"),
                "DECLINED" => t.s("steam-trade-status-declined", "Declined"),
                "CANCELED" => t.s("steam-trade-status-canceled", "Withdrawn"),
                _ => t.s("steam-trade-status-expired", "Expired"),
            };
            row(tr, view! { <span class="stm-muted">{status}</span> }.into_any())
        })
        .collect::<Vec<_>>();
    let gone = use_t("common").s("steam-trade-err-gone", "That offer is no longer available.");
    let words = refusals(&[
        ("MISSING_CARDS", use_t("common").s("steam-trade-err-missing", "One of you no longer holds those cards.")),
        (
            "NOT_FRIENDS",
            use_t("common")
                .s("steam-trade-err-friends", "You can only trade with someone you follow or who follows you."),
        ),
        ("TOO_MANY_PENDING", use_t("common").s("steam-trade-err-pending", "You have too many pending offers.")),
        ("EXPIRED", use_t("common").s("steam-trade-err-expired", "That offer has expired.")),
        ("NOT_AVAILABLE", gone),
        ("NOT_FOUND", gone),
        ("FORBIDDEN", gone),
        ("BAD_OFFER", use_t("common").s("steam-trade-err-bad", "That offer is not valid.")),
        ("", use_t("common").s("steam-trade-err", "Something went wrong. Try again.")),
    ]);
    let past =
        (!history.is_empty()).then(|| section("stm-tr-hist", t.s("steam-trades-history", "Recent"), None, "", history));
    let body = view! {
        <div class="stm-web" data-live="">
            {community_nav(PATH, pending)}
            <div class="stm-web-single">
                <h1 class="stm-web-title">{t.s("steam-trades", "Trade Offers")}</h1>
                <p class="stm-muted">{t.s("steam-trades-blurb", "Offer cards to someone you follow or who follows you. Open their profile and choose Trade.")}</p>
                {words}
                {section("stm-tr-in", t.s("steam-trades-incoming", "Incoming"), Some(pending), t.s("steam-trades-none-in", "No offers waiting for you."), incoming)}
                {section("stm-tr-out", t.s("steam-trades-outgoing", "Outgoing"), Some(found.outgoing.len()), t.s("steam-trades-none-out", "You have no offers out."), outgoing)}
                {past}
            </div>
        </div>
    };
    let head = hidden_head("Trade Offers", "", PATH);
    drawn(shell(PATH, "community", pending, body.into_any())).map(|d| d.with_head(head))
}

// ─── A game's updates ────────────────────────────────────────────────────────

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Notes {
    notes: Vec<Note>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    version: String,
    title: String,
    body: String,
    created_at: String,
}

#[derive(Deserialize)]
struct Follow {
    following: bool,
    followers: i64,
}

/// `?cursor=` draws the notes from there on: what Load more takes its next ones from.
pub fn updates_asks(address: &Address) -> Vec<String> {
    let game = href("", &[("game", Some(address.param("game")))]);
    let game = game.trim_start_matches("?game=");
    let notes = href(&format!("/api/games/{game}/updates"), &[("cursor", address.query("cursor"))]);
    vec![notes, format!("/api/games/{game}/follow")]
}

pub fn updates(address: &Address, answers: &Answers) -> Option<Drawn> {
    let game = address.param("game");
    let title = super::games::title_of(game)?;
    let found: Notes = answers.found(0)?;
    let follow: Follow = answers.found(1)?;
    let t = use_t("game-updates");
    let path = format!("/games/{game}/updates");
    let latest = found.notes.first().filter(|_| address.query("cursor").is_none());
    let description = match latest {
        Some(n) => format!("Every update to {title}, newest first. Latest: {}, {}.", n.version, n.title),
        None => format!("Every update to {title}, newest first, with what changed in each version."),
    };
    let crumbs = [("Games", "/games".to_owned()), (title, format!("/games/{game}")), ("Updates", path.clone())];
    let crumbs: Vec<Value> = crumbs
        .iter()
        .enumerate()
        .map(|(at, (name, to))| json!({"@type": "ListItem", "position": at + 1, "name": name, "item": format!("{SITE}{to}")}))
        .collect();
    let head = Head {
        title: format!("{title} updates and patch notes | RMH Studios"),
        description,
        path: path.clone(),
        feed: Some((format!("{title} updates — RMH Studios"), format!("{path}/rss.xml"))),
        json_ld: vec![json!({"@context": "https://schema.org", "@type": "BreadcrumbList", "itemListElement": crumbs})],
        ..Head::default()
    };
    let notes = if found.notes.is_empty() {
        view! { <p class="stm-muted">{t.s("no-updates", "No updates yet.")}</p> }.into_any()
    } else {
        let list = found
            .notes
            .iter()
            .map(|n| {
                let date = Moment::read(&n.created_at).map(|at| at.day(Day::Medium));
                view! {
                    <article class="stm-update" data-id=n.id.clone()>
                        <h3 class="stm-update-title">{n.title.clone()}</h3>
                        <p class="stm-update-meta">
                            <span>{n.version.clone()}</span>
                            <time datetime=n.created_at.clone()>{date}</time>
                        </p>
                        <p class="stm-update-body">{n.body.clone()}</p>
                    </article>
                }
            })
            .collect_view();
        view! { <div class="stm-updates">{list}</div> }.into_any()
    };
    let button = use_user().is_some().then(|| {
        let on = follow.following;
        view! {
            <button type="button" class="stm-btn" aria-pressed=if on { "true" } else { "false" } data-act="follow" data-game=game.to_owned()
                data-on=t.s("following", "Following") data-off=t.s("follow", "Follow")
                data-failed=t.s("follow-failed", "Could not change that. Try again.")>
                <span data-bell="off" hidden=on>{icon(Icon::Bell, "")}</span>
                <span data-bell="on" hidden=!on>{icon(Icon::BellRing, "")}</span>
                <span data-label="">{if on { t.s("following", "Following") } else { t.s("follow", "Follow") }}</span>
            </button>
        }
    });
    let followers = t.s("followers", "{{n}} following").replace("{{n}}", &follow.followers.to_string());
    let more = found.next_cursor.map(|cursor| {
        view! {
            <div class="stm-updates-more">
                <button type="button" class="stm-btn" data-act="more" data-cursor=cursor
                    data-loading=t.s("loading", "Loading") data-failed=t.s("load-failed", "Could not load more updates.")>
                    {t.s("load-more", "Load more")}
                </button>
            </div>
        }
    });
    let hub = use_t("games-hub");
    let heading = t.s("page-title", "{{game}} updates").replace("{{game}}", title);
    let body = view! {
        <section class="stm-pane-page" data-live="">
            <a href=format!("/games/{game}") class="stm-back">{icon(Icon::ArrowLeft, "")}{hub.s("steam-back", "Back")}</a>
            <h1 class="stm-pane-title">{heading}</h1>
            <div class="stm-legacy">
                <p class="stm-muted">
                    <a href=format!("{path}/rss.xml") class="inline-flex items-center gap-1.5" data-native="">
                        {icon(Icon::Rss, "h-4 w-4")}
                        {use_t("rss-feeds").s("link", "RSS")}
                    </a>
                </p>
                <div class="stm-updates-page">
                    <div class="stm-updates-bar">
                        <p class="stm-muted" aria-live="polite" data-followers=t.s("followers", "{{n}} following")>{followers}</p>
                        {button}
                    </div>
                    {notes}
                    {more}
                </div>
            </div>
        </section>
    };
    drawn(shell(&path, "library", waiting(answers, 2), body.into_any())).map(|d| d.with_head(head))
}

#[cfg(test)]
mod tests {
    use super::card_name;

    #[test]
    fn card_names_are_distinct_within_a_set() {
        let names: std::collections::HashSet<_> = (0..6).map(|i| card_name("nightrail", i)).collect();
        assert_eq!(names.len(), 6);
        // As `lib/cards/cards.ts` names them.
        assert_eq!(card_name("nightrail", 0), "The Ally");
        assert_eq!(card_name("slice-it", 2), "The Finale");
        assert_eq!(card_name("nightrail", 6), card_name("nightrail", 0));
    }
}
