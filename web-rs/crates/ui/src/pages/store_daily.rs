//! The Daily tab (`components/wallet/DailyShopPanel.tsx`): today's set, a bundle of three filled in front, and the
//! saved looks under it.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::store::{Ctx, Item, context, purse, wished};
use crate::calc::html::esc;
use crate::i18n::use_t;
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Daily {
    items: Vec<Item>,
    bundle: Bundle,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Bundle {
    size: usize,
    discount_pct: i64,
}

#[derive(Deserialize)]
struct Loadouts {
    loadouts: Vec<Loadout>,
}

#[derive(Deserialize)]
struct Loadout {
    id: String,
    name: String,
    items: Vec<Worn>,
    active: bool,
}

#[derive(Deserialize)]
struct Worn {
    name: String,
}

fn tile(ctx: &Ctx, item: &Item) -> String {
    let t = use_t("f-economy-plus");
    let id = esc(&item.id);
    let price = item.price.to_string();
    let plain = Variant::Default.class(Size::Default);
    let actions = if item.owned {
        [r#"<span class="store-state">"#, &esc(t.s("daily-owned", "Owned")), "</span>"].concat()
    } else if ctx.signed_in {
        let buy = if item.price == 1 {
            t.with("daily-buy-aria_one", "Buy {{name}} for {{price}} coin", &[("name", &item.name), ("price", &price)])
        } else {
            t.with(
                "daily-buy-aria_other",
                "Buy {{name}} for {{price}} coins",
                &[("name", &item.name), ("price", &price)],
            )
        };
        [
            r#"<button type="button" data-slot="button" data-variant="default" class="store-bundle-add "#,
            plain,
            r#"" data-daily="pick" aria-pressed="false" data-other=""#,
            &esc(t.s("bundle-in", "In bundle")),
            r#""><span data-slot="button-label">"#,
            &esc(t.s("bundle-add", "Add to bundle")),
            r#"</span></button><button type="button" data-slot="button" data-variant="default" class=""#,
            plain,
            r#"" data-daily="buy" aria-label=""#,
            &esc(&buy),
            r#"">"#,
            &esc(t.s("daily-buy", "Buy")),
            "</button>",
            &ctx.wish(&item.id),
        ]
        .concat()
    } else {
        String::new()
    };
    [
        r#"<li class="store-tile store-daily" data-item=""#,
        &id,
        r#"" data-price=""#,
        &price,
        r#"" data-name=""#,
        &esc(&item.name),
        r#""><span class="store-good" aria-hidden="true">"#,
        &ctx.picture(item),
        r#"</span><span class="store-name">"#,
        &esc(&item.name),
        "</span>",
        &ctx.rarity_mark(&item.rarity),
        r#"<span class="store-legend">"#,
        &esc(&item.description),
        r#"</span><span class="store-tag">"#,
        &ctx.amount(item.price),
        r#"</span><span class="store-daily__actions">"#,
        &actions,
        "</span></li>",
    ]
    .concat()
}

pub(super) fn daily(answers: &Answers) -> Option<AnyView> {
    let (mut ctx, _) = context(answers)?;
    let found: Daily = answers.found(1)?;
    wished(&mut ctx, answers, 2);
    let saved: Option<Loadouts> = (answers.0.len() > 4).then(|| answers.found(3)).flatten();
    let t = use_t("f-economy-plus");
    let (size, pct) = (found.bundle.size, found.bundle.discount_pct);
    let tiles: String = found.items.iter().map(|item| tile(&ctx, item)).collect();
    let bays = (1..=size)
        .map(|n| {
            view! {
                <li>
                    <button type="button" class="store-bay" data-daily="drop" disabled>
                        <span aria-hidden="true">{n}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    let line =
        t.with("bundle-line", "Bundle any {{size}} and save {{pct}}%", &[("size", &size), ("pct", &pct)]).into_owned();
    let progress = t.s("bundle-progress", "{{n}} of {{size}} picked");
    let primary = Variant::Primary.class(Size::Default);
    let action = if ctx.signed_in {
        view! {
            <button
                type="button"
                data-slot="button"
                data-variant="primary"
                class=primary
                data-daily="bundle"
                data-one=t.s("bundle-buy-for_one", "Buy bundle for {{price}} coin")
                data-many=t.s("bundle-buy-for_other", "Buy bundle for {{price}} coins")
                data-empty=t.s("bundle-buy", "Buy bundle")
                disabled
            >
                {t.s("bundle-buy", "Buy bundle")}
            </button>
        }
        .into_any()
    } else {
        view! {
            <a data-slot="button" data-variant="primary" class=primary href="/login">
                {t.s("daily-sign-in", "Sign in to buy")}
            </a>
        }
        .into_any()
    };
    let loadouts = ctx.signed_in.then(|| looks(saved.map_or_else(Vec::new, |s| s.loadouts)));
    Some(
        view! {
            <div class="store-body" data-tab="daily" data-query="tab=daily">
                <div class="store-top">{purse(&ctx)}</div>
                <div class="store-floor">
                    <section class="store-front store-front--daily" aria-labelledby="daily-title">
                        <h2 id="daily-title" class="store-front__name">
                            {t.s("daily-title", "Today's featured items")}
                        </h2>
                        <p class="store-clock">
                            <span class="store-legend">{t.s("daily-rotates", "Rotates in")}</span>
                            <span class="store-clock__time" dir="ltr">"--:--:--"</span>
                        </p>
                        <p>{t.s("daily-lead", "A new set every day at midnight UTC. Each item stays in the shop at the same price.")}</p>
                        <div class="store-bundle" data-size=size data-pct=pct>
                            <p class="store-bundle__line">{line}</p>
                            <ul class="store-bays">{bays}</ul>
                            <p
                                class="store-bundle__said"
                                aria-live="polite"
                                data-none=t.s("bundle-hint-add", "Add items below to build a bundle.")
                                data-some=progress
                            >
                                {t.s("bundle-hint-add", "Add items below to build a bundle.")}
                            </p>
                            <div class="store-actions">{action}</div>
                        </div>
                    </section>
                    <ul class="store-shelves" data-slot="listing-rows" inner_html=tiles></ul>
                </div>
                {loadouts}
            </div>
        }
        .into_any(),
    )
}

/// The saved looks (C6): save the one being worn, put one back on, throw one away.
fn looks(loadouts: Vec<Loadout>) -> impl IntoView {
    let t = use_t("f-economy-plus");
    let name = t.s("lo-name", "Name this loadout");
    let full = loadouts.len() >= 10;
    let none = loadouts.is_empty();
    let rows = loadouts
        .into_iter()
        .map(|l| {
            let worn = l.items.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join(" · ");
            let delete = t.with("lo-delete-aria", "Delete loadout {{name}}", &[("name", &l.name)]).into_owned();
            view! {
                <li data-look=l.id>
                    <span class="store-row__what">
                        <span class="store-row__title">{l.name}</span>
                        <span class="store-legend">{worn}</span>
                    </span>
                    {l.active.then(|| view! { <span class="store-state">{t.s("lo-active", "Equipped")}</span> })}
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-daily="apply"
                        disabled=l.active
                    >
                        {t.s("lo-apply", "Apply")}
                    </button>
                    <button
                        type="button"
                        data-slot="button"
                        data-variant="default"
                        class=Variant::Default.class(Size::Default)
                        data-daily="forget"
                        aria-label=delete
                    >
                        "×"
                    </button>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="store-looks" aria-labelledby="loadouts-title">
            <h2 id="loadouts-title" class="t-heading">{t.s("lo-title", "Your loadouts")}</h2>
            <form class="store-look-form">
                <input class="store-select" data-slot="input" maxlength="40" placeholder=name aria-label=name />
                <button
                    type="submit"
                    data-slot="button"
                    data-variant="default"
                    class=Variant::Default.class(Size::Default)
                    disabled=full
                >
                    {t.s("lo-save", "Save current look")}
                </button>
            </form>
            {none
                .then(|| {
                    view! {
                        <div data-slot="empty-state">
                            <p class="t-heading">{t.s("lo-empty-title", "No saved loadouts")}</p>
                            <p>{t.s("lo-empty-text", "Equip cosmetics in the shop, then save them here.")}</p>
                        </div>
                    }
                })}
            <ul class="store-sell">{rows}</ul>
        </section>
    }
}
