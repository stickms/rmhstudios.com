//! /settings/themes, the theme studio (`components/themes/`): your themes, what you bought, what is for sale, and the
//! desk they are mixed on. The lists are also a part of their own (`/api/rs/theme-studio`), drawn again after a change.
//! What the controls do is in `browser/studio.rs`.

use leptos::prelude::*;

use super::settings;
use super::{Answers, Drawn, drawn};
use crate::address::Address;
use crate::calc::theme::{self, Tokens};
use crate::i18n::{T, use_t};
use crate::icons::{Icon, icon};
use crate::layout::early;
use crate::link::localized;
use crate::ui::button::{DANGER_SM, DEFAULT_SM, GHOST_SM, PRIMARY_SM};
use crate::viewer::use_user;

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Author {
    name: Option<String>,
    handle: Option<String>,
}

/// `UserThemeView`.
#[derive(serde::Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct Theme {
    id: String,
    name: String,
    tokens: Tokens,
    status: String,
    price_coins: Option<usize>,
    sales: usize,
    author: Option<Author>,
}

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Themes {
    themes: Vec<Theme>,
}

/// Where a card stands.
#[derive(Clone, Copy, PartialEq)]
enum Shelf {
    Mine,
    Owned,
    Shop,
}

fn sort(address: &Address) -> &'static str {
    if address.query("sort") == Some("new") { "new" } else { "top" }
}

pub fn asks(address: &Address) -> Vec<String> {
    vec!["/api/themes".to_owned(), ["/api/themes/shop?sort=", sort(address)].concat(), "/api/themes/owned".to_owned()]
}

/// A colour a stored theme does not hold is the default's: it goes into a `style`.
fn safe(mut t: Tokens) -> Tokens {
    let own = Tokens::default();
    for (held, fallback) in [
        (&mut t.canvas_base, own.canvas_base),
        (&mut t.glow1, own.glow1),
        (&mut t.glow2, own.glow2),
        (&mut t.glow3, own.glow3),
        (&mut t.tint, own.tint),
        (&mut t.text, own.text),
        (&mut t.text_muted, own.text_muted),
        (&mut t.border, own.border),
        (&mut t.accent, own.accent),
        (&mut t.accent_fg, own.accent_fg),
    ] {
        if !theme::is_colour(held) {
            *held = fallback;
        }
    }
    t
}

fn style_of(tokens: &Tokens) -> String {
    theme::css_vars(tokens).into_iter().map(|(name, value)| [name, ":", &value, ";"].concat()).collect()
}

/// A theme as a small screen of the site, in its own colours.
fn mini(class: &'static str) -> impl IntoView {
    view! {
        <span class=["desk-mini ", class].concat() aria-hidden="true">
            <span class="desk-mini__rail"><i></i><i></i><i></i></span>
            <span class="desk-mini__main">
                <span class="desk-mini__head"><b>"Aa"</b><i></i></span>
                <span class="desk-mini__card"><i></i><i></i><i></i></span>
                <span class="desk-mini__foot"><i></i><i></i></span>
            </span>
        </span>
    }
}

fn state(t: T, status: &str) -> &'static str {
    match status {
        "PUBLISHED" => t.s("studio-status-published", "On sale"),
        "DELISTED" => t.s("studio-status-delisted", "Off sale"),
        _ => t.s("studio-status-draft", "Draft"),
    }
}

/// Apply and Remove, one of which the browser shows, and the word for the theme that is on.
fn wear(t: T) -> impl IntoView {
    view! {
        <span class="desk-tape__on" data-in-use="" hidden="">{icon(Icon::Check, "")}{t.s("studio-in-use", "In use")}</span>
        <button type="button" class=DEFAULT_SM data-act="apply" disabled="">{t.s("apply", "Apply")}</button>
        <button type="button" class=GHOST_SM data-act="remove" hidden="">{t.s("remove", "Remove")}</button>
    }
}

fn card(t: T, shelf: Shelf, held: Theme, have: bool) -> impl IntoView + use<> {
    let tokens = safe(held.tokens);
    let written = serde_json::to_string(&tokens).unwrap_or_default();
    let style = style_of(&tokens);
    let strip = [&tokens.canvas_base, &tokens.glow1, &tokens.glow2, &tokens.glow3, &tokens.accent, &tokens.text]
        .map(|colour| view! { <i style=["background:", colour].concat()></i> })
        .collect_view();
    let price = held.price_coins.unwrap_or(0);
    let coins = t.count("studio-coins", "1 coin", "{{count}} coins", price).into_owned();
    let sales = t.count("studio-sales", "1 sale", "{{count}} sales", held.sales).into_owned();
    let line = match shelf {
        Shelf::Mine if held.status == "PUBLISHED" => {
            Some([state(t, &held.status), " · ", &sales, " · ", &coins].concat())
        }
        Shelf::Mine => Some(state(t, &held.status).to_owned()),
        Shelf::Shop => {
            let by = held.author.and_then(|a| a.name.or(a.handle)).unwrap_or_default();
            Some(if by.is_empty() { sales } else { [by.as_str(), " · ", &sales].concat() })
        }
        Shelf::Owned => None,
    };
    let delete = (shelf == Shelf::Mine && held.status != "DELISTED").then(|| {
        let word = if held.status == "PUBLISHED" {
            t.s("studio-take-off-sale", "Take off sale")
        } else {
            t.s("studio-delete", "Delete")
        };
        view! { <button type="button" class=DANGER_SM data-act="delete">{word}</button> }
    });
    let actions = match shelf {
        Shelf::Mine => view! {
            <button type="button" class=DEFAULT_SM data-act="edit">{t.s("studio-edit", "Edit")}</button>
            {wear(t)}
            {delete}
        }
        .into_any(),
        Shelf::Owned => wear(t).into_any(),
        Shelf::Shop => view! {
            <button type="button" class=GHOST_SM data-act="preview">{t.s("preview", "Preview")}</button>
            {if have {
                wear(t).into_any()
            } else {
                view! {
                    <button type="button" class=PRIMARY_SM data-act="buy" disabled="">
                        {t.s("buy-for", "Buy")}
                        <span data-price-words="">{coins}</span>
                    </button>
                }
                .into_any()
            }}
        }
        .into_any(),
    };
    view! {
        <li class="desk-tape" data-theme=held.id data-tokens=written data-status=held.status data-price=price.to_string() data-owned=have.then_some("")>
            <span class="desk-tape__screen" style=style>{mini("desk-mini--small")}</span>
            <span class="desk-tape__strip" aria-hidden="true">{strip}</span>
            <span class="desk-tape__name">{held.name}</span>
            {line.map(|line| view! { <span class="desk-tape__meta">{line}</span> })}
            <span class="desk-tape__acts">{actions}</span>
        </li>
    }
}

fn shelf(id: &'static str, title: &'static str, extra: impl IntoView, body: impl IntoView) -> impl IntoView {
    let labelled = ["desk-m-", id].concat();
    let at = labelled.clone();
    view! {
        <section class="desk-module" aria-labelledby=at data-module=id>
            <div class="desk-module__name desk-shelf__head">
                <h2 id=labelled>{title}</h2>
                {extra}
            </div>
            {body}
        </section>
    }
}

fn nothing_here(words: &'static str) -> AnyView {
    view! { <p class="desk-shelf__none">{words}</p> }.into_any()
}

fn lists(t: T, answers: &Answers, order: &'static str) -> Option<impl IntoView + use<>> {
    let member = use_user().is_some_and(|u| u.tier.is_some_and(|tier| tier != "free"));
    let mine = answers.found::<Themes>(0)?.themes;
    let shop = answers.found::<Themes>(1)?.themes;
    let owned = answers.found::<Themes>(2).map(|o| o.themes).unwrap_or_default();
    let have: Vec<String> = owned.iter().chain(&mine).map(|theme| theme.id.clone()).collect();

    let made = if member {
        let body = if mine.is_empty() {
            nothing_here(t.s("no-themes", "No themes yet"))
        } else {
            let cards = mine.into_iter().map(|held| card(t, Shelf::Mine, held, true)).collect_view();
            view! { <ul class="desk-tapes">{cards}</ul> }.into_any()
        };
        let new = view! {
            <button type="button" class=PRIMARY_SM data-act="new">{icon(Icon::Plus, "")}{t.s("new-theme", "New theme")}</button>
        };
        shelf("mine", t.s("my-themes", "My themes"), new, body).into_any()
    } else {
        view! {
            <section class="desk-module desk-gate" aria-labelledby="desk-m-gate">
                <h2 id="desk-m-gate">{t.s("member-gate-title", "Create & sell themes with a membership")}</h2>
                <p>{t.s("studio-gate", "Anyone can buy themes with coins. Designing and selling them comes with a membership.")}</p>
                <a class=PRIMARY_SM href=localized("/store")>{t.s("member-gate-cta", "Become a member")}</a>
            </section>
        }
        .into_any()
    };
    let bought = (!owned.is_empty()).then(|| {
        let cards = owned.into_iter().map(|held| card(t, Shelf::Owned, held, true)).collect_view();
        shelf("owned", t.s("owned-themes", "Your inventory"), (), view! { <ul class="desk-tapes">{cards}</ul> })
    });
    let tabs = view! {
        <div class="desk-choices" role="radiogroup" aria-label=t.s("sort-label", "Sort themes")>
            {[("top", t.s("sort-top", "Top")), ("new", t.s("sort-new", "New"))]
                .map(|(value, word)| {
                    view! {
                        <label class="desk-choice">
                            <input type="radio" name="theme-sort" value=value checked=value == order data-studio-sort="" />
                            <span>{word}</span>
                        </label>
                    }
                })
                .collect_view()}
        </div>
    };
    let selling = if shop.is_empty() {
        nothing_here(t.s("shop-empty", "No themes for sale yet"))
    } else {
        let cards = shop
            .into_iter()
            .map(|held| {
                let has = have.contains(&held.id);
                card(t, Shelf::Shop, held, has)
            })
            .collect_view();
        view! { <ul class="desk-tapes">{cards}</ul> }.into_any()
    };
    Some(view! {
        {made}
        {bought}
        {shelf("shop", t.s("community-themes", "Community themes"), tabs, selling)}
    })
}

/* ── The desk a theme is mixed on ────────────────────────────────────────── */

fn swatch(key: &'static str, name: &'static str) -> impl IntoView {
    view! {
        <label class="desk-swatch">
            <input type="color" data-token=key />
            <span class="desk-swatch__name">{name}</span>
            <code class="desk-swatch__hex" data-hex=key></code>
        </label>
    }
}

fn level(
    key: &'static str,
    name: &'static str,
    min: &'static str,
    max: &'static str,
    step: &'static str,
) -> impl IntoView {
    let said = ["desk-l-", key].concat();
    let at = said.clone();
    view! {
        <div class="desk-level">
            <label for=at>{name}</label>
            <output data-value=key></output>
            <input id=said type="range" min=min max=max step=step data-token=key />
        </div>
    }
}

fn group(name: &'static str, body: impl IntoView) -> impl IntoView {
    view! {
        <fieldset class="desk-group">
            <legend>{name}</legend>
            {body}
        </fieldset>
    }
}

fn readout(t: T, pair: &'static str, name: &'static str, need: &'static str) -> impl IntoView {
    view! {
        <li data-pair=pair>
            <span class="desk-read__name">{name}</span>
            <span class="desk-read__ratio" data-ratio=""></span>
            <span class="desk-read__meter" aria-hidden="true"><i></i></span>
            <span class="desk-read__word">
                <span data-pass="">{icon(Icon::Check, "")}{t.s("studio-pass", "Passes")}</span>
                <span data-fail="" hidden="">{icon(Icon::AlertTriangle, "")}{t.s("studio-fail", "Too low")}</span>
                <small>{need}</small>
            </span>
        </li>
    }
}

fn editor(t: T) -> impl IntoView {
    view! {
        <section class="desk-module desk-editor" data-editor="" aria-labelledby="desk-m-editor" hidden="">
            <div class="desk-module__name desk-shelf__head">
                <h2 id="desk-m-editor" tabindex="-1" data-editor-title="" data-new=t.s("new-theme", "New theme") data-edit=t.s("studio-editing", "Edit theme")></h2>
                <button type="button" class=GHOST_SM data-act="done">{t.s("done", "Done")}</button>
            </div>
            <div class="desk-mix">
                <div class="desk-mix__controls">
                    <label class="desk-name">
                        <span>{t.s("theme-name", "Theme name")}</span>
                        <input data-slot="input" class="desk-input" type="text" maxlength="40" autocomplete="off" data-theme-name="" data-default=t.s("studio-default-name", "My theme") />
                    </label>
                    <p class="desk-note" data-locked="" hidden="">{t.s("studio-locked", "A published theme's colours are locked. Only its name can change.")}</p>
                    <div data-colours="">
                        {group(
                            t.s("section-scene", "Scene"),
                            view! {
                                <div class="desk-swatches">
                                    {swatch("canvasBase", t.s("studio-color-canvas", "Canvas base"))}
                                    {swatch("glow1", t.s("studio-color-glow-1", "Aurora glow 1"))}
                                    {swatch("glow2", t.s("studio-color-glow-2", "Aurora glow 2"))}
                                    {swatch("glow3", t.s("studio-color-glow-3", "Aurora glow 3"))}
                                </div>
                            },
                        )}
                        {group(
                            t.s("section-material-jelly", "Jelly material"),
                            view! {
                                <div class="desk-swatches">{swatch("tint", t.s("studio-color-tint", "Glass tint"))}</div>
                                {level("tintAlpha", t.s("tint-alpha", "Tint strength"), "0.04", "0.3", "0.01")}
                                {level("glintStrength", t.s("glint-strength", "Rim / glint"), "0", "1", "0.05")}
                            },
                        )}
                        {group(
                            t.s("section-ink", "Ink & accent"),
                            view! {
                                <div class="desk-swatches">
                                    {swatch("text", t.s("studio-color-text", "Text"))}
                                    {swatch("textMuted", t.s("studio-color-muted", "Muted text"))}
                                    {swatch("accent", t.s("studio-color-accent", "Accent"))}
                                    {swatch("accentFg", t.s("studio-color-accent-text", "Accent text"))}
                                    {swatch("border", t.s("studio-color-border", "Border"))}
                                </div>
                                {level("radius", t.s("radius", "Radius"), "0", "32", "1")}
                            },
                        )}
                    </div>
                </div>
                <div class="desk-monitor">
                    <div class="desk-monitor__screen" data-studio-screen="">{mini("desk-mini--large")}</div>
                    <ul class="desk-read">
                        {readout(t, "text-on-glass", t.s("contrast-text-on-glass", "Text on glass"), t.s("studio-need-text", "Needs 4.5:1"))}
                        {readout(t, "muted-on-glass", t.s("contrast-muted-on-glass", "Muted text on glass"), t.s("studio-need-muted", "Needs 3:1"))}
                        {readout(t, "accentFg-on-accent", t.s("contrast-accentFg-on-accent", "Accent label on accent"), t.s("studio-need-text", "Needs 4.5:1"))}
                    </ul>
                    <button type="button" class=DEFAULT_SM data-act="preview-draft">{icon(Icon::Eye, "")}{t.s("preview-on-site", "Preview on the whole site")}</button>
                </div>
            </div>
            <div class="desk-editor__foot">
                <button type="button" class=PRIMARY_SM data-act="save">{t.s("save", "Save draft")}</button>
                <span class="desk-publish" data-publish="">
                    <label>
                        <span>{t.s("price", "Price in coins")}</span>
                        <input data-slot="input" class="desk-input" type="number" inputmode="numeric" min="200" max="5000" data-theme-price="" />
                    </label>
                    <button type="button" class=DEFAULT_SM data-act="publish">{t.s("publish", "Publish")}</button>
                </span>
                <span class="desk-row__said" role="status" data-editor-said=""></span>
            </div>
        </section>
    }
}

/// The words the browser says, in the page's language.
fn words(t: T) -> impl IntoView {
    view! {
        <span
            hidden=""
            data-studio-said=""
            data-applied=t.s("applied", "Theme applied")
            data-removed=t.s("removed", "Reverted to your base theme")
            data-saved=t.s("saved", "Saved")
            data-published=t.s("published", "Published to the shop")
            data-bought=t.s("studio-bought", "Theme bought. It is in your inventory.")
            data-deleted=t.s("studio-deleted", "Theme deleted")
            data-delisted=t.s("studio-delisted", "Theme taken off sale")
            data-insufficient=t.s("insufficient", "You don't have enough coins")
            data-buy-error=t.s("buy-error", "Couldn't buy the theme")
            data-price-changed=t.s("studio-price-changed", "The price changed. Nothing was charged.")
            data-error=t.s("error", "Something went wrong")
            data-members=t.s("members-only", "Creating themes needs a membership")
            data-gate=t.s("gate-failed", "Fix the contrast warnings first")
            data-price-range=t.s("studio-price-range", "A price is between 200 and 5,000 coins.")
            data-limit=t.s("studio-limit", "An account holds up to 50 themes.")
            data-previewing=t.s("preview-on-site-toast", "Previewing on the whole site — use the bar to exit")
            data-delete-title=t.s("studio-delete-title", "Delete this theme?")
            data-delete-body=t.s("studio-delete-body", "The draft is gone for good.")
            data-delete=t.s("studio-delete", "Delete")
            data-delist-title=t.s("studio-delist-title", "Take this theme off sale?")
            data-delist-body=t.s("studio-delist-body", "People who bought it keep it.")
            data-delist=t.s("studio-take-off-sale", "Take off sale")
        ></span>
    }
}

/// The bar that stands while a theme is tried on the whole page.
fn bar(t: T) -> impl IntoView {
    view! {
        <div class="desk-trying" role="region" aria-label=t.s("preview-bar-label", "Theme preview") data-trying="" hidden="">
            <span>{t.s("previewing", "Previewing")}" "<b data-trying-name=""></b></span>
            <button type="button" class=PRIMARY_SM data-act="buy-trying" hidden="">{t.s("buy-for", "Buy")}" "<span data-price-words=""></span></button>
            <button type="button" class=DEFAULT_SM data-act="exit">{t.s("exit-preview", "Exit preview")}</button>
        </div>
    }
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let feed = use_t("feed");
    let t = use_t("theme-studio");
    let order = sort(address);
    // Nobody signed in is React's to draw.
    let shelves = if early() || use_user().is_none() {
        view! { <div class="desk-module"><span class="wait desk-tapes" data-slot="skeleton" aria-hidden="true"></span></div> }.into_any()
    } else {
        lists(t, answers, order)?.into_any()
    };
    let body = view! {
        <div class="desk-form desk-studio" data-studio="">
            {words(t)}
            <div class="desk-form" data-shelves="">{shelves}</div>
            {editor(t)}
            {bar(t)}
        </div>
    };
    settings::private("/settings/themes", settings::page("themes", feed.s("settings-themes", "Theme studio"), body))
}

/// The lists alone.
pub fn part(address: &Address, answers: &Answers) -> Option<Drawn> {
    let shelves = lists(use_t("theme-studio"), answers, sort(address))?;
    drawn(shelves)
}
