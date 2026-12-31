//! The points shop and the membership plans in the Store's row (`ShopPage.tsx`, `MembershipPage.tsx`). The shop's
//! balance is the largest thing on it, over one shelf per category; the plans stand side by side, each under its price.
//! `browser/community_pages.rs` sends what is pressed to the same endpoints React calls.
//!
//! References (docs/design-sources.md SR1; ideas only): store.steampowered.com/points (a balance over a wall of
//! cosmetics), teenage.engineering (equal keys, prices set large), linear.app/pricing (plans as columns of one table).

use leptos::prelude::*;
use serde::Deserialize;

use super::games_hub::{button, sign_in};
use super::steam::{Frame, Sub, frame, pending};
use super::{Answers, Drawn, Head, store_member};
use crate::address::Address;
use crate::calc::html::esc;
use crate::calc::store::{coin, coins};
use crate::i18n::{Locale, use_t};
use crate::icons::{Icon, icon};
use crate::ui::Variant;

/// `KIND_ORDER` and `KIND_LABELS`; React's labels are not translated.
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

/// `RARITY_ORDER` and `RARITY_COLORS`.
const RARITIES: [(&str, &str); 7] = [
    ("common", "#9ca3af"),
    ("uncommon", "#22c55e"),
    ("rare", "#3b82f6"),
    ("epic", "#a855f7"),
    ("legendary", "#f59e0b"),
    ("mythic", "#ec4899"),
    ("exotic", "#06b6d4"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Shop {
    coins: i64,
    items: Vec<Item>,
    signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: String,
    kind: String,
    name: String,
    description: String,
    price: i64,
    rarity: String,
    data: Look,
    requires_tier: Option<String>,
    owned: bool,
    equipped: bool,
}

#[derive(Deserialize)]
struct Look {
    emoji: Option<String>,
    color: Option<String>,
    gradient: Option<String>,
}

#[derive(Deserialize)]
struct Membership {
    tier: Option<String>,
}

fn rank(rarity: &str) -> usize {
    RARITIES.iter().position(|(name, _)| *name == rarity).unwrap_or(RARITIES.len())
}

fn head(title: &str, description: &str, path: &str) -> Head {
    Head {
        title: format!("{title} | RMH Studios"),
        description: description.to_owned(),
        path: path.to_owned(),
        hidden: true,
        no_canonical: true,
        ..Head::default()
    }
}

fn item(item: &Item, held: i64, signed_in: bool, locale: &str) -> AnyView {
    let t = use_t("games-hub");
    let swatch = match item.data.emoji.clone().filter(|e| !e.is_empty()) {
        Some(emoji) => view! { <span class="hp-swatch" aria-hidden="true">{emoji}</span> }.into_any(),
        None => {
            let paint = item.data.gradient.clone().or_else(|| item.data.color.clone());
            let paint = paint.map(|p| format!("background:{p}"));
            view! { <span class="hp-swatch" aria-hidden="true" style=paint></span> }.into_any()
        }
    };
    let tier = item
        .requires_tier
        .as_ref()
        .map(|tier| [" · ", &t.with("steam-shop-plan", "{{tier}} plan", &[("tier", tier)])].concat());
    let meta = format!("{}{}", item.rarity, tier.unwrap_or_default());
    let edge = RARITIES.get(rank(&item.rarity)).map(|(_, colour)| format!("--rarity:{colour}"));
    let act = if signed_in {
        let price = item.price.to_string();
        let label = t
            .count(
                "steam-shop-buy-aria",
                "Buy {{name}} for {{price}} coin",
                "Buy {{name}} for {{price}} coins",
                item.price.max(0) as usize,
            )
            .replace("{{name}}", &item.name)
            .replace("{{price}}", &price);
        let said = [coin("hp-coin"), esc(&coins(locale, item.price))].concat();
        view! {
            <button type="button" data-slot="button" data-variant="primary" class=button(Variant::Primary)
                data-buy="" hidden=item.owned disabled=held < item.price aria-label=label inner_html=said></button>
            <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default)
                data-equip="" hidden=!item.owned aria-pressed=if item.equipped { "true" } else { "false" }>
                <span data-when="off" hidden=item.equipped>{t.s("steam-shop-equip", "Equip")}</span>
                <span data-when="on" hidden=!item.equipped>{icon(Icon::Check, "")}{t.s("steam-shop-equipped", "Equipped")}</span>
            </button>
        }
        .into_any()
    } else {
        view! {
            <a data-slot="button" data-variant="primary" class=button(Variant::Primary) href=sign_in("/games/shop")>
                {t.s("steam-shop-signin", "Sign in to buy")}
            </a>
        }
        .into_any()
    };
    view! {
        <li class="hp-good" style=edge data-id=item.id.clone() data-name=item.name.clone() data-price=item.price.to_string()>
            {swatch}
            <b dir="auto">{item.name.clone()}</b>
            <span class="hp-sub">{meta}</span>
            <span class="hp-sub" dir="auto">{item.description.clone()}</span>
            <span class="hp-act">{act}</span>
        </li>
    }
    .into_any()
}

pub fn shop_asks(_: &Address) -> Vec<String> {
    vec!["/api/shop".to_owned()]
}

pub fn shop(_: &Address, answers: &Answers) -> Option<Drawn> {
    let shop: Shop = answers.found(0)?;
    let t = use_t("games-hub");
    let locale = use_context::<Locale>().map_or("en", |l| l.code);
    let title = t.s("steam-shop-title", "Points shop");
    let shell = pending(answers, 1);
    let balance = shop.signed_in.then(|| {
        let words = t.with("steam-shop-coins", "Coins: {{n}}", &[("n", &"%n")]).into_owned();
        let label = words.replace("%n", &shop.coins.to_string());
        view! {
            <p class="hp-balance" role="img" aria-label=label data-said=words>
                <span inner_html=coin("hp-coin")></span>
                <b>{coins(locale, shop.coins)}</b>
            </p>
        }
    });
    let keys = KINDS
        .iter()
        .enumerate()
        .map(|(at, (kind, label))| {
            view! {
                <button type="button" data-kind=*kind aria-pressed=if at == 0 { "true" } else { "false" }>{*label}</button>
            }
        })
        .collect_view();
    let shelves = KINDS
        .iter()
        .enumerate()
        .map(|(at, (kind, _))| {
            let mut of: Vec<&Item> = shop.items.iter().filter(|i| i.kind == *kind).collect();
            of.sort_by_key(|i| (rank(&i.rarity), i.price));
            let body = if of.is_empty() {
                view! { <p class="hp-first">{t.s("steam-shop-empty", "Nothing in this category yet.")}</p> }.into_any()
            } else {
                let goods = of.into_iter().map(|i| item(i, shop.coins, shop.signed_in, locale)).collect_view();
                view! { <ul class="hp-goods">{goods}</ul> }.into_any()
            };
            view! { <div data-shelf=*kind hidden=at != 0>{body}</div> }
        })
        .collect_view();
    let body = view! {
        <div data-hubpage="shop">
            {balance}
            <div class="hp-kinds" role="group" aria-label=t.s("steam-shop-kinds", "Shop categories")>{keys}</div>
            {shelves}
        </div>
    };
    let view = frame(
        Frame {
            path: "/games/shop",
            title: Some(title),
            sub: Sub::Store { q: String::new() },
            pending: shell,
            class: "hp-page hp-store",
        },
        body,
    );
    let head = head(
        "Points shop",
        "Spend points on cosmetics for your profile and games, then choose which to wear.",
        "/games/shop",
    );
    Some(Drawn { view, head: Some(head), status: 200 })
}

pub fn membership_asks(_: &Address) -> Vec<String> {
    vec!["/api/store/membership".to_owned()]
}

/// `TIER_RANK` in the order of the plans.
const TIERS: [&str; 4] = ["free", "starter", "pro", "enterprise"];
const PRICES: [&str; 4] = ["$0", "$20", "$100", "Custom"];

/// What a plan's card does for this reader (`planAction`).
fn action(at: usize, current: Option<&str>) -> AnyView {
    let t = use_t("games-hub");
    let held = current.and_then(|c| TIERS.iter().position(|t| *t == c));
    let still =
        |words: &str| view! { <span class="hp-still">{icon(Icon::Check, "")}{words.to_owned()}</span> }.into_any();
    if at == 3 {
        return view! {
            <a data-slot="button" data-variant="default" class=button(Variant::Default)
                href="mailto:team@rmhstudios.com?subject=Enterprise%20plan">
                {t.s("steam-membership-contact", "Contact us")}
            </a>
        }
        .into_any();
    }
    let Some(held) = held else {
        return view! {
            <a data-slot="button" data-variant="primary" class=button(Variant::Primary) href=sign_in("/games/membership")>
                {t.s("steam-membership-signin", "Sign in")}
            </a>
        }
        .into_any();
    };
    if held == at {
        return still(t.s("steam-membership-current", "Current plan"));
    }
    if held > at || at == 0 {
        return still(t.s("steam-membership-included", "Included"));
    }
    let words = if held == 0 {
        t.s("steam-membership-subscribe", "Subscribe")
    } else {
        t.s("steam-membership-upgrade", "Upgrade")
    };
    view! {
        <button type="button" data-slot="button" data-variant="primary" class=button(Variant::Primary) data-plan=TIERS.get(at).copied()>
            {words}
        </button>
    }
    .into_any()
}

pub fn membership(address: &Address, answers: &Answers) -> Option<Drawn> {
    let found: Membership = answers.found(0)?;
    let t = use_t("games-hub");
    let title = t.s("steam-membership-title", "Membership");
    let shell = pending(answers, 1);
    let tier = found.tier.as_deref();
    let paying = tier.is_some_and(|tier| tier != "free");
    let status = address.query("status").and_then(|status| match status {
        "success" => {
            Some(t.s("steam-membership-success", "Thanks. Your membership is being set up and will show here shortly."))
        }
        "cancelled" => Some(t.s("steam-membership-cancelled", "Checkout was cancelled. You were not charged.")),
        _ => None,
    });
    let plans = (0..4)
        .map(|at| {
            let (name, period, holds) = store_member::plan(at);
            let holds = holds.into_iter().map(|h| view! { <li>{icon(Icon::Check, "")}{h}</li> }).collect_view();
            view! {
                <li class="hp-plan" data-featured=(at == 2).then_some("")>
                    <h2>{name}</h2>
                    <p class="hp-price"><b dir="ltr">{PRICES.get(at).copied()}</b><span>{period}</span></p>
                    <ul>{holds}</ul>
                    <div class="hp-act">{action(at, tier)}</div>
                </li>
            }
        })
        .collect_view();
    let failed = use_t("site").s("membership-action-failed", "Could not reach billing. Try again.");
    let body = view! {
        <div data-hubpage="membership" data-failed=failed>
            <div class="hp-terms">
                <p>{t.s("steam-membership-sub", "Billed monthly, cancel anytime. Checkout is handled by Stripe.")}</p>
                {paying.then(|| {
                    view! {
                        <button type="button" data-slot="button" data-variant="default" class=button(Variant::Default) data-portal="">
                            {t.s("steam-membership-billing", "Manage billing")}
                        </button>
                    }
                })}
            </div>
            {status.map(|words| view! { <p class="hp-first" role="status">{words}</p> })}
            <ul class="hp-plans">{plans}</ul>
        </div>
    };
    let view = frame(
        Frame {
            path: "/games/membership",
            title: Some(title),
            sub: Sub::Store { q: String::new() },
            pending: shell,
            class: "hp-page hp-store",
        },
        body,
    );
    let head = head(
        "Membership",
        "What an RMH Studios membership includes and what it costs, billed monthly and yours to cancel at any time.",
        "/games/membership",
    );
    Some(Drawn { view, head: Some(head), status: 200 })
}
