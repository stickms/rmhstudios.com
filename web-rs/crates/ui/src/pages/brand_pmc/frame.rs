//! `Layout.tsx` with its `Nav`, `MenuOverlay` and `Footer`. The page wipe between React's routes is not drawn: here
//! every page is a document of its own.

use crate::i18n::use_t;
use leptos::prelude::*;

use super::media;
use super::parts::{current, link};
use super::units;

pub fn frame(at: &str, page: impl IntoView + 'static) -> AnyView {
    let t = use_t("c-rmh-pmc");
    view! {
        <div class="rmhp-root">
            <a class="skip-link" href="#main">
                {t.s("skip-to-content", "Skip to content")}
            </a>
            {nav(at)}
            {menu(at)}
            <main id="main">{page}</main>
            {footer(at)}
        </div>
    }
    .into_any()
}

/// Address, words, and the picture the open menu shows for it.
fn items() -> [(&'static str, &'static str, &'static str); 4] {
    let t = use_t("c-rmh-pmc");
    [
        ("/rmh-pmc/capabilities", t.s("nav-capabilities", "Capabilities"), media::pg_capabilities().poster),
        ("/rmh-pmc/operations", t.s("nav-operations", "Operations"), media::pg_operations().poster),
        ("/rmh-pmc/careers", t.s("nav-careers", "Careers"), media::pg_careers().poster),
        ("/rmh-pmc/command", t.s("nav-command", "Command"), media::pg_command().poster),
    ]
}

/// One of the four in the bar or the menu. An article marks Operations as current too.
fn item(
    at: &str,
    to: &'static str,
    class: &str,
    picture: Option<&'static str>,
    body: impl IntoView + 'static,
) -> AnyView {
    let active = current(at, to);
    let marked = active || (to == "/rmh-pmc/operations" && at.starts_with("/rmh-pmc/newsroom/"));
    let class = if active { format!("{class} active") } else { class.to_owned() };
    view! {
        <a
            class=class
            href=to
            data-status=active.then_some("active")
            aria-current=marked.then_some("page")
            data-pic=picture
        >
            {body}
        </a>
    }
    .into_any()
}

fn nav(at: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-pmc");
    let links = items().map(|(to, label, _)| item(at, to, "link-draw", None, label)).collect_view();
    let brand = current(at, "/rmh-pmc");
    view! {
        <header class="nav" data-solid="false" data-hidden="false">
            <div class="nav-inner">
                <div class="nav-left">
                    <a class="nav-back" href="/" aria-label=t.s("back-to-rmh-studios", "Back to RMH Studios")>
                        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
                            <path d="M14.5 8h-12M7 3.5 2.5 8 7 12.5"></path>
                        </svg>
                        <span class="nav-back-label">{t.s("back-to-rmh-studios-label", "RMH Studios")}</span>
                    </a>
                    <a
                        class=if brand { "nav-brand t-heading active" } else { "nav-brand t-heading" }
                        href="/rmh-pmc"
                        aria-label=t.s("rmh-pmc-home", "RMH PMC home")
                        data-status=brand.then_some("active")
                        aria-current=brand.then_some("page")
                    >
                        {t.s("brand-name", "RMH PMC")}
                    </a>
                </div>
                <nav class="nav-links" aria-label=t.s("nav-primary-label", "Primary")>
                    {links}
                </nav>
                <div class="nav-right">
                    {link(
                        at,
                        "/rmh-pmc/contact".to_owned(),
                        "cta cta-line nav-cta",
                        view! { <span class="cta-label">{t.s("request-briefing", "Request a briefing")}</span> },
                    )}
                    <button
                        type="button"
                        class="nav-toggle"
                        aria-expanded="false"
                        aria-controls="pmc-menu"
                        data-close=t.s("close-menu", "Close")
                    >
                        <span class="nav-toggle-label">{t.s("open-menu-v2", "Menu")}</span>
                    </button>
                </div>
            </div>
        </header>
    }
}

fn menu(at: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-pmc");
    let links = items()
        .map(|(to, label, picture)| {
            let body = view! {
                <span class="menu-mask">
                    <span class="menu-text">{label}</span>
                </span>
            };
            item(at, to, "t-display menu-link", Some(picture), body)
        })
        .collect_view();
    view! {
        <div id="pmc-menu" class="menu" data-open="false" data-phase="closed" hidden>
            <nav class="menu-inner wrap" aria-label=t.s("nav-menu-label", "Menu")>
                {links}
                {link(at, "/rmh-pmc/contact".to_owned(), "t-heading menu-link menu-contact", t.s("request-briefing", "Request a briefing"))}
                <a href="/" class="t-heading menu-link menu-back">
                    {t.s("back-to-rmh-studios", "Back to RMH Studios")}
                </a>
            </nav>
        </div>
    }
}

/// The company line; the brand's letters are marked one by one, for the stylesheet to light.
fn company_line(line: &'static str) -> impl IntoView {
    const BRAND: &str = "RMH PMC";
    let Some((before, after)) = line.rsplit_once(BRAND) else {
        return line.into_any();
    };
    let glyphs = BRAND
        .chars()
        .map(|glyph| match glyph {
            ' ' => " ".into_any(),
            _ => view! { <span class="footer-brand-glyph">{glyph.to_string()}</span> }.into_any(),
        })
        .collect_view();
    view! {
        {before}
        <span class="footer-brand">{glyphs}</span>
        {after}
    }
    .into_any()
}

fn footer(at: &str) -> impl IntoView + use<> {
    let t = use_t("c-rmh-pmc");
    let capabilities = units::IDS
        .map(|id| link(at, format!("/rmh-pmc/capabilities/{id}"), "link-draw", units::name(id)))
        .collect_view();
    let company = [
        ("/rmh-pmc/operations", t.s("footer-operations", "Operations")),
        ("/rmh-pmc/careers", t.s("footer-careers", "Careers")),
        ("/rmh-pmc/command", t.s("footer-command", "Command")),
        ("/rmh-pmc/contact", t.s("footer-contact", "Contact")),
    ]
    .map(|(to, label)| link(at, to.to_owned(), "link-draw", label))
    .collect_view();
    view! {
        <footer class="footer">
            <div class="wrap">
                <p class="t-section footer-line">{company_line(t.s("company-line", "Peace through lethality. Order through strength. RMH PMC."))}</p>
                <div class="footer-cols">
                    <div class="footer-col">
                        <h2 class="t-small footer-h">{t.s("footer-capabilities-heading", "Capabilities")}</h2>
                        {capabilities}
                    </div>
                    <div class="footer-col">
                        <h2 class="t-small footer-h">{t.s("footer-company-heading", "Company")}</h2>
                        {company}
                    </div>
                </div>
                <div class="footer-bottom">
                    <span class="t-small">{t.s("copyright-v2", "© 2026 RMH PMC LLC. An RMH Studios company.")}</span>
                    <a href="/" class="t-small link-draw footer-back">
                        {t.s("back-to-rmh-studios", "Back to RMH Studios")}
                    </a>
                </div>
            </div>
        </footer>
    }
}
