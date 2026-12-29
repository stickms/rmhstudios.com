//! `/store/:userid`, one creator's storefront (`components/feed/StorefrontColumn.tsx`): the seller in front, their
//! things beside them with the price on each face.

use leptos::prelude::*;
use serde::Deserialize;

use super::Answers;
use super::store::{Ctx, context};
use crate::address::segment;
use crate::calc::html::esc;
use crate::i18n::{T, use_t};
use crate::ui::button::{Size, Variant};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Storefront {
    creator: Creator,
    products: Vec<Product>,
    is_owner: bool,
    signed_in: bool,
}

#[derive(Deserialize)]
struct Creator {
    id: String,
    name: Option<String>,
    handle: Option<String>,
    image: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Product {
    id: String,
    title: String,
    description: Option<String>,
    price: i64,
    active: bool,
    sales_count: i64,
    owned: bool,
    deliverable: Option<String>,
}

fn name(t: T, creator: &Creator) -> String {
    let given = creator.name.clone().filter(|n| !n.is_empty()).or_else(|| creator.handle.clone());
    given.unwrap_or_else(|| t.s("creator", "Creator").to_owned())
}

/// `{name}'s store`, the page's title.
pub(super) fn title(answers: &Answers) -> Option<String> {
    let found: Storefront = answers.found(1)?;
    let t = use_t("feed");
    Some(t.with("creators-store", "{{name}}'s store", &[("name", &name(t, &found.creator))]).into_owned())
}

fn button(act: &str, label: &str, disabled: bool) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="default" class=""#,
        Variant::Default.class(Size::Default),
        r#"" data-shelf=""#,
        act,
        if disabled { r#"" disabled>"# } else { r#"">"# },
        &esc(label),
        "</button>",
    ]
    .concat()
}

fn tile(ctx: &Ctx, hue: i64, owner: bool, signed_in: bool, p: &Product) -> String {
    let t = use_t("feed");
    let price = ctx.figure(p.price);
    let sold = ctx.figure(p.sales_count);
    let key = if p.sales_count == 1 { "sold-count_one" } else { "sold-count_other" };
    let sold = t.with(key, "{{formattedCount}} sold", &[("formattedCount", &sold)]);
    let actions = if owner {
        let flip = if p.active { t.s("hide", "Hide") } else { t.s("show", "Show") };
        [button("flip", flip, false), button("delete", t.s("delete", "Delete"), false)].concat()
    } else if p.owned {
        [r#"<span class="store-state">"#, &esc(t.s("purchased", "Purchased")), "</span>"].concat()
    } else if signed_in {
        button("buy", t.s("buy", "Buy"), false)
    } else {
        [
            r#"<a data-slot="button" data-variant="default" class=""#,
            Variant::Default.class(Size::Default),
            r#"" href="/login">"#,
            &esc(t.s("sign-in-to-buy", "Sign in to buy")),
            "</a>",
        ]
        .concat()
    };
    let (buy_one, desc_one) = if p.price == 1 {
        (
            t.with("storefront-buy-confirm_one", "Buy for {{price}} coin", &[("price", &price)]),
            t.with(
                "storefront-buy-desc_one",
                "This spends {{price}} coin and shows you the deliverable.",
                &[("price", &price)],
            ),
        )
    } else {
        (
            t.with("storefront-buy-confirm_other", "Buy for {{price}} coins", &[("price", &price)]),
            t.with(
                "storefront-buy-desc_other",
                "This spends {{price}} coins and shows you the deliverable.",
                &[("price", &price)],
            ),
        )
    };
    let said = |name: &str, value: &str| [" data-", name, "=\"", &esc(value), "\""].concat();
    [
        r#"<li class="store-tile" style="--store-hue:"#,
        &hue.to_string(),
        "\"",
        &said("product", &p.id),
        &said("price", &p.price.to_string()),
        &said("active", if p.active { "true" } else { "false" }),
        &said("ask", &t.with("storefront-buy-title", "Buy {{title}}?", &[("title", &p.title)])),
        &said("about", &desc_one),
        &said("confirm", &buy_one),
        &said("bought", &t.with("storefront-bought", "Bought {{title}}", &[("title", &p.title)])),
        &said("delete-ask", &t.with("storefront-delete-title", "Delete {{title}}?", &[("title", &p.title)])),
        r#"><span class="store-plate"><span>"#,
        &ctx.amount(p.price),
        r#"</span></span><h2 class="store-name">"#,
        &esc(&p.title),
        "</h2>",
        &p.description
            .as_deref()
            .map_or_else(String::new, |d| [r#"<p class="store-legend">"#, &esc(d), "</p>"].concat()),
        r#"<p class="store-legend">"#,
        &esc(&sold),
        "</p>",
        &if p.active {
            String::new()
        } else {
            [r#"<span class="store-state">"#, &esc(t.s("storefront-hidden", "Hidden")), "</span>"].concat()
        },
        &p.deliverable.as_deref().map_or_else(String::new, |d| {
            [
                r#"<div class="store-got-it"><p class="store-legend">"#,
                &esc(t.s("deliverable-label", "Deliverable")),
                "</p><p>",
                &esc(d),
                "</p></div>",
            ]
            .concat()
        }),
        r#"<div class="store-daily__actions">"#,
        &actions,
        "</div></li>",
    ]
    .concat()
}

pub(super) fn storefront(answers: &Answers) -> Option<AnyView> {
    let (ctx, _) = context(answers)?;
    let found: Storefront = answers.found(1)?;
    let t = use_t("feed");
    let c = &found.creator;
    let shown = name(t, c);
    let hue = c.id.bytes().fold(0, |at, b| (at * 31 + i64::from(b)) % 360);
    let profile = format!("/u/{}", segment(c.handle.as_deref().unwrap_or(&c.id)));
    let avatar = crate::avatar::html(c.image.as_deref(), "", 160, "store-seller__face");
    let tiles: String = found.products.iter().map(|p| tile(&ctx, hue, found.is_owner, found.signed_in, p)).collect();
    let none = found.products.is_empty();
    let primary = Variant::Primary.class(Size::Default);
    let new = found.is_owner.then(|| {
        view! {
            <div class="store-actions">
                <button type="button" data-slot="button" data-variant="primary" class=primary data-shelf="new">
                    {t.s("new-product", "New product")}
                </button>
            </div>
        }
    });
    let form = found.is_owner.then(|| view! { <template class="store-new" inner_html=new_form(t)></template> });
    let words = [
        ("data-cancel", t.s("cancel", "Cancel")),
        ("data-delete", t.s("delete", "Delete")),
        ("data-delete-about", t.s("storefront-delete-desc", "It leaves your store, and people who bought it lose its deliverable. To keep their access, hide it instead.")),
        ("data-buy-failed", t.s("storefront-buy-failed", "Purchase failed")),
        ("data-update-failed", t.s("storefront-update-failed", "That did not save. Try again.")),
        ("data-delete-failed", t.s("storefront-delete-failed", "That was not deleted. Try again.")),
        ("data-create-failed", t.s("storefront-create-failed", "The product was not listed. Check the fields and try again.")),
    ];
    let said: String = words.iter().map(|(k, v)| [" ", k, "=\"", &esc(v), "\""].concat()).collect();
    let empty = if found.is_owner {
        t.s("storefront-empty-owner", "List something you make: a file, a code, a link or a message.")
    } else {
        t.s("no-products-visitor", "This creator has no products yet.")
    };
    let query = format!("seller={}", segment(&c.id));
    Some(
        view! {
            <div class="store-body" data-tab="seller" data-query=query>
                <div class="store-floor">
                    <section class="store-front store-front--seller" style=format!("--store-hue:{hue}") aria-label=shown.clone()>
                        <span class="store-seller__avatar" inner_html=avatar></span>
                        <p class="store-front__name">{shown.clone()}</p>
                        {c.handle.clone().map(|h| view! { <p dir="ltr">"@" {h}</p> })}
                        <p>{t.s("storefront-lead", "Sold for coins. Buyers get the deliverable at once.")}</p>
                        <a data-slot="button" data-variant="default" class=Variant::Default.class(Size::Default) href=profile>
                            {t.s("storefront-view-profile", "View profile")}
                        </a>
                        {new}
                    </section>
                    <div class="store-cabinet">
                        {none
                            .then(|| {
                                view! {
                                    <div data-slot="empty-state">
                                        <p class="t-heading">{t.s("storefront-empty-title", "No products yet")}</p>
                                        <p>{empty}</p>
                                    </div>
                                }
                            })}
                        <ul class="store-shelves" data-slot="listing-rows" inner_html=tiles></ul>
                    </div>
                </div>
                <template class="store-words" inner_html=format!("<span{said}></span>")></template>
                {form}
            </div>
        }
        .into_any(),
    )
}

/// The owner's new product (`Dialog` of the storefront).
fn new_form(t: T) -> String {
    let field = |name: &str, label: &str, input: &str| {
        [r#"<label class="store-field"><span>"#, &esc(label), "</span>", &input.replace("$", name), "</label>"].concat()
    };
    [
        r#"<div class="store-head"><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("new-product", "New product")),
        r#"</h2><p data-dialog-description class="t-body">"#,
        &esc(t.s("storefront-form-desc", "Buyers pay in coins and see the deliverable as soon as they buy.")),
        r#"</p></div><form class="store-new-form">"#,
        &field("title", t.s("storefront-field-title", "Name"), r#"<input class="store-select" data-slot="input" name="$" maxlength="80" minlength="2" required>"#),
        &field("price", t.s("storefront-field-price", "Price in coins"), r#"<input class="store-select" data-slot="input" name="$" type="number" inputmode="numeric" min="1" required>"#),
        &field("description", t.s("storefront-field-description", "Description (optional)"), r#"<textarea class="store-select" data-slot="textarea" name="$" maxlength="500" rows="2"></textarea>"#),
        &field("deliverable", t.s("storefront-field-deliverable", "Deliverable (optional)"), r#"<textarea class="store-select" data-slot="textarea" name="$" maxlength="2000" rows="2"></textarea>"#),
        r#"<p class="store-legend">"#,
        &esc(t.s("storefront-field-deliverable-hint", "A link, a code or a message. Only buyers see it.")),
        r#"</p><p class="store-error" role="alert" hidden></p><button type="submit" data-slot="button" data-variant="primary" class=""#,
        Variant::Primary.class(Size::Default),
        r#"">"#,
        &esc(t.s("list-product", "List product")),
        "</button></form>",
    ]
    .concat()
}
