//! /homes/manage, the key cabinet (`components/homes/manage/KeyCabinet.tsx`). Each key's card is drawn in a template
//! beside it, and the behaviour puts it in the dialog.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;
use site_ui::Address;
use site_ui::address::href;
use site_ui::i18n::use_t;
use site_ui::pages::{Answers, Drawn, Head, drawn};

use super::CHECKBOX;
use super::format::{self, Listing, grouped};
use super::listing::{note, save_button};
use crate::pages::shell;

#[derive(Deserialize)]
struct Mine {
    listings: Vec<Listing>,
}

#[derive(Deserialize)]
struct Watches {
    watches: Vec<Watch>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Watch {
    id: String,
    label: String,
    listing_type: Option<String>,
    property_types: Vec<String>,
    location_label: Option<String>,
    radius_km: Option<f64>,
    min_price: Option<f64>,
    max_price: Option<f64>,
    min_beds: Option<f64>,
    pets_required: bool,
    active: bool,
}

pub fn member_asks(_: &Address) -> Vec<String> {
    ["/api/homes/listings?scope=mine", "/api/homes/listings?scope=favorites", "/api/homes/watches"]
        .map(str::to_owned)
        .to_vec()
}

fn summary(w: &Watch) -> String {
    let kind = match w.listing_type.as_deref() {
        Some("RENT") => "For rent",
        Some("SALE") => "For sale",
        _ => "Any",
    };
    let mut parts = vec![kind.to_owned()];
    if !w.property_types.is_empty() {
        parts.push(w.property_types.iter().map(|t| format::type_label(t)).collect::<Vec<_>>().join(", "));
    }
    if w.min_price.is_some() || w.max_price.is_some() {
        let lo = w.min_price.map_or_else(|| "0".to_owned(), grouped);
        let hi = w.max_price.map_or_else(|| "∞".to_owned(), grouped);
        parts.push(format!("${lo}–{hi}"));
    }
    if let Some(beds) = w.min_beds {
        parts.push(format!("{beds}+ bd"));
    }
    if w.pets_required {
        parts.push("Pets".to_owned());
    }
    parts.join(" · ")
}

fn key_art() -> impl IntoView {
    view! {
        <svg class="km-art" viewBox="0 0 120 104" aria-hidden="true" focusable="false">
            <path class="km-hook" d="M44 0V16A10 10 0 0 0 64 16V12"></path>
            <circle class="km-bow" cx="60" cy="30" r="12"></circle>
            <rect class="km-shaft" x="57" y="40" width="6" height="40"></rect>
            <path class="km-shaft" d="M63 62H72V67H63ZM63 71H69V75H63Z"></path>
            <path class="km-string" d="M60 80C60 90 60 92 60 100"></path>
        </svg>
    }
}

fn empty_hooks() -> impl IntoView {
    (0..3)
        .map(|_| {
            view! {
                <li class="km-slot km-slot-bare" aria-hidden="true">
                    <svg class="km-art" viewBox="0 0 120 104" focusable="false">
                        <path class="km-hook" d="M44 0V16A10 10 0 0 0 64 16V12"></path>
                    </svg>
                </li>
            }
        })
        .collect_view()
}

fn listing_key(l: &Listing, saved: bool) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let (letter, fill) = format::lot(&l.property_type);
    let kind = if saved { "saved" } else { "listing" };
    let price = format::price(l.price, &l.listing_type);
    let line = l.facts().join(" · ");
    let location = l.location();
    let note_text = l.note.clone().filter(|n| !n.is_empty());
    let take = t.with("km-take", "Take the key for {{title}} off the hook", &[("title", &l.title)]).into_owned();
    let address = [l.address.clone().unwrap_or_default(), location.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    let status = format::status_label(&l.status);
    let filed = t.s("km-filed", "Filed");
    let card = view! {
        <div class="km-card-top">
            <span class=format!("km-stripe hm-lot-{fill}")><b>{letter}</b> " " {format::type_label(&l.property_type)}</span>
            <span class="km-stamp">{status}</span>
        </div>
        <h2 class="km-card-h" dir="auto">{l.title.clone()}</h2>
        <div class="km-punch"><span>{filed}</span></div>
        <p class="km-typed-big"><bdi dir="ltr">{price.clone()}</bdi></p>
        <p class="km-typed">{line.clone()}</p>
        <p class="km-typed" dir="auto">{address}</p>
        {(!saved).then(|| view! { <p class="km-typed">{t.count("km-views", "{{count}} view", "{{count}} views", l.views_count as usize).into_owned()}</p> })}
        {saved.then(|| view! {
            <div class="km-saved">
                {note(&l.id, note_text.as_deref(), "", true)}
                {save_button(&l.id, true, l.price_alerts.unwrap_or(true))}
            </div>
        })}
        <div class="km-acts">
            <a href=format!("/homes/listing/{}", l.id) class="km-act">{t.s("km-open", "Open listing")}</a>
            {(!saved).then(|| {
                let rent = l.listing_type == "RENT";
                let mark = if l.status == "ACTIVE" {
                    view! {
                        <button type="button" class="km-act" data-set-status=if rent { "RENTED" } else { "SOLD" }>
                            {if rent { t.s("km-mark-rented", "Mark rented") } else { t.s("km-mark-sold", "Mark sold") }}
                        </button>
                    }
                } else {
                    view! { <button type="button" class="km-act" data-set-status="ACTIVE">{t.s("km-mark-active", "Mark active again")}</button> }
                };
                view! {
                    <a href=href("/homes/submit", &[("edit", Some(&l.id))]) class="km-act">{t.s("km-edit", "Edit")}</a>
                    {mark}
                    <button type="button" class="km-act km-danger" data-delete-listing>{t.s("km-delete", "Delete")}</button>
                }
            })}
        </div>
    };
    view! {
        <li class="km-slot" data-key=format!("{kind}:{}", l.id) data-title=l.title.clone()>
            {key_art()}
            <button type="button" class="km-tag" aria-haspopup="dialog" aria-label=take>
                <span class=format!("km-stripe hm-lot-{fill}")><b>{letter}</b> " " {format::type_label(&l.property_type)}</span>
                <span class="km-price"><bdi dir="ltr">{price}</bdi></span>
                <span class="km-typed">{line}</span>
                <span class="km-addr" dir="auto">{l.title.clone()}</span>
                <span class="km-typed">{location}</span>
                {(l.status != "ACTIVE" || !saved).then(|| view! { <span class="km-stamp">{status}</span> })}
                {saved.then(|| view! { <span class="km-noted" hidden=note_text.is_none()>{t.s("km-noted", "Note")}</span> })}
            </button>
            {saved.then(|| view! {
                <label class="km-clip">
                    <input type="checkbox" data-slot="checkbox" class=CHECKBOX data-clip=l.id.clone() />
                    <span>{t.s("km-clip", "Clip to compare")} <span class="hm-vh">{format!(" — {}", l.title)}</span></span>
                </label>
            })}
            <template data-card>{card}</template>
        </li>
    }
}

fn alert_key(w: &Watch) -> impl IntoView + use<> {
    let t = use_t("c-homes");
    let site = use_t("site");
    let state =
        if w.active { site.s("homes-alert-on-word", "Watching") } else { site.s("homes-alert-paused", "Paused") };
    let line = summary(w);
    let take = t
        .with("km-take-alert", "Take the key for the alert {{title}} off the hook", &[("title", &w.label)])
        .into_owned();
    let km = w.radius_km.filter(|r| *r > 0.0).map(|r| format!(" · {r} km")).unwrap_or_default();
    let location = w.location_label.clone().filter(|l| !l.is_empty());
    let short = location.as_ref().map(|l| format!("{}{km}", l.split(',').next().unwrap_or_default()));
    let full = location.map(|l| format!("{l}{km}"));
    view! {
        <li class="km-slot" data-key=format!("alert:{}", w.id) data-title=w.label.clone()>
            {key_art()}
            <button type="button" class="km-tag km-tag-alert" aria-haspopup="dialog" aria-label=take>
                <span class="km-stripe km-stripe-alert">{state}</span>
                <span class="km-addr km-addr-big" dir="auto">{w.label.clone()}</span>
                <span class="km-typed">{line.clone()}</span>
                {short.map(|s| view! { <span class="km-typed">{s}</span> })}
            </button>
            <template data-card>
                <div class="km-card-top"><span class="km-stripe km-stripe-alert">{state}</span></div>
                <h2 class="km-card-h" dir="auto">{w.label.clone()}</h2>
                <div class="km-punch"><span>{t.s("km-filed", "Filed")}</span></div>
                <p class="km-typed-big">{line}</p>
                {full.map(|f| view! { <p class="km-typed" dir="auto">{f}</p> })}
                <div class="km-acts">
                    <button type="button" class="km-act" aria-pressed=w.active.to_string() data-watch-toggle>
                        {if w.active { t.s("km-pause", "Pause this alert") } else { t.s("km-resume", "Resume this alert") }}
                    </button>
                    <button type="button" class="km-act km-danger" data-watch-delete>{t.s("km-stop", "Stop watching")}</button>
                </div>
            </template>
        </li>
    }
}

fn rows_names() -> [(&'static str, &'static str); 3] {
    let site = use_t("site");
    [
        ("listings", site.s("homes-tab-listings", "My listings")),
        ("saved", site.s("homes-tab-saved", "Saved")),
        ("alerts", site.s("homes-tab-alerts", "Alerts")),
    ]
}

/// Signed out: the same cabinet with bare hooks.
fn ghost() -> AnyView {
    let site = use_t("site");
    let rows = rows_names()
        .map(|(id, name)| {
            view! {
                <div class=format!("km-row km-row-{id}")>
                    <div class="km-plate"><span>{name}</span><b>"—"</b></div>
                    <div class="km-rail">
                        <div class="km-bar"></div>
                        <ul class="km-slots">{empty_hooks()} {empty_hooks()}</ul>
                    </div>
                </div>
            }
        })
        .collect_view();
    view! {
        <div class="hm-page hm-p-manage km">
            <div class="km-in">
                {shell::sheet_ref("manage")}
                <header class="km-head"><h1 class="km-h1">{site.s("homes-manage-title", "Your homes")}</h1></header>
                <div class="km-ghostwrap">
                    <div class="km-board km-board-ghost" aria-hidden="true">{rows}</div>
                    <div class="km-ghostcard">
                        <p class="km-ghostline">{site.s("homes-manage-signin-lede", "Every listing you post, home you save and alert you set hangs here on its own key.")}</p>
                        <p class="km-note"><b>{site.s("homes-manage-signin", "Sign in to see your listings, saved homes and alerts.")}</b></p>
                        <a href=shell::login("/homes/manage") class="km-new">{site.s("homes-signin-cta", "Sign in")}</a>
                    </div>
                </div>
            </div>
        </div>
    }
    .into_any()
}

fn cabinet(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("c-homes");
    let site = use_t("site");
    let compare = use_t("homes-compare");
    let tab = address.query("tab").filter(|t| matches!(*t, "saved" | "alerts")).unwrap_or("listings");
    let mine = answers.found::<Mine>(0).map(|m| m.listings);
    let saved = answers.found::<Mine>(1).map(|m| m.listings);
    let alerts = answers.found::<Watches>(2).map(|w| w.watches);
    let names = rows_names();
    let empties = [
        (
            t.s("km-empty-mine", "Nothing filed under My listings."),
            site.s("homes-empty-mine-desc", "Post your first rental or house and it'll show up here."),
        ),
        (
            t.s("km-empty-saved", "Nothing filed under Saved."),
            t.s("km-empty-saved-desc", "Save a home from the map and its key hangs here."),
        ),
        (
            t.s("km-empty-alerts", "Nothing filed under Alerts."),
            t.s(
                "km-empty-alerts-desc",
                "Run a search on Browse and tap “Watch” to get notified when a new matching listing is posted.",
            ),
        ),
    ];
    let keys: [(Option<usize>, AnyView); 3] = [
        (
            mine.as_ref().map(Vec::len),
            mine.as_deref().unwrap_or_default().iter().map(|l| listing_key(l, false)).collect_view().into_any(),
        ),
        (
            saved.as_ref().map(Vec::len),
            saved.as_deref().unwrap_or_default().iter().map(|l| listing_key(l, true)).collect_view().into_any(),
        ),
        (
            alerts.as_ref().map(Vec::len),
            alerts.as_deref().unwrap_or_default().iter().map(alert_key).collect_view().into_any(),
        ),
    ];
    let rows = keys
        .into_iter()
        .zip(names)
        .zip(empties)
        .map(|(((count, keys), (id, name)), (empty, desc))| {
            let lit = tab == id;
            let count_label = count.map(|n| t.count("km-count", "{{count}} key", "{{count}} keys", n).into_owned());
            view! {
                <section class=format!("km-row km-row-{id}{}", if lit { " is-lit" } else { "" }) aria-labelledby=format!("km-plate-{id}")>
                    <button type="button" id=format!("km-plate-{id}") class="km-plate" data-tab=id aria-current=lit.then_some("true")>
                        <span>{name}</span>
                        <b aria-label=count_label>{count.map_or_else(|| "·".to_owned(), |n| n.to_string())}</b>
                    </button>
                    <div class="km-rail" role="region" tabindex="0" aria-label=name>
                        <div class="km-bar" aria-hidden="true"></div>
                        <ul class="km-slots">
                            {if count.unwrap_or(0) == 0 { empty_hooks().into_any() } else { keys }}
                        </ul>
                    </div>
                    {count.is_none().then(|| view! {
                        <p class="km-note">
                            {t.s("km-error", "Could not load this row.")} " "
                            <button type="button" class="km-link" data-retry>{compare.s("retry", "Try again")}</button>
                        </p>
                    })}
                    {(count == Some(0)).then(|| view! { <p class="km-note"><b>{empty}</b> " " {desc}</p> })}
                </section>
            }
        })
        .collect_view();
    let max = 4;
    let hint = compare
        .with("compare-hint", "Tick two to {{max}} homes to compare them side by side.", &[("max", &max)])
        .into_owned();
    let words = json!({
        "hint": hint,
        "count": compare.count("compare-count", "{{count}} of {{max}} ticked", "{{count}} of {{max}} ticked", 3).replacen('3', "{{count}}", 1),
        "compare": t.count("km-compare", "Compare {{count}}", "Compare {{count}}", 3).replacen('3', "{{count}}", 1),
        "marked": t.s("marked", "Marked {{status}}"),
        "errStatus": t.s("err-status", "Could not update the status"),
        "deleteTitle": t.s("delete-title", "Delete this listing? This cannot be undone."),
        "deleted": t.s("deleted", "Listing deleted"),
        "errDelete": t.s("err-delete", "Could not delete the listing"),
        "alertOn": site.s("homes-alert-on", "Alert on"),
        "alertOff": site.s("homes-alert-off", "Alert paused"),
        "alertErr": site.s("homes-alert-err", "Could not update alert"),
        "alertDelErr": site.s("homes-alert-del-err", "Could not delete alert"),
        "unsaveTitle": compare.s("unsave-title", "Remove this saved home?"),
        "unsaveDesc": compare.s("unsave-desc", "Your note on it is deleted with it."),
        "unsaveConfirm": compare.s("unsave-confirm", "Remove and delete note"),
    });
    view! {
        <div class="hm-page hm-p-manage km" data-homes-manage data-words=words.to_string()>
            <div class="km-in">
                {shell::sheet_ref("manage")}
                <header class="km-head">
                    <h1 class="km-h1">{site.s("homes-manage-title", "Your homes")}</h1>
                    <a href="/homes/submit" class="km-new">{site.s("homes-new-listing", "New listing")}</a>
                </header>
                <div class="km-board">
                    <div style="display:contents" data-swap="rows">{rows}</div>
                    <div class="km-handle">
                        <p role="status" data-compare-said>{hint.clone()}</p>
                        <a class="km-compare" data-compare-go hidden></a>
                        <span class="km-compare is-off" aria-disabled="true" data-compare-off>{compare.s("compare-go", "Compare")}</span>
                    </div>
                </div>
                <p class="km-alerts-hint">{site.s("homes-alerts-hint", "You’ll get a notification when a new listing matches one of your active alerts.")}</p>
            </div>
            <dialog class="km-card" data-card-label=t.s("km-card", "Key card")>
                <div style="display:contents" data-card-body></div>
                <button type="button" class="km-hang">{t.s("km-hang", "Hang the key back")}</button>
            </dialog>
        </div>
    }
    .into_any()
}

pub fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let body = if shell::member() { cabinet(address, answers) } else { ghost() };
    let head = Head {
        title: "Your homes | RMHHomes".to_owned(),
        description: "The homes you listed, the ones you saved and the alerts you set on RMHHomes.".to_owned(),
        path: "/homes/manage".to_owned(),
        noindex: true,
        ..Head::default()
    };
    drawn(shell::frame(body)).map(|d| d.with_head(head))
}
