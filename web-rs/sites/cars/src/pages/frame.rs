//! The Royal Mews' shell (`Layout.tsx`, `shared.tsx`, `ornament.tsx`): the gilt, the bar, the door menu, the arriving
//! coach door, the page and the livery board.

use leptos::prelude::*;
use site_ui::i18n::use_t;

use super::parts::{crown, cta, model_path, words};
use crate::data::{self, BODIES};

fn current(path: &str, to: &str) -> Option<&'static str> {
    let on = if to == "/rmh-cars" {
        path == to
    } else {
        path.strip_prefix(to).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    on.then_some("page")
}

struct Item {
    to: &'static str,
    label: &'static str,
    /// Its figure in the menu, drawn in gilt line on a 32-unit grid.
    glyph: &'static str,
}

fn items() -> [Item; 6] {
    let t = use_t("c-rmh-cars");
    let item = |to, label, glyph| Item { to, label, glyph };
    [
        item("/rmh-cars/models", t.s("nav-showroom", "Showroom"), "M6 26V6l20 20H6ZM11 21v-5l5 5h-5M6 29h20"),
        item(
            "/rmh-cars/rideshare",
            t.s("nav-rideshare", "Rideshare"),
            "M16 5a11 11 0 1 0 0 22a11 11 0 1 0 0-22ZM16 13a3 3 0 1 0 0 6a3 3 0 1 0 0-6ZM16 5v8M16 19v8M5 16h8M19 16h8",
        ),
        item("/rmh-cars/fares", t.s("nav-fares", "Tariff"), "M7 27V5M7 6h16l-4 5 4 5H7M4 27h10"),
        item("/rmh-cars/safety", t.s("nav-safety", "Safety"), "M16 4l10 10-10 10L6 14 16 4ZM16 24v5M12 29h8"),
        item(
            "/rmh-cars/ownership",
            t.s("nav-ownership", "Ownership"),
            "M10 5a5 5 0 1 0 0 10a5 5 0 1 0 0-10ZM13.5 13.5L27 27M22 22l3-3M25 25l3-3",
        ),
        item(
            "/rmh-cars/heritage",
            t.s("nav-heritage", "Heritage"),
            "M9 28V12a7 7 0 0 1 14 0v16M6 28h20M13 16h6M13 20h6",
        ),
    ]
}

fn glyph(path: &'static str) -> impl IntoView {
    view! {
        <svg class="rmhc-menu-glyph" viewBox="0 0 32 32" aria-hidden="true" focusable="false">
            <path d=path></path>
        </svg>
    }
}

const GILT: &str = r##"<defs><linearGradient id="rmhc-gilt" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#8a6a26"></stop><stop offset="0.32" stop-color="#f2d98f"></stop><stop offset="0.52" stop-color="#c9a14a"></stop><stop offset="0.7" stop-color="#fff1c2"></stop><stop offset="1" stop-color="#8a6a26"></stop></linearGradient><linearGradient id="rmhc-lacquer" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7a1a2c"></stop><stop offset="0.55" stop-color="#3a0d16"></stop><stop offset="1" stop-color="#1c070c"></stop></linearGradient><radialGradient id="rmhc-boss" cx="0.4" cy="0.35" r="0.7"><stop offset="0" stop-color="#fff1c2"></stop><stop offset="0.5" stop-color="#d4af5a"></stop><stop offset="1" stop-color="#6e5320"></stop></radialGradient><pattern id="rmhc-acanthus" width="96" height="32" patternUnits="userSpaceOnUse"><path d="M0 24 C16 24 18 8 34 8 C46 8 48 20 40 21 C35 22 35 15 39 15 M48 8 C64 8 66 24 82 24 C92 24 96 16 96 16" fill="none" stroke="#d4af5a" stroke-width="1.3" stroke-linecap="round"></path><path d="M60 14 C64 10 70 10 72 14 C68 14 66 16 64 19 Z" fill="#d4af5a" opacity="0.7"></path><circle cx="16" cy="20" r="1.6" fill="#b0172f"></circle></pattern></defs>"##;

fn nav(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-cars");
    let links = items()
        .into_iter()
        .map(|item| view! { <a class="rmhc-link" aria-current=current(path, item.to) href=item.to>{item.label}</a> })
        .collect_view();
    view! {
        <header class="rmhc-nav">
            <div class="rmhc-nav-inner">
                <a class="rmhc-brand" aria-label=t.s("brand-home", "RMH Cars, the Royal Mews: home") href="/rmh-cars">
                    {crown("rmhc-brand-crown", false)}
                    <span>{t.s("brand-name", "RMH Cars")}</span>
                </a>
                <nav class="rmhc-nav-links" aria-label=t.s("nav-primary-label", "Primary")>{links}</nav>
                <div class="rmhc-nav-right">
                    <a class="rmhc-cta rmhc-cta-gilt rmhc-nav-cta" aria-current=current(path, "/rmh-cars/ride") href="/rmh-cars/ride">
                        {t.s("nav-ride", "Ride")}
                    </a>
                    <a class="rmhc-cta rmhc-cta-line rmhc-nav-cta" aria-current=current(path, "/rmh-cars/drive") href="/rmh-cars/drive">
                        {t.s("nav-drive", "Drive")}
                    </a>
                    <button
                        type="button"
                        class="rmhc-nav-toggle"
                        aria-expanded="false"
                        aria-controls="rmhc-menu"
                        data-open=t.s("menu-open", "Menu")
                        data-close=t.s("menu-close", "Close")
                    >
                        {t.s("menu-open", "Menu")}
                    </button>
                </div>
            </div>
        </header>
    }
}

fn menu(path: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-cars");
    let groups = items()
        .into_iter()
        .map(|item| {
            let models = (item.to == "/rmh-cars/models").then(|| {
                let list = BODIES
                    .iter()
                    .map(|body| {
                        view! {
                            <li>
                                <a class="rmhc-menu-model" href=model_path(body.slug)>
                                    <span>{body.name}</span>
                                    <span class="rmhc-menu-epithet">{words(body.slug).epithet}</span>
                                </a>
                            </li>
                        }
                    })
                    .collect_view();
                view! { <ul class="rmhc-menu-models">{list}</ul> }
            });
            view! {
                <div class="rmhc-menu-group">
                    <a class="rmhc-menu-link" aria-current=current(path, item.to) href=item.to>
                        {glyph(item.glyph)}
                        {item.label}
                    </a>
                    {models}
                </div>
            }
        })
        .collect_view();
    view! {
        <div id="rmhc-menu" class="rmhc-menu" hidden=true>
            <nav class="rmhc-wrap rmhc-menu-inner" aria-label=t.s("nav-menu-label", "Menu")>
                <a class="rmhc-menu-link" aria-current=current(path, "/rmh-cars") href="/rmh-cars">
                    {glyph("M8 28V14a8 8 0 0 1 16 0v14M16 6v22M8 28h16")}
                    {t.s("nav-home", "The Mews")}
                </a>
                {groups}
                <div class="rmhc-menu-actions">
                    {cta("/rmh-cars/ride", t.s("cta-ride", "Request a ride"), false)}
                    {cta("/rmh-cars/drive", t.s("cta-drive", "Drive with us"), true)}
                </div>
            </nav>
        </div>
    }
}

fn footer() -> impl IntoView {
    let t = use_t("c-rmh-cars");
    let models = BODIES
        .iter()
        .map(|body| {
            view! {
                <li>
                    <a class="rmhc-link" href=model_path(body.slug)>
                        {body.name}
                        " "
                        <span class="rmhc-footer-aside">{words(body.slug).epithet}</span>
                    </a>
                </li>
            }
        })
        .collect_view();
    let tariff = t
        .with(
            "footer-tariff-line",
            "The tariff: {{base}} + {{perKm}} a km + {{perMin}} a minute, times the class, never less than {{min}}.",
            &[
                ("base", &data::usd(data::BASE_CENTS)),
                ("perKm", &data::usd(data::PER_KM_CENTS)),
                ("perMin", &data::usd(data::PER_MIN_CENTS)),
                ("min", &data::usd(data::MINIMUM_CENTS)),
            ],
        )
        .into_owned();
    view! {
        <footer class="rmhc-footer">
            <div class="rmhc-wrap rmhc-livery">
                <p class="rmhc-livery-h">{t.s("footer-showroom", "The showroom")}</p>
                <ul class="rmhc-livery-models">{models}</ul>
                <p class="rmhc-livery-tariff" dir="auto">
                    <a class="rmhc-link" href="/rmh-cars/fares">{tariff}</a>
                </p>
                <nav class="rmhc-livery-links" aria-label=t.s("footer-nav-label", "The Mews")>
                    <a class="rmhc-link" href="/rmh-cars/ride">{t.s("cta-ride", "Request a ride")}</a>
                    <a class="rmhc-link" href="/rmh-cars/drive">{t.s("cta-drive", "Drive with us")}</a>
                    <a class="rmhc-link" href="/rmh-cars/rideshare">{t.s("footer-how", "How it works")}</a>
                    <a class="rmhc-link" href="/rmh-cars/safety">{t.s("footer-safety", "Safety")}</a>
                    <a class="rmhc-link" href="/rmh-cars/ownership">{t.s("footer-ownership", "Ownership and service")}</a>
                    <a class="rmhc-link" href="/rmh-cars/heritage">{t.s("footer-heritage", "Heritage")}</a>
                    <a class="rmhc-link rmhc-footer-back" href="/">{t.s("footer-studios", "← RMH Studios")}</a>
                </nav>
                <div class="rmhc-footer-bottom">
                    <span>{t.s("copyright", "© 2026 RMH Cars, a house of RMH Studios")}</span>
                    <span>{t.s("footer-note-v2", "Riders travel in their drivers’ own cars, matched by class.")}</span>
                </div>
            </div>
        </footer>
    }
}

pub fn frame(path: &str, page: AnyView) -> AnyView {
    let t = use_t("c-rmh-cars");
    view! {
        <div class="rmhc-root">
            <svg class="rmhc-defs" aria-hidden="true" focusable="false" width="0" height="0" inner_html=GILT></svg>
            <a class="rmhc-skip" href="#rmhc-main">{t.s("skip-to-content", "Skip to content")}</a>
            {nav(path).into_any()}
            {menu(path).into_any()}
            <div class="rmhc-wipe rmhc-arrive" aria-hidden="true">
                <span class="rmhc-wipe-door rmhc-wipe-door-s"></span>
                <span class="rmhc-wipe-door rmhc-wipe-door-e"></span>
            </div>
            <main id="rmhc-main">{page}</main>
            {footer().into_any()}
        </div>
    }
    .into_any()
}
