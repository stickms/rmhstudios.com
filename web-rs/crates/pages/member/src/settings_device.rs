//! /settings/device (`components/settings/DeviceDataPanel.tsx`): what this browser keeps of the site's, a strip for
//! every store there is. Only the browser can read them, so they are all drawn, hidden, and
//! `browser/settings_device.rs` shows the ones it finds.

use leptos::prelude::*;
use serde::Deserialize;

use super::settings::{self, module};
use super::{Answers, Drawn};
use crate::address::Address;
use crate::i18n::{T, use_t};
use crate::ui::history::{switch_class, thumb_class};
use crate::viewer::use_user;

/// A line of `lib/device-data/registry.ts`, with its words (`scripts/web-rs/data.ts`, `device-data`).
#[derive(Deserialize)]
struct Store {
    id: String,
    kind: String,
    names: Vec<String>,
    #[serde(default)]
    unsent: Option<String>,
    label: (String, String),
    #[serde(default)]
    hint: Option<(String, String)>,
}

/// The words are leaked once a language: the table has a few dozen lines and never changes while the server runs.
fn said(t: T, (key, english): &(String, String)) -> String {
    t.own(key).map_or_else(|| english.clone(), str::to_owned)
}

fn store(t: T, store: Store) -> impl IntoView {
    let name = said(t, &store.label);
    let hint = store.hint.as_ref().map(|hint| said(t, hint));
    let clear = t.with("clear-row-label", "Clear {{name}}", &[("name", &name)]).into_owned();
    view! {
        <li
            class="desk-item"
            hidden=""
            data-store=store.id
            data-kind=store.kind
            data-names=store.names.join(" ")
            data-unsent=store.unsent
            data-name=name.clone()
        >
            <span class="desk-row__text">
                <span class="desk-row__name">{name.clone()}</span>
                {hint.map(|hint| view! { <span class="desk-row__hint">{hint}</span> })}
                <span class="desk-item__meta" data-summary=""></span>
                <span class="desk-row__said" role="status" data-said="" data-bad=""></span>
            </span>
            <button type="button" class=crate::ui::button::DANGER_SM aria-label=clear data-clear="">
                {t.s("clear", "Clear")}
            </button>
        </li>
    }
}

pub fn draw(_: &Address, answers: &Answers) -> Option<Drawn> {
    let t = use_t("device-data");
    let user = use_user();
    let stores: Vec<Store> = answers.found(0)?;
    let rows = stores.into_iter().map(|row| store(t, row)).collect_view();
    let signing_out = user.is_some().then(|| {
        module(
            "signout",
            t.s("signout-title", "Signing out"),
            view! {
                <div class="desk-row">
                    <div class="desk-row__text">
                        <span class="desk-row__name" id="desk-n-signout">
                            {t.s("signout-switch", "Clear this device when I sign out")}
                        </span>
                        <span class="desk-row__hint" id="desk-h-signout">
                            {t.s("signout-hint", "Removes your saves, book pages and markers from this browser. Theme and language stay. If Studio work or unsent drafts exist only here, you are asked first.")}
                        </span>
                    </div>
                    <div class="desk-row__control">
                        <button
                            type="button"
                            role="switch"
                            aria-checked="false"
                            aria-labelledby="desk-n-signout"
                            aria-describedby="desk-h-signout"
                            data-signout=""
                            data-slot="switch"
                            class=switch_class(false)
                        >
                            <span aria-hidden="true" class=thumb_class(false)></span>
                        </button>
                    </div>
                </div>
            },
        )
    });
    let list = module(
        "stored",
        t.s("list-title", "Stored in this browser"),
        view! {
            <p class="desk-note desk-item">
                {t.s("list-description", "Everything this site keeps on this device. It is read here and never sent anywhere.")}
            </p>
            <div class="desk-wait" aria-busy="true" data-reading="">
                <span class="wait" data-slot="skeleton"></span>
                <span class="wait" data-slot="skeleton"></span>
                <span class="wait" data-slot="skeleton"></span>
            </div>
            <p class="desk-none" hidden="" data-nothing="">
                <b>{t.s("empty-title", "Nothing from this site is stored on this device")}</b>
            </p>
            <ul class="desk-list">{rows}</ul>
            <p class="desk-note desk-item" hidden="" data-estimate=""></p>
        },
    );
    let everything = module(
        "everything",
        t.s("all-title", "Everything"),
        view! {
            <div class="desk-item">
                <p class="desk-note">
                    {t.s("all-description", "Removes every item above, your theme and language included, and reloads the page.")}
                </p>
                <button type="button" class=crate::ui::button::DANGER_SM disabled="" data-clear-all="">
                    {t.s("clear-all", "Clear everything on this device")}
                </button>
            </div>
        },
    );
    let body = view! {
        <div data-device="">
            {list}
            {signing_out}
            {everything}
            <p class="sr-only" role="status" aria-live="polite" data-announce=""></p>
        </div>
    };
    settings::private("/settings/device", settings::page("device", t.s("page-title", "This device"), body))
}
