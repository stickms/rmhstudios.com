//! /admin/delight (`components/delight/admin/`): the hunt, the museum's eras, April Fools and suggested translations.
//! `?tab=hunt|museum|fools|translations`, `?edit=` an era, `?locale=` of the suggestions.

use leptos::prelude::*;
use serde::Deserialize;
use serde_json::json;

use super::super::{Answers, Drawn};
use super::desk::{self, Act, Frame, Tone};
use crate::address::{Address, href, segment};
use crate::i18n::use_t;
use crate::link::localized;

/// `LOCALE_LABELS` (`lib/i18n/config.ts`), English left out.
const LOCALES: [(&str, &str); 8] = [
    ("zh", "中文"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("fr", "Français"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("ja", "日本語"),
];

#[derive(Deserialize)]
struct Hunts {
    hunts: Vec<Hunt>,
}

#[derive(Deserialize)]
struct Hunt {
    id: String,
    title: String,
    active: bool,
    #[serde(rename = "_count")]
    count: Count,
    clues: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Count {
    progress: usize,
}

#[derive(Deserialize)]
struct Museum {
    eras: Vec<Era>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Era {
    id: String,
    era_date: String,
    title: String,
    body: String,
    image_url: Option<String>,
}

#[derive(Deserialize)]
struct Fools {
    fools: bool,
}

#[derive(Deserialize)]
struct Suggestions {
    suggestions: Vec<Suggestion>,
}

#[derive(Deserialize)]
struct Suggestion {
    id: String,
    ns: String,
    key: String,
    text: String,
    votes: i64,
}

fn tab_of(address: &Address) -> &'static str {
    match address.query("tab") {
        Some("museum") => "museum",
        Some("fools") => "fools",
        Some("translations") => "translations",
        _ => "hunt",
    }
}

fn locale_of(address: &Address) -> &'static str {
    let asked = address.query("locale");
    LOCALES.iter().find(|l| asked == Some(l.0)).map_or(LOCALES[0].0, |l| l.0)
}

pub(in super::super) fn member_asks(address: &Address) -> Vec<String> {
    desk::asks([match tab_of(address) {
        "museum" => "/api/museum".to_owned(),
        "fools" => "/api/admin/delight/fools".to_owned(),
        "translations" => ["/api/admin/delight/translations?locale=", locale_of(address)].concat(),
        _ => "/api/admin/delight/hunts".to_owned(),
    }])
}

pub(in super::super) fn draw(address: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("f-delight");
    let tab = tab_of(address);
    let tabs = desk::tabs(
        t.s("admin-tabs", "Delight tools sections"),
        "/admin/delight",
        "tab",
        tab,
        vec![
            ("hunt", t.s("admin-tab-hunt", "Hunt").to_owned(), None),
            ("museum", t.s("admin-tab-museum", "Museum").to_owned(), None),
            ("fools", t.s("admin-tab-fools", "April Fools").to_owned(), None),
            ("translations", t.s("admin-tab-translations", "Translations").to_owned(), None),
        ],
    );
    let body = match tab {
        "museum" => museum(address, answers),
        "fools" => fools(answers),
        "translations" => translations(address, answers),
        _ => hunts(answers),
    };
    let frame = Frame::of("/admin/delight").title(t.s("admin-title", "Delight tools"));
    desk::page(address, answers, frame, view! { {tabs} {body} })
}

fn clue() -> AnyView {
    let t = use_t("f-delight");
    let input = |name: &'static str, max: usize, required: bool, label: &'static str| {
        view! {
            <input
                name=["clues.0.", name].concat()
                maxlength=max
                required=required
                data-empty=""
                placeholder=label
                aria-label=label
            />
        }
    };
    let remove = t.s("hunt-admin-remove-clue", "Remove clue");
    view! {
        <fieldset class="dk-repeat" data-row="">
            <legend>{t.s("desk-clue", "Clue")}</legend>
            {input("clueText", 500, true, t.s("hunt-admin-text", "Clue text (shown by the hidden marker)"))}
            {input("answer", 120, true, t.s("hunt-admin-answer", "Answer"))}
            {input("hiddenPath", 200, true, t.s("hunt-admin-path", "Page where it is hidden, e.g. /news"))}
            {input("hint", 300, false, t.s("hunt-admin-hint", "Pointer shown on /hunt (optional)"))}
            <button type="button" class="dk-btn dk-btn--quiet" data-drop="">{remove}</button>
        </fieldset>
    }
    .into_any()
}

fn hunts(answers: &Answers) -> AnyView {
    let t = use_t("f-delight");
    let form = view! {
        <form
            class="dk-form"
            data-send="POST"
            data-to="/api/admin/delight/hunts"
            data-said=t.s("hunt-admin-created", "Hunt created (inactive until you switch it on)")
        >
            <input
                name="title"
                required=""
                minlength="2"
                maxlength="120"
                placeholder=t.s("hunt-admin-name", "Hunt title")
                aria-label=t.s("hunt-admin-name", "Hunt title")
            />
            <div data-rows="" data-max="20">{clue()}</div>
            <p class="dk-rows__do">
                <button type="button" class="dk-btn dk-btn--quiet" data-add="">
                    {t.s("hunt-admin-add-clue", "Add clue")}
                </button>
                <button type="submit" class="dk-btn">{t.s("hunt-admin-create", "Create hunt")}</button>
            </p>
        </form>
    };
    let list = match answers.found::<Hunts>(1) {
        None => desk::trouble(),
        Some(of) => {
            let rows = of
                .hunts
                .into_iter()
                .map(|h| {
                    let to = ["/api/admin/delight/hunts/", &segment(&h.id)].concat();
                    let meta = t
                        .count(
                            "hunt-admin-meta",
                            "{{clues}} clues, {{done}} finisher",
                            "{{clues}} clues, {{done}} finishers",
                            h.count.progress,
                        )
                        .replace("{{clues}}", &h.clues.len().to_string())
                        .replace("{{done}}", &h.count.progress.to_string());
                    let switch = if h.active {
                        t.s("hunt-admin-live", "Live: switch off")
                    } else {
                        t.s("hunt-admin-start", "Switch on")
                    };
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p class="dk-line">
                                    <b dir="auto">{h.title.clone()}</b>
                                    {h.active.then(|| desk::badge(t.s("desk-live", "Live"), Tone::Good))}
                                </p>
                                <p class="dk-note">{meta}</p>
                            </div>
                            <div class="dk-rows__do">
                                {Act::new(switch, "PATCH", to.clone()).body(json!({ "active": !h.active })).view()}
                                {Act::new(t.s("hunt-admin-delete", "Delete hunt"), "DELETE", to)
                                    .ask(t.s("hunt-admin-delete", "Delete hunt"), h.title)
                                    .danger()
                                    .view()}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! { {form} {list} }.into_any()
}

fn museum(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-delight");
    let Some(Museum { eras }) = answers.found::<Museum>(1) else { return desk::trouble() };
    let editing = address.query("edit").and_then(|id| eras.iter().find(|e| e.id == id));
    let value = |of: fn(&Era) -> &String| editing.map(of).cloned().unwrap_or_default();
    let to = editing.map_or_else(
        || "/api/admin/delight/museum".to_owned(),
        |e| ["/api/admin/delight/museum/", &segment(&e.id)].concat(),
    );
    let method = if editing.is_some() { "PUT" } else { "POST" };
    let save =
        if editing.is_some() { t.s("museum-admin-save", "Save era") } else { t.s("museum-admin-add", "Add era") };
    let then = editing.map(|_| "go:".to_owned() + &localized("/admin/delight?tab=museum"));
    let form = view! {
        <form class="dk-form" data-send=method data-to=to data-then=then>
            {desk::field(
                t.s("museum-admin-date", "Date"),
                view! { <input type="date" name="eraDate" required="" value=value(|e| &e.era_date) /> },
            )}
            {desk::field(
                t.s("museum-admin-name", "Era title"),
                view! { <input name="title" required="" minlength="2" maxlength="120" value=value(|e| &e.title) /> },
            )}
            {desk::field(
                t.s("museum-admin-body", "What changed in this era"),
                view! {
                    <textarea name="body" rows="4" required="" minlength="2" maxlength="2000">{value(|e| &e.body)}</textarea>
                },
            )}
            <input
                type="hidden"
                name="imageUrl"
                data-null=""
                value=editing.and_then(|e| e.image_url.clone()).unwrap_or_default()
            />
            {desk::field(
                t.s("museum-admin-shot", "Screenshot (optional; replaces the current one)"),
                view! { <input type="file" accept="image/*" data-upload="/api/rmharks/image" data-into="imageUrl" /> },
            )}
            <p class="dk-rows__do">
                <button type="submit" class="dk-btn">{save}</button>
                {editing.map(|_| {
                    view! {
                        <a class="dk-btn dk-btn--quiet" href=localized("/admin/delight?tab=museum")>
                            {t.s("museum-admin-cancel", "Cancel")}
                        </a>
                    }
                })}
            </p>
        </form>
    };
    let rows = eras
        .iter()
        .map(|e| {
            let edit = localized(&href("/admin/delight", &[("tab", Some("museum")), ("edit", Some(&e.id))]));
            let to = ["/api/admin/delight/museum/", &segment(&e.id)].concat();
            view! {
                <li>
                    <div class="dk-rows__what">
                        <p class="dk-line">
                            <span class="dk-note">{e.era_date.clone()}</span>
                            <b dir="auto">{e.title.clone()}</b>
                        </p>
                    </div>
                    <div class="dk-rows__do">
                        <a class="dk-btn" href=edit>{t.s("museum-admin-edit", "Edit era")}</a>
                        {Act::new(t.s("museum-admin-delete", "Delete era"), "DELETE", to)
                            .ask(t.s("museum-admin-delete", "Delete era"), e.title.clone())
                            .danger()
                            .view()}
                    </div>
                </li>
            }
        })
        .collect_view();
    view! { {form} <ul class="dk-rows">{rows}</ul> }.into_any()
}

fn fools(answers: &Answers) -> AnyView {
    let t = use_t("f-delight");
    let Some(Fools { fools }) = answers.found::<Fools>(1) else { return desk::trouble() };
    let switch = if fools { t.s("desk-fools-off", "Switch off") } else { t.s("desk-fools-on", "Switch on") };
    view! {
        <div class="dk-rows">
            <div class="dk-sheet">
                <p class="dk-line">
                    <b>{t.s("fools-admin-title", "April Fools mode")}</b>
                    {if fools {
                        desk::badge(t.s("desk-on", "On"), Tone::Good)
                    } else {
                        desk::badge(t.s("desk-off", "Off"), Tone::Plain)
                    }}
                </p>
                <p class="dk-note">
                    {t.s("fools-admin-desc", "Cosmetic emoji and logo swaps for everyone. Each member sees an off switch. Visitors pick it up within about ten minutes.")}
                </p>
                <p>{Act::post(switch, "/api/admin/delight/fools").body(json!({ "on": !fools })).view()}</p>
            </div>
        </div>
    }
    .into_any()
}

fn translations(address: &Address, answers: &Answers) -> AnyView {
    let t = use_t("f-delight");
    let locale = locale_of(address);
    let filters = desk::filters(
        "/admin/delight",
        vec![("tab", "translations".to_owned())],
        desk::field(
            t.s("tr-locale", "Language"),
            desk::select("locale", locale, LOCALES.iter().map(|l| (l.0.to_owned(), l.1.to_owned())).collect()),
        ),
    );
    let export = ["/api/admin/delight/translations/export?locale=", locale].concat();
    let list = match answers.found::<Suggestions>(1) {
        None => desk::trouble(),
        Some(of) if of.suggestions.is_empty() => desk::empty(t.s("tr-admin-empty", "No open suggestions")),
        Some(of) => {
            let rows = of
                .suggestions
                .into_iter()
                .map(|s| {
                    let to = ["/api/admin/delight/translations/", &segment(&s.id)].concat();
                    view! {
                        <li>
                            <div class="dk-rows__what">
                                <p class="dk-note"><code>{format!("{} / {}", s.ns, s.key)}</code></p>
                                <p dir="auto" lang=locale>{s.text}</p>
                            </div>
                            <b class="dk-note">{s.votes}</b>
                            <div class="dk-rows__do">
                                {Act::post(t.s("tr-accept", "Accept"), to.clone())
                                    .body(json!({ "status": "accepted" }))
                                    .view()}
                                {Act::post(t.s("tr-reject", "Reject"), to)
                                    .body(json!({ "status": "rejected" }))
                                    .view()}
                            </div>
                        </li>
                    }
                })
                .collect_view();
            view! { <ul class="dk-rows">{rows}</ul> }.into_any()
        }
    };
    view! {
        {filters}
        <p>
            <a class="dk-btn" href=export download="">{t.s("tr-export", "Export accepted (JSON)")}</a>
        </p>
        {list}
    }
    .into_any()
}
