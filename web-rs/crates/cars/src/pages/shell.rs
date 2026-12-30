//! The frame every page of this crate is drawn in: the Royal Mews' chrome (components/rmh-cars/{Layout,shared}.tsx).
//! The other pages of /rmh-cars are React's, so every link here is an ordinary one.

use leptos::prelude::*;
use serde::Serialize;
use site_ui::Address;
use site_ui::i18n::use_t;
use site_ui::pages::Answers;

use crate::app::calc::{self, CLASSES};
use crate::app::fmt;

const CROWN: &str = r#"<g fill="none" stroke="url(#rmhc-gilt)" stroke-linejoin="round" stroke-linecap="round"><path d="M9 34 L5 15 L18 25 L24 10 L32 23 L40 10 L46 25 L59 15 L55 34 Z" stroke-width="1.8" data-draw="" pathLength="1"></path><path d="M9 34 H55 V40 H9 Z" stroke-width="1.8" data-draw="" pathLength="1"></path><path d="M32 2 V9 M28.5 5.5 H35.5" stroke-width="1.6" data-draw="" pathLength="1"></path></g><g fill="url(#rmhc-boss)"><circle cx="5" cy="15" r="2.4"></circle><circle cx="24" cy="10" r="2.4"></circle><circle cx="40" cy="10" r="2.4"></circle><circle cx="59" cy="15" r="2.4"></circle><circle cx="20" cy="37" r="1.6"></circle><circle cx="32" cy="37" r="1.6"></circle><circle cx="44" cy="37" r="1.6"></circle></g>"#;

/// The gradients every ornament paints with (components/rmh-cars/ornament.tsx).
const GILT: &str = r##"<defs><linearGradient id="rmhc-gilt" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#8a6a26"></stop><stop offset="0.32" stop-color="#f2d98f"></stop><stop offset="0.52" stop-color="#c9a14a"></stop><stop offset="0.7" stop-color="#fff1c2"></stop><stop offset="1" stop-color="#8a6a26"></stop></linearGradient><linearGradient id="rmhc-lacquer" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7a1a2c"></stop><stop offset="0.55" stop-color="#3a0d16"></stop><stop offset="1" stop-color="#1c070c"></stop></linearGradient><radialGradient id="rmhc-boss" cx="0.4" cy="0.35" r="0.7"><stop offset="0" stop-color="#fff1c2"></stop><stop offset="0.5" stop-color="#d4af5a"></stop><stop offset="1" stop-color="#6e5320"></stop></radialGradient><pattern id="rmhc-acanthus" width="96" height="32" patternUnits="userSpaceOnUse"><path d="M0 24 C16 24 18 8 34 8 C46 8 48 20 40 21 C35 22 35 15 39 15 M48 8 C64 8 66 24 82 24 C92 24 96 16 96 16" fill="none" stroke="#d4af5a" stroke-width="1.3" stroke-linecap="round"></path><path d="M60 14 C64 10 70 10 72 14 C68 14 66 16 64 19 Z" fill="#d4af5a" opacity="0.7"></path><circle cx="16" cy="20" r="1.6" fill="#b0172f"></circle></pattern></defs>"##;

fn glyph(path: &'static str) -> impl IntoView {
    view! {
        <svg class="rmhc-menu-glyph" viewBox="0 0 32 32" aria-hidden="true" focusable="false">
            <path d=path></path>
        </svg>
    }
}

/// The model pages in the order of the showroom, each with its class and epithet.
fn models() -> [(&'static str, &'static str, &'static str); 7] {
    let t = use_t("c-rmh-cars");
    let name = |id| calc::class_name(id);
    [
        ("x", "RMH_X", t.s("model-x-epithet", "The hackney")),
        ("comfort", "RMH_COMFORT", t.s("model-comfort-epithet", "The brougham")),
        ("black", "RMH_BLACK", t.s("model-black-epithet", "The state landau")),
        ("green", "RMH_GREEN", t.s("model-green-epithet", "The Hummingbird")),
        ("xl", "RMH_XL", t.s("model-xl-epithet", "The charabanc")),
        ("bike", "RMH_BIKE", t.s("model-bike-epithet", "The dandy horse")),
        ("heli", "RMH_HELI", t.s("model-heli-epithet", "The balloon")),
    ]
    .map(|(slug, id, epithet)| (slug, CLASSES.iter().find(|c| c.id == id).map_or(name("RMH_X"), |c| c.name), epithet))
}

/// `body` inside the frame. It reads the address from the context.
pub fn frame(body: AnyView) -> AnyView {
    let t = use_t("c-rmh-cars");
    let path = use_context::<StoredValue<Address>>().map(|a| a.with_value(|a| a.path.to_string())).unwrap_or_default();
    let current =
        |to: &str| (path == to || (to != "/rmh-cars" && path.starts_with(&format!("{to}/")))).then_some("page");
    let items = [
        ("/rmh-cars/models", t.s("nav-showroom", "Showroom"), "M6 26V6l20 20H6ZM11 21v-5l5 5h-5M6 29h20"),
        (
            "/rmh-cars/rideshare",
            t.s("nav-rideshare", "Rideshare"),
            "M16 5a11 11 0 1 0 0 22a11 11 0 1 0 0-22ZM16 13a3 3 0 1 0 0 6a3 3 0 1 0 0-6ZM16 5v8M16 19v8M5 16h8M19 16h8",
        ),
        ("/rmh-cars/fares", t.s("nav-fares", "Tariff"), "M7 27V5M7 6h16l-4 5 4 5H7M4 27h10"),
        ("/rmh-cars/safety", t.s("nav-safety", "Safety"), "M16 4l10 10-10 10L6 14 16 4ZM16 24v5M12 29h8"),
        (
            "/rmh-cars/ownership",
            t.s("nav-ownership", "Ownership"),
            "M10 5a5 5 0 1 0 0 10a5 5 0 1 0 0-10ZM13.5 13.5L27 27M22 22l3-3M25 25l3-3",
        ),
        ("/rmh-cars/heritage", t.s("nav-heritage", "Heritage"), "M9 28V12a7 7 0 0 1 14 0v16M6 28h20M13 16h6M13 20h6"),
    ];
    let request = t.s("cta-ride", "Request a ride");
    let drive = t.s("cta-drive", "Drive with us");
    let menu_open = t.s("menu-open", "Menu");
    let tariff = t
        .with(
            "footer-tariff-line",
            "The tariff: {{base}} + {{perKm}} a km + {{perMin}} a minute, times the class, never less than {{min}}.",
            &[
                ("base", &fmt::usd(calc::BASE_CENTS)),
                ("perKm", &fmt::usd(calc::PER_KM_CENTS)),
                ("perMin", &fmt::usd(calc::PER_MIN_CENTS)),
                ("min", &fmt::usd(calc::MINIMUM_CENTS)),
            ],
        )
        .into_owned();
    view! {
        <meta name="theme-color" content="#0b0809" />
        <div class="rmhc-root">
            <svg class="rmhc-defs" aria-hidden="true" focusable="false" width="0" height="0" inner_html=GILT></svg>
            <a class="rmhc-skip" href="#rmhc-main">{t.s("skip-to-content", "Skip to content")}</a>
            <header class="rmhc-nav">
                <div class="rmhc-nav-inner">
                    <a class="rmhc-brand" href="/rmh-cars" aria-label=t.s("brand-home", "RMH Cars, the Royal Mews: home")>
                        <svg viewBox="0 0 64 44" class="rmhc-brand-crown" aria-hidden="true" focusable="false" inner_html=CROWN></svg>
                        <span>{t.s("brand-name", "RMH Cars")}</span>
                    </a>
                    <nav class="rmhc-nav-links" aria-label=t.s("nav-primary-label", "Primary")>
                        {items
                            .map(|(to, label, _)| view! { <a class="rmhc-link" href=to aria-current=current(to)>{label}</a> })
                            .into_iter()
                            .collect_view()}
                    </nav>
                    <div class="rmhc-nav-right">
                        <a class="rmhc-cta rmhc-cta-gilt rmhc-nav-cta" href="/rmh-cars/ride" aria-current=current("/rmh-cars/ride")>
                            {t.s("nav-ride", "Ride")}
                        </a>
                        <a class="rmhc-cta rmhc-cta-line rmhc-nav-cta" href="/rmh-cars/drive" aria-current=current("/rmh-cars/drive")>
                            {t.s("nav-drive", "Drive")}
                        </a>
                        <button
                            type="button"
                            class="rmhc-nav-toggle"
                            aria-expanded="false"
                            aria-controls="rmhc-menu"
                            data-open=menu_open
                            data-close=t.s("menu-close", "Close")
                        >
                            {menu_open}
                        </button>
                    </div>
                </div>
            </header>
            <div id="rmhc-menu" class="rmhc-menu" hidden=true>
                <nav class="rmhc-wrap rmhc-menu-inner" aria-label=t.s("nav-menu-label", "Menu")>
                    <a class="rmhc-menu-link" href="/rmh-cars">
                        {glyph("M8 28V14a8 8 0 0 1 16 0v14M16 6v22M8 28h16")}
                        {t.s("nav-home", "The Mews")}
                    </a>
                    {items
                        .map(|(to, label, path)| {
                            view! {
                                <div class="rmhc-menu-group">
                                    <a class="rmhc-menu-link" href=to aria-current=current(to)>
                                        {glyph(path)}
                                        {label}
                                    </a>
                                    {(to == "/rmh-cars/models")
                                        .then(|| {
                                            view! {
                                                <ul class="rmhc-menu-models">
                                                    {models()
                                                        .map(|(slug, name, epithet)| {
                                                            view! {
                                                                <li>
                                                                    <a class="rmhc-menu-model" href=format!("/rmh-cars/models/{slug}")>
                                                                        <span>{name}</span>
                                                                        <span class="rmhc-menu-epithet">{epithet}</span>
                                                                    </a>
                                                                </li>
                                                            }
                                                        })
                                                        .into_iter()
                                                        .collect_view()}
                                                </ul>
                                            }
                                        })}
                                </div>
                            }
                        })
                        .into_iter()
                        .collect_view()}
                    <div class="rmhc-menu-actions">
                        <a class="rmhc-cta rmhc-cta-gilt" href="/rmh-cars/ride">{request}</a>
                        <a class="rmhc-cta rmhc-cta-line" href="/rmh-cars/drive">{drive}</a>
                    </div>
                </nav>
            </div>
            <div class="rmhc-wipe rmhc-arrive" aria-hidden="true">
                <span class="rmhc-wipe-door rmhc-wipe-door-s"></span>
                <span class="rmhc-wipe-door rmhc-wipe-door-e"></span>
            </div>
            <main id="rmhc-main">{body}</main>
            <footer class="rmhc-footer">
                <div class="rmhc-wrap rmhc-livery">
                    <p class="rmhc-livery-h">{t.s("footer-showroom", "The showroom")}</p>
                    <ul class="rmhc-livery-models">
                        {models()
                            .map(|(slug, name, epithet)| {
                                view! {
                                    <li>
                                        <a class="rmhc-link" href=format!("/rmh-cars/models/{slug}")>
                                            {name}
                                            " "
                                            <span class="rmhc-footer-aside">{epithet}</span>
                                        </a>
                                    </li>
                                }
                            })
                            .into_iter()
                            .collect_view()}
                    </ul>
                    <p class="rmhc-livery-tariff" dir="auto">
                        <a class="rmhc-link" href="/rmh-cars/fares">{tariff}</a>
                    </p>
                    <nav class="rmhc-livery-links" aria-label=t.s("footer-nav-label", "The Mews")>
                        <a class="rmhc-link" href="/rmh-cars/ride" aria-current=current("/rmh-cars/ride")>{request}</a>
                        <a class="rmhc-link" href="/rmh-cars/drive" aria-current=current("/rmh-cars/drive")>{drive}</a>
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
        </div>
    }
    .into_any()
}

/// What an app is drawn from, beside it for the browser.
pub fn boot(boot: &impl Serialize) -> impl IntoView {
    let json = serde_json::to_string(boot).unwrap_or_else(|_| "{}".into()).replace('<', "\\u003c");
    view! { <script type="application/json" data-cars-boot="" inner_html=json></script> }
}

/// The map widget's address, which the build answers last (`scripts/web-rs/bridge.ts`, `cars-map`).
pub fn map_src(answers: &Answers) -> Option<String> {
    let last = answers.0.len().checked_sub(1)?;
    let said: serde_json::Value = answers.found(last)?;
    said["src"].as_str().map(str::to_owned)
}
