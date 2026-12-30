//! /store as a vending machine (`app/routes/_site/store/index.tsx`, `components/shop/ShopPanel.tsx`): one category is
//! a set of shelves, each item a slot with a code. The other tabs are still React's page.
//!
//! References (ideas only): RetroCast Now (weather.com/retro), one fixed readout that names what is chosen;
//! Stripe's BFCM machine (stripe.com), a single machine filling the frame, read off its own fittings;
//! teenage.engineering, equal square keys with small legends.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use serde::Deserialize;

use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::address::segment;
use crate::avatar;
use crate::calc::html::esc;
use crate::calc::store::{coin, coins};
use crate::i18n::{Locale, T, use_t};
use crate::layout::{Waiting, early};
use crate::ui::button::{Size, Variant};
use crate::ui::{PageTabs, Tab};
use crate::viewer::{User, Viewer};

/// `KIND_ORDER` in `lib/shop/kinds.ts`: the order gives each category its letter.
pub const KINDS: [(&str, &str, &str); 8] = [
    ("NAME_COLOR", "shop-kind-name-color", "Name colors"),
    ("AVATAR_FRAME", "shop-kind-avatar-frame", "Frames"),
    ("BADGE", "shop-kind-badge", "Badges"),
    ("POST_FLAIR", "shop-kind-post-flair", "Flair"),
    ("BANNER", "shop-kind-banner", "Banners"),
    ("PET", "shop-kind-pet", "Pets"),
    ("THEME", "shop-kind-profile-theme", "Profile themes"),
    ("SITE_THEME", "shop-kind-site-theme", "Site themes"),
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Shop {
    pub coins: i64,
    pub items: Vec<Item>,
    pub signed_in: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Item {
    pub id: String,
    pub kind: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub price: i64,
    pub rarity: String,
    #[serde(default)]
    pub data: Art,
    #[serde(default)]
    pub requires_tier: Option<String>,
    #[serde(default)]
    pub owned: bool,
    #[serde(default)]
    pub equipped: bool,
}

#[derive(Default, Deserialize)]
pub(super) struct Art {
    color: Option<String>,
    gradient: Option<String>,
}

/// What the build drew from React's components (`store()` in `scripts/web-rs/data.ts`).
#[derive(Deserialize)]
pub(super) struct Built {
    art: HashMap<String, Drawing>,
    rarity: Vec<(String, String)>,
    /// What may be sold on the market, with its lowest price.
    pub floors: HashMap<String, i64>,
    #[serde(rename = "maxPrice")]
    pub max_price: i64,
    #[serde(default)]
    pub features: Vec<(String, String)>,
}

#[derive(Default, Deserialize)]
struct Drawing {
    picture: String,
    accent: Option<(String, String)>,
    stage: Option<String>,
    apply: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct Wishes {
    items: Vec<Wish>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Wish {
    entity_type: String,
    entity_id: String,
}

/// Which drawer an address opens: a link about one gated feature opens the plans.
pub(super) fn tab_of(address: &Address) -> &str {
    address.query("tab").unwrap_or(if address.query("feature").is_some() { "membership" } else { "shop" })
}

/// Whose storefront this is: `/store/:userid`, or `seller=` when the storefront is drawn again.
pub(super) fn seller_of(address: &Address) -> Option<&str> {
    Some(address.param("userid")).filter(|id| !id.is_empty()).or_else(|| address.query("seller"))
}

pub fn asks(address: &Address) -> Vec<String> {
    let mut asks = vec!["/api/shop".to_owned()];
    if let Some(seller) = seller_of(address) {
        asks.push(format!("/api/storefront/creator/{}", segment(seller)));
        return asks;
    }
    match tab_of(address) {
        "market" => asks.extend(super::store_market::asks(address)),
        "cards" => asks.push("/api/store/cards".to_owned()),
        "products" => asks.push("/api/store/products".to_owned()),
        "daily" => asks.push("/api/shop/daily".to_owned()),
        "membership" => asks.push("/api/store/membership".to_owned()),
        _ => {}
    }
    asks
}

pub fn member_asks(address: &Address) -> Vec<String> {
    if seller_of(address).is_some() {
        return Vec::new();
    }
    match tab_of(address) {
        "market" => super::store_market::member_asks(address),
        "shop" => vec!["/api/wishlist".to_owned()],
        "daily" => vec!["/api/wishlist".to_owned(), "/api/shop/loadouts".to_owned()],
        _ => Vec::new(),
    }
}

/// Puts the reader's wishlist on `ctx`, if it is the answer after the drawer's own.
pub(super) fn wished(ctx: &mut Ctx, answers: &Answers, at: usize) {
    // A wishlist that did not come leaves the hearts unset, as React leaves them out.
    let wishes = (answers.0.len() > at + 1).then(|| answers.found::<Wishes>(at)).flatten();
    ctx.wished = wishes
        .into_iter()
        .flat_map(|w| w.items)
        .filter(|w| w.entity_type == "shop_item")
        .map(|w| w.entity_id)
        .collect();
}

fn kind_at(address: &Address) -> usize {
    let asked = address.query("kind");
    KINDS.iter().position(|(id, _, _)| Some(*id) == asked).unwrap_or(0)
}

/// A chip of `components/ui/filter-chips.tsx`.
const CHIP: &str =
    "store-cat inline-flex min-h-11 shrink-0 items-center gap-1.5 rounded-full px-3.5 text-sm whitespace-nowrap";

/// `ui::button::html`, which only the browser's build has.
pub(super) fn button(variant: &str, class: &str, act: &str, label: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#""><span data-slot="button-label" class="contents">"#,
        &esc(label),
        "</span></button>",
    ]
    .concat()
}

/// The words and figures every slot is drawn with.
pub(super) struct Ctx {
    pub t: T,
    pub locale: &'static str,
    pub signed_in: bool,
    pub balance: i64,
    pub user: Option<User>,
    wished: HashSet<String>,
    pub built: Built,
}

impl Ctx {
    pub fn figure(&self, amount: i64) -> String {
        coins(self.locale, amount)
    }

    /// `CoinAmount`.
    pub fn amount(&self, amount: i64) -> String {
        [
            r#"<span data-slot="coin-amount" class="store-coins">"#,
            &coin("store-coin"),
            &self.figure(amount),
            r#"<span class="sr-only"> "#,
            &esc(self.t.s("coins-unit", "coins")),
            "</span></span>",
        ]
        .concat()
    }

    pub fn rarity(&self, id: &str) -> &'static str {
        let t = self.t;
        match id {
            "uncommon" => t.s("rarity-uncommon", "Uncommon"),
            "rare" => t.s("rarity-rare", "Rare"),
            "epic" => t.s("rarity-epic", "Epic"),
            "legendary" => t.s("rarity-legendary", "Legendary"),
            "mythic" => t.s("rarity-mythic", "Mythic"),
            "exotic" => t.s("rarity-exotic", "Exotic"),
            _ => t.s("rarity-common", "Common"),
        }
    }

    pub fn rank(&self, rarity: &str) -> usize {
        self.built.rarity.iter().position(|(id, _)| id == rarity).unwrap_or(0)
    }

    pub fn rarity_mark(&self, rarity: &str) -> String {
        let color = self.built.rarity.get(self.rank(rarity)).map_or("", |(_, c)| c);
        [
            r#"<span data-slot="rarity-mark" class="store-rarity"><span aria-hidden="true" style="background:"#,
            &esc(color),
            r#""></span>"#,
            &esc(self.rarity(rarity)),
            "</span>",
        ]
        .concat()
    }

    /// The paint of a name that is sold.
    fn ink(art: &Art) -> String {
        match (&art.gradient, &art.color) {
            (Some(g), _) => {
                format!("background-image:{g};-webkit-background-clip:text;background-clip:text;color:transparent")
            }
            (None, Some(c)) => format!("color:{c}"),
            _ => String::new(),
        }
    }

    fn name(&self) -> &str {
        let name = self.user.as_ref().and_then(|u| u.name.as_deref()).filter(|n| !n.is_empty());
        name.unwrap_or_else(|| self.t.s("stage-your-name", "Your name"))
    }

    /// The item as worn: a name colour on the reader's name, a frame round their face, else what the build drew.
    pub fn picture(&self, item: &Item) -> String {
        let art = &item.data;
        let inner = match item.kind.as_str() {
            "NAME_COLOR" => [r#"<span style=""#, &esc(&Self::ink(art)), r#"">"#, &esc(self.name()), "</span>"].concat(),
            "AVATAR_FRAME" => {
                let paint = art.gradient.as_deref().or(art.color.as_deref()).unwrap_or_default();
                let image = self.user.as_ref().and_then(|u| u.image.as_deref());
                [
                    r#"<span class="store-face" data-framed="true" style="background:"#,
                    &esc(paint),
                    r#"">"#,
                    &avatar::html(image, self.name(), 48, "store-avatar"),
                    "</span>",
                ]
                .concat()
            }
            _ => return self.built.art.get(&item.id).map(|d| d.picture.clone()).unwrap_or_default(),
        };
        let kind = if item.kind == "NAME_COLOR" { "store-named" } else { "store-framed" };
        [r#"<span data-slot="item-picture" class=""#, kind, r#""><span aria-hidden="true">"#, &inner, "</span></span>"]
            .concat()
    }

    /// The slot's picture (or the art inside it) shown again. The dialog's copy is filled in by the browser
    /// (`data-copy`) so nothing is sent twice; the one item standing in front is drawn filled.
    fn again(&self, item: &Item, class: &str, whole: bool, filled: bool) -> String {
        let held = if filled {
            let picture = self.picture(item);
            if whole {
                picture
            } else {
                let inner = picture.split_once('>').and_then(|(_, rest)| rest.strip_suffix("</span>"));
                inner.map(str::to_owned).unwrap_or(picture)
            }
        } else {
            String::new()
        };
        let what = if whole { "picture" } else { "art" };
        [r#"<span class=""#, class, r#"" data-copy=""#, what, r#"" aria-hidden="true">"#, &held, "</span>"].concat()
    }

    /// `ItemStage`: the item on the reader's own profile, a site theme as a small site, else its picture.
    pub fn stage(&self, item: &Item, filled: bool) -> String {
        let drawing = self.built.art.get(&item.id);
        if let Some(stage) = drawing.and_then(|d| d.stage.as_ref()) {
            return stage.clone();
        }
        let kind = item.kind.as_str();
        // What the slot already holds is copied in when the dialog opens (`data-copy`), not sent twice.
        if !matches!(kind, "NAME_COLOR" | "AVATAR_FRAME" | "BADGE" | "BANNER" | "PET" | "THEME") {
            return self.again(item, "store-alone", true, filled);
        }
        let user = self.user.as_ref();
        let name = self.name();
        let paint = item.data.gradient.as_deref().or(item.data.color.as_deref()).unwrap_or_default();
        let mut out = [
            r#"<div role="img" aria-label=""#,
            &esc(&self.t.with("stage-label", "{{name}}, shown on your profile", &[("name", &item.name)])),
            r#"" data-slot="item-stage" data-no-twemoji="true" class="store-stage">"#,
        ]
        .concat();
        let backdrop = match kind {
            "BANNER" => Some(paint),
            // A theme without its own gradient keeps the one its picture was drawn with.
            "THEME" => item.data.gradient.as_deref(),
            _ => None,
        };
        if let Some(backdrop) = backdrop {
            out.push_str(
                &[r#"<span class="store-banner" style="background:"#, &esc(backdrop), r#""></span>"#].concat(),
            );
        } else if kind == "THEME" {
            out.push_str(&self.again(item, "store-banner", true, filled));
        }
        out.push_str(r#"<span class="store-who"><span class="store-face""#);
        if kind == "AVATAR_FRAME" {
            out.push_str(&[r#" data-framed="true" style="background:"#, &esc(paint), "\""].concat());
        }
        out.push('>');
        out.push_str(&avatar::html(user.and_then(|u| u.image.as_deref()), name, 48, "store-avatar"));
        if kind == "PET" {
            out.push_str(&self.again(item, "store-pet", false, filled));
        }
        out.push_str(r#"</span><span class="store-said"><span class="store-person"><span class="t-heading" style=""#);
        if kind == "NAME_COLOR" {
            out.push_str(&esc(&Self::ink(&item.data)));
        }
        out.push_str(&["\">", &esc(name), "</span>"].concat());
        if kind == "BADGE" {
            out.push_str(&self.again(item, "store-badge", false, filled));
        }
        out.push_str("</span>");
        if let Some(handle) = user.and_then(|u| u.handle.as_deref()) {
            out.push_str(&[r#"<span class="t-meta" dir="ltr">@"#, &esc(handle), "</span>"].concat());
        }
        out.push_str("</span>");
        if let Some((accent, ink)) = drawing.and_then(|d| d.accent.as_ref()) {
            out.push_str(
                &[
                    r#"<span aria-hidden="true" class="store-follow" style="background:"#,
                    &esc(accent),
                    ";color:",
                    &esc(ink),
                    r#"">"#,
                    &esc(self.t.s("stage-follow", "Follow")),
                    "</span>",
                ]
                .concat(),
            );
        }
        out.push_str("</span></div>");
        out
    }

    fn state(&self, item: &Item) -> String {
        if item.equipped {
            [r#"<span class="store-state" data-state="on">"#, &esc(self.t.s("equipped", "Equipped")), "</span>"]
                .concat()
        } else if item.owned {
            [r#"<span class="store-state" data-state="owned">"#, &esc(self.t.s("shop-owned", "Owned")), "</span>"]
                .concat()
        } else {
            self.amount(item.price)
        }
    }

    /// The item's dialog, as `ItemDialog` lays it out.
    fn dialog(&self, item: &Item, kind: &str, filled: bool) -> String {
        let t = self.t;
        let short = (item.price - self.balance).max(0);
        let mut facts = vec![
            (t.s("shop-fact-kind", "Kind"), esc(kind)),
            (t.s("shop-fact-rarity", "Rarity"), esc(self.rarity(&item.rarity))),
        ];
        if let Some(tier) = item.requires_tier.as_deref() {
            let label = match tier {
                "starter" => "Pro",
                "pro" => "Max",
                "enterprise" => "Enterprise",
                _ => "Free",
            };
            facts.push((t.s("shop-fact-plan", "Needs plan"), label.to_owned()));
        }
        facts.push((t.s("shop-fact-price", "Price"), self.amount(item.price)));
        if self.signed_in {
            facts.push(if item.owned {
                let said = if item.equipped { t.s("equipped", "Equipped") } else { t.s("shop-owned", "Owned") };
                (t.s("shop-fact-status", "Status"), esc(said))
            } else {
                (t.s("shop-fact-balance", "Your balance"), self.amount(self.balance))
            });
        }
        let facts: String = facts
            .iter()
            .map(|(label, value)| [r#"<div><dt>"#, &esc(label), "</dt><dd>", value, "</dd></div>"].concat())
            .collect();

        let note = if item.owned {
            String::new()
        } else if !self.signed_in {
            t.s("shop-note-signin", "Sign in to buy this with coins.").to_owned()
        } else if short > 0 {
            let key = if short == 1 { "shop-note-short_one" } else { "shop-note-short_other" };
            let english =
                if short == 1 { "You need {{formatted}} more coin." } else { "You need {{formatted}} more coins." };
            t.with(key, english, &[("formatted", &self.figure(short))]).into_owned()
        } else {
            String::new()
        };

        let primary = Variant::Primary.class(Size::Default);
        let plain = Variant::Default.class(Size::Default);
        let link = |variant: &str, class: &str, href: &str, label: &str| {
            [
                r#"<a data-slot="button" data-variant=""#,
                variant,
                r#"" class=""#,
                class,
                r#"" href=""#,
                href,
                r#"">"#,
                &esc(label),
                "</a>",
            ]
            .concat()
        };
        let apply = self.built.art.get(&item.id).and_then(|d| d.apply.as_ref());
        let actions = if !self.signed_in {
            link("primary", primary, "/login", t.s("shop-sign-in", "Sign in"))
        } else if item.owned && item.kind == "SITE_THEME" {
            apply.map_or_else(String::new, |theme| {
                button("primary", primary, "theme", t.s("shop-site-theme-apply", "Apply theme")).replacen(
                    "<button ",
                    &[
                        r#"<button data-theme=""#,
                        &esc(&theme.to_string()),
                        r#"" data-remove=""#,
                        &esc(t.s("shop-site-theme-remove", "Remove theme")),
                        r#"" data-applied=""#,
                        &esc(t.s("shop-site-theme-applied", "Theme applied")),
                        r#"" data-removed=""#,
                        &esc(t.s("shop-site-theme-removed", "Back to your edition")),
                        "\" ",
                    ]
                    .concat(),
                    1,
                )
            })
        } else if item.owned {
            let label = if item.equipped { t.s("shop-unequip", "Unequip") } else { t.s("equip", "Equip") };
            let act = if item.equipped { "unequip" } else { "equip" };
            button("primary", primary, act, label)
        } else {
            let first = if short > 0 {
                link("default", plain, "/wallet", t.s("shop-open-wallet", "Open wallet"))
            } else {
                self.wish(&item.id)
            };
            let price = self.figure(item.price);
            let (key, english) = if item.price == 1 {
                ("shop-buy-for_one", "Buy for {{price}} coin")
            } else {
                ("shop-buy-for_other", "Buy for {{price}} coins")
            };
            let mut buy = button("primary", primary, "buy", &t.with(key, english, &[("price", &price)]));
            if short > 0 {
                buy = buy.replacen("<button ", "<button disabled ", 1);
            }
            first + &buy
        };

        let mut out =
            [r#"<div class="store-head"><h2 data-dialog-title class="t-heading">"#, &esc(&item.name), "</h2>"].concat();
        if !item.description.is_empty() {
            out.push_str(&[r#"<p data-dialog-description class="t-body">"#, &esc(&item.description), "</p>"].concat());
        }
        out.push_str(&["</div>", &self.stage(item, filled), r#"<dl class="store-facts">"#, &facts, "</dl>"].concat());
        if !note.is_empty() {
            out.push_str(&[r#"<p class="store-note t-body" aria-live="polite">"#, &esc(&note), "</p>"].concat());
        }
        out.push_str(&[r#"<div class="store-actions">"#, &actions, "</div>"].concat());
        out
    }

    /// `ShopWishButton`.
    pub fn wish(&self, id: &str) -> String {
        let w = use_t("c-wishlist");
        let on = self.wished.contains(id);
        let (label, other) = (w.s("wish", "Wishlist"), w.s("wished", "Wishlisted"));
        let (label, other) = if on { (other, label) } else { (label, other) };
        let plain = Variant::Default.class(Size::Default);
        button("default", plain, "wish", label).replacen(
            "<button ",
            &[
                r#"<button aria-pressed=""#,
                if on { "true" } else { "false" },
                r#"" data-other=""#,
                &esc(other),
                r#"" data-added=""#,
                &esc(w.s("added", "Added to wishlist")),
                r#"" data-failed=""#,
                &esc(w.s("error", "Couldn't update your wishlist")),
                "\" ",
            ]
            .concat(),
            1,
        )
    }

    fn slot(&self, item: &Item, code: &str, kind: &str, chosen: bool) -> String {
        [
            r#"<li data-price=""#,
            &item.price.to_string(),
            r#"" data-rank=""#,
            &self.rank(&item.rarity).to_string(),
            r#"" data-owned=""#,
            if item.owned { "1" } else { "0" },
            r#""><button type="button" class="store-slot" data-slot="product-tile" aria-haspopup="dialog" "#,
            if chosen { r#"data-chosen="" aria-current="true" "# } else { "" },
            r#"data-code=""#,
            code,
            r#"" data-item=""#,
            &esc(&item.id),
            r#""><span class="store-window" aria-hidden="true"><span class="store-good">"#,
            &self.picture(item),
            r#"</span></span><span class="store-name">"#,
            &esc(&item.name),
            "</span>",
            &self.rarity_mark(&item.rarity),
            r#"<span class="store-tag">"#,
            &self.state(item),
            r#"</span><span class="store-code">"#,
            code,
            "</span></button><template>",
            &self.dialog(item, kind, false),
            "</template></li>",
        ]
        .concat()
    }
}

/// The one item standing in front, huge: its code, its price and what can be done with it. `inner` is what its dialog
/// shows; the browser puts another slot's there.
pub(super) fn front<E: IntoView>(id: &str, code: &str, price: &str, inner: &str, extra: E) -> impl IntoView + use<E> {
    let m = use_t("site");
    // "View" stands in the row of actions, beside Equip or Buy.
    let more = [
        r#"<button type="button" data-slot="button" data-variant="default" class="store-more "#,
        Variant::Default.class(Size::Default),
        r#"" data-act="details">"#,
        &esc(m.s("store-machine-view", "View")),
        "</button></div>",
    ]
    .concat();
    let inner = match inner.rfind("</div>") {
        Some(at) if inner.contains(r#"<div class="store-actions">"#) => [&inner[..at], &more].concat(),
        _ => inner.to_owned(),
    };
    view! {
        <section class="store-front" aria-label=m.s("store-machine-panel", "Chosen item") data-front=id.to_owned()>
            <div class="store-front__top">
                <output class="store-lcd" data-none=m.s("store-machine-none", "No slot {{code}}") inner_html=code.to_owned()></output>
                <span class="store-front__price" inner_html=price.to_owned()></span>
            </div>
            <div class="store-front__item" inner_html=inner></div>
            {extra}
        </section>
    }
}

/// What every drawer is drawn with: the catalogue with the reader's balance first, the build's list last.
pub(super) fn context(answers: &Answers) -> Option<(Ctx, Vec<Item>)> {
    let shop: Shop = answers.found(0)?;
    let built: Built = answers.found(answers.0.len().checked_sub(1)?)?;
    let ctx = Ctx {
        t: use_t("feed"),
        locale: use_context::<Locale>().map_or("en", |l| l.code),
        signed_in: shop.signed_in,
        balance: shop.coins,
        user: use_context::<StoredValue<Viewer>>().and_then(|v| v.with_value(|v| v.user.clone())),
        wished: HashSet::new(),
        built,
    };
    Some((ctx, shop.items))
}

/// The balance and the way to the wallet, as the header of React's page holds them.
pub(super) fn purse(ctx: &Ctx) -> impl IntoView + use<> {
    let m = use_t("site");
    if ctx.signed_in {
        view! {
            <p class="store-window-coins">
                <span class="store-legend">{m.s("store-balance-label", "Your balance")}</span>
                <span class="store-balance" inner_html=ctx.amount(ctx.balance)></span>
            </p>
            <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href="/wallet">
                {m.s("store-wallet", "Wallet")}
            </a>
        }
        .into_any()
    } else {
        view! {
            <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href="/login">
                {ctx.t.s("shop-sign-in", "Sign in")}
            </a>
        }
        .into_any()
    }
}

/// Everything under the sign and the doors, drawn here for the page and again for a change of shelves or a purchase.
fn machine(address: &Address, answers: &Answers) -> Option<AnyView> {
    if early() {
        return Some(
            view! {
                <div class="store-body">
                    <div class="store-floor">
                        <Waiting height="34rem" />
                        <Waiting count=9 class="store-shelves" height="11rem" />
                    </div>
                </div>
            }
            .into_any(),
        );
    }
    if seller_of(address).is_some() {
        return super::store_seller::storefront(answers);
    }
    match tab_of(address) {
        "market" => super::store_market::market(address, answers),
        "cards" => super::store_lists::cards(answers),
        "products" => super::store_lists::products(answers),
        "daily" => super::store_daily::daily(answers),
        "membership" => super::store_member::membership(address, answers),
        _ => shop(address, answers),
    }
}

/// The Shop tab: one category's shelves and the control panel.
fn shop(address: &Address, answers: &Answers) -> Option<AnyView> {
    let (mut ctx, shelved) = context(answers)?;
    wished(&mut ctx, answers, 1);
    let t = ctx.t;
    let m = use_t("site");
    let at = kind_at(address);
    let (kind_id, key, english) = KINDS[at];
    let kind = t.s(key, english);
    // A code is the item's place in the order by rarity, so sorting the shelves never renames a slot.
    let mut items: Vec<&Item> = shelved.iter().filter(|i| i.kind == kind_id).collect();
    items.sort_by_key(|i| (ctx.rank(&i.rarity), i.price));
    let letter = char::from(b'A' + at as u8);
    let count = items.len();
    let slots: String =
        items.iter().enumerate().map(|(n, i)| ctx.slot(i, &format!("{letter}{}", n + 1), kind, n == 0)).collect();

    let cats = KINDS
        .iter()
        .enumerate()
        .map(|(n, (id, key, english))| {
            let on = if n == at {
                "bg-(--lq-pool-2) font-semibold text-site-text"
            } else {
                "font-medium text-site-text-muted hover:text-site-text"
            };
            view! {
                <a
                    class=format!("{CHIP} {on}")
                    data-kind=*id
                    href=format!("/store?kind={id}")
                    aria-current=(n == at).then_some("true")
                >
                    <span class="store-cat__letter" aria-hidden="true">
                        {char::from(b'A' + n as u8).to_string()}
                    </span>
                    <span>{t.s(key, english)}</span>
                </a>
            }
        })
        .collect_view();
    let said = t.count("shop-count", "{{count}} item", "{{count}} items", count);
    let one = t.s("shop-count_one", "{{count}} item");
    let many = t.s("shop-count_other", "{{count}} items");
    let show = ctx.signed_in.then(|| {
        view! {
            <select class="store-select" data-slot="select" data-show="" aria-label=t.s("shop-show-label", "Show")>
                <option value="all">{t.s("shop-show-all", "All items")}</option>
                <option value="owned">{t.s("shop-show-owned", "Owned")}</option>
                <option value="unowned">{t.s("shop-show-unowned", "Not owned")}</option>
            </select>
        }
    });
    let window = purse(&ctx);
    let tray = view! {
        <div
            class="store-tray"
            role="region"
            aria-label=m.s("store-machine-tray", "Tray")
            data-equip=t.s("equip", "Equip")
            data-view=m.s("store-machine-view", "View")
        >
            <span class="store-legend">{m.s("store-machine-tray", "Tray")}</span>
            <div class="store-hatch"></div>
        </div>
    };
    let first = items.first().map(|item| {
        let code = format!("{letter}1");
        front(&item.id, &code, &ctx.state(item), &ctx.dialog(item, kind, true), tray)
    });
    let empty = |owned: bool, title: &'static str, text: &'static str| {
        view! {
            <div class="store-empty" data-empty=if owned { "owned" } else { "other" } hidden=true>
                <p class="t-heading">{title}</p>
                <p class="t-body">{text}</p>
                <button type="button" data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) data-act="show-all">
                    {t.s("shop-empty-action", "Show all items")}
                </button>
            </div>
        }
    };

    Some(
        view! {
        <div class="store-body" data-store=kind_id data-query=format!("kind={kind_id}") data-one=one data-many=many>
            <div class="store-top">{window}</div>
            <div class="store-floor">
                {first}
                <div class="store-cabinet">
                    <nav class="store-cats" data-slot="filter-chips" aria-label=t.s("shop-categories-label", "Shop categories")>
                        {cats}
                    </nav>
                    <div class="store-controls" data-slot="page-controls">
                        <form class="store-code-form" novalidate>
                            <input
                                class="store-select store-code-field"
                                data-slot="input"
                                maxlength="4"
                                autocomplete="off"
                                autocapitalize="characters"
                                spellcheck="false"
                                placeholder=m.s("store-machine-idle", "Type a code")
                                aria-label=m.s("store-machine-idle", "Type a code")
                            />
                            <button
                                type="submit"
                                data-slot="button"
                                data-variant="default"
                                class=format!("{} store-open", Variant::Default.class(Size::Default))
                            >
                                {m.s("store-machine-open", "Open")}
                            </button>
                        </form>
                        {show}
                        <select class="store-select" data-slot="select" data-sort="" aria-label=t.s("shop-sort-label", "Sort")>
                            <option value="rarity">{t.s("shop-sort-rarity", "Rarity")}</option>
                            <option value="price_asc">{t.s("shop-sort-price-asc", "Price: low to high")}</option>
                            <option value="price_desc">{t.s("shop-sort-price-desc", "Price: high to low")}</option>
                        </select>
                        <p class="store-count t-meta" aria-live="polite">{said.into_owned()}</p>
                    </div>
                    <div class="store-glass">
                        <ul class="store-shelves" aria-label=kind inner_html=slots></ul>
                        {empty(
                            true,
                            t.s("shop-empty-owned-title", "Nothing owned here yet"),
                            t.s("shop-empty-owned-desc", "You own nothing in this category. Show all items to see what is for sale."),
                        )}
                        {empty(
                            false,
                            t.s("shop-empty-title", "Nothing to show"),
                            t.s("shop-empty-desc", "You own everything in this category."),
                        )}
                    </div>
                </div>
            </div>
        </div>
    }
    .into_any(),
    )
}

pub fn page(address: &Address, answers: &Answers) -> Option<Drawn> {
    let body = machine(address, answers)?;
    let m = use_t("site");
    let daily = use_t("f-economy-plus");
    let current = tab_of(address).to_owned();
    // A storefront is its seller's page: their name is its title, and it has no drawers to choose from.
    let seller = seller_of(address).is_some();
    let title = if seller { super::store_seller::title(answers)? } else { m.s("store-title", "Store").to_owned() };
    let width = crate::layout::poster(&title);
    let tabs = [
        ("shop", m.s("store-tab-shop", "Shop")),
        ("market", m.s("store-tab-market", "Market")),
        ("cards", m.s("store-tab-cards", "Cards")),
        ("products", m.s("store-tab-products", "Products")),
        ("daily", daily.s("store-tab-daily", "Daily")),
        ("membership", m.s("store-tab-membership", "Membership")),
    ]
    .into_iter()
    .map(|(id, label)| Tab { label: label.to_owned(), to: format!("/store?tab={id}"), current: id == current })
    .collect::<Vec<_>>();
    drawn(view! {
        <div data-slot="site-main-column" class="store w-full min-w-0 pb-dock">
            <span hidden data-shell-margin="off" data-shell-wide=""></span>
            <header data-slot="page-header" class="store-sign">
                <h1 class="store-sign__name" style=width>{title}</h1>
            </header>
            {(!seller).then(|| view! { <div class="store-doors"><PageTabs label=m.s("store-title", "Store") tabs=tabs /></div> })}
            {body}
        </div>
    })
}

/// The machine alone, for a change of category and after a purchase.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    drawn(machine(address, answers)?)
}
