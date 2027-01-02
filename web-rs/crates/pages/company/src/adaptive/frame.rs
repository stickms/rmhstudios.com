//! The frame of every page (`components/rmhtech/Layout.tsx`, `Shell.tsx`, `keynote/PageBand.tsx`): the skip link, the
//! bar and its menu, the keynote band under the page, the footer. `browser/adaptive.rs` works the menu.

use leptos::prelude::*;

use super::{Data, Photo};
use crate::i18n::{T, use_t};
use crate::link::{Link, current_path, is_within};

const B: &str = "/adaptive-intelligence";
pub const ACCESS_EMAIL: &str = "info@rmhstudios.com";
pub const CAREERS_EMAIL: &str = "careers@rmhstudios.com";

/// The name of a page, as the bar, the menu and the footer say it (`useNav`, `useDirectoryNames`).
pub fn name(t: T, page: &str) -> &'static str {
    match page {
        "emulator" => t.s("nav.emulator", "Emulator"),
        "models" => t.s("nav.models", "Models"),
        "simulations" => t.s("nav.simulations", "Simulations"),
        "compute" => t.s("nav.compute", "Compute"),
        "neuromorphic" => t.s("nav.neuromorphic", "Neuromorphic"),
        "ledger" => t.s("nav.ledger", "Ledger"),
        "method" => t.s("nav.method", "Validation"),
        "open-problems" => t.s("nav.open-problems", "Open problems"),
        "ethics" => t.s("nav.ethics", "Ethics"),
        "careers" => t.s("nav.careers", "Careers"),
        "fly" => t.s("dir.fly", "Fly brain"),
        "lab" => t.s("dir.lab", "Brain lab"),
        "contact" => t.s("dir.contact", "Contact"),
        "credits" => t.s("dir.credits", "Credits"),
        "index" => t.s("dir.index", "Index"),
        "model" => t.s("dir.model", "A model, as a datasheet"),
        "simulation" => t.s("dir.simulation", "A study, as a listing"),
        _ => "",
    }
}

fn to(page: &str) -> String {
    format!("{B}/{page}")
}

fn menu(t: T) -> impl IntoView {
    let groups: [(&str, &str, &[&str]); 4] = [
        ("explore", t.s("menu.group.explore", "Explore"), &["", "fly", "lab"]),
        (
            "system",
            t.s("footer.system", "The system"),
            &["emulator", "models", "simulations", "compute", "neuromorphic"],
        ),
        ("evidence", t.s("footer.evidence", "Evidence"), &["ledger", "method", "open-problems", "ethics"]),
        ("company", t.s("footer.company", "Company"), &["careers", "contact", "credits"]),
    ];
    let path = current_path();
    // Each heading and row rises a step after the one before it; `--i` is its place.
    let mut step = 0;
    let mut at = move || {
        step += 1;
        format!("--i:{}", step - 1)
    };
    let groups = groups
        .into_iter()
        .map(|(key, title, pages)| {
            let heading = format!("ai-index-h-{key}");
            let style = at();
            let rows = pages
                .iter()
                .map(|page| {
                    let (href, label) = match *page {
                        "" => (B.to_owned(), t.s("menu.overview", "Overview")),
                        page => (to(page), name(t, page)),
                    };
                    let current = if page.is_empty() { *path == *B } else { is_within(&path, &href) };
                    view! {
                        <li>
                            <a
                                href=href
                                class=if current { "ai-index-row active" } else { "ai-index-row" }
                                aria-current=current.then_some("page")
                                style=at()
                            >
                                <span class="ai-index-dot" aria-hidden="true"></span>
                                {label}
                            </a>
                        </li>
                    }
                })
                .collect_view();
            let labelled = heading.clone();
            view! {
                <section class="ai-index-group" aria-labelledby=labelled>
                    <h2 id=heading class="ai-index-h" style=style>
                        {title}
                    </h2>
                    <ul class="ai-index-list">{rows}</ul>
                </section>
            }
        })
        .collect_view();
    view! {
        <div id="ai-index" class="ai-index" hidden="" data-state="closed">
            <nav class="ai-index-in" aria-label=t.s("nav.index-label", "Index of pages")>
                <div class="ai-index-groups">{groups}</div>
                <a
                    href=to("contact")
                    class="ai-index-cta"
                    aria-current=is_within(&path, &to("contact")).then_some("page")
                    style=at()
                >
                    {t.s("request-access", "Request access")}
                </a>
            </nav>
        </div>
    }
}

fn bar(t: T) -> impl IntoView {
    let links = ["fly", "lab", "models", "simulations", "emulator", "ledger"]
        .into_iter()
        .map(|page| view! { <Link to=to(page) class="ai-bar-link">{name(t, page)}</Link> })
        .collect_view();
    let open = t.s("nav.open-menu", "Open menu");
    view! {
        <header class="ai-bar">
            <div class="ai-bar-in">
                <a class="ai-brand" href=B aria-label=t.s("ai-home", "Adaptive Intelligence home")>
                    <img class="ai-brand-mark" src="/brand/adaptive-intelligence-mark.svg" alt="" width="30" height="30" />
                    <span class="ai-brand-name">"Adaptive Intelligence"</span>
                </a>
                <nav class="ai-bar-nav" aria-label=t.s("nav.primary-label", "Primary")>
                    {links}
                </nav>
                // Both glyphs are drawn in one cell; the three lines turn into the cross (shell.css).
                <button
                    type="button"
                    class="ai-bar-btn"
                    aria-expanded="false"
                    aria-controls="ai-index"
                    aria-label=open
                    data-open-label=open
                    data-close-label=t.s("nav.close-menu", "Close menu")
                >
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        width="24"
                        height="24"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.75"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class="lucide lucide-menu ai-burger-menu"
                        aria-hidden="true"
                    >
                        <path d="M4 5h16"></path>
                        <path d="M4 12h16"></path>
                        <path d="M4 19h16"></path>
                    </svg>
                    <svg
                        xmlns="http://www.w3.org/2000/svg"
                        width="24"
                        height="24"
                        viewBox="0 0 24 24"
                        fill="none"
                        stroke="currentColor"
                        stroke-width="1.75"
                        stroke-linecap="round"
                        stroke-linejoin="round"
                        class="lucide lucide-x ai-burger-x"
                        aria-hidden="true"
                    >
                        <path d="M18 6 6 18"></path>
                        <path d="m6 6 12 12"></path>
                    </svg>
                </button>
            </div>
        </header>
    }
}

fn footer(t: T) -> impl IntoView {
    let column = |title: &'static str, pages: &[&str]| {
        let links = pages
            .iter()
            .map(|page| {
                let label = match *page {
                    "contact" => t.s("footer.contact", "Contact and access"),
                    page => name(t, page),
                };
                view! { <Link to=to(page) class="ai-foot-link">{label}</Link> }
            })
            .collect_view();
        view! {
            <nav aria-label=title>
                <h2 class="ai-foot-h">{title}</h2>
                {links}
                {pages.contains(&"contact").then(|| {
                    view! {
                        <a href=format!("mailto:{ACCESS_EMAIL}") class="ai-foot-link">
                            {ACCESS_EMAIL}
                        </a>
                        <a href="/deeplink" class="ai-foot-link">
                            {t.s("footer.deeplink", "Sister venture: RMH Deeplink")}
                        </a>
                    }
                })}
            </nav>
        }
    };
    view! {
        <footer class="ai-foot">
            <div class="ai-foot-in">
                <div class="ai-foot-cols">
                    <div>
                        <p class="ai-foot-name">"Adaptive Intelligence"</p>
                        <p class="ai-foot-tag">{t.s("footer.tag", "The brain in silico: simulations you can re-run.")}</p>
                    </div>
                    {column(t.s("footer.simulators", "Simulators"), &["fly", "lab"])}
                    {column(t.s("footer.system", "The system"), &["emulator", "ledger", "compute", "neuromorphic"])}
                    {column(
                        t.s("footer.evidence", "Evidence"),
                        &["models", "simulations", "method", "open-problems", "ethics"],
                    )}
                    {column(t.s("footer.company", "Company"), &["careers", "contact", "credits"])}
                </div>
                <p class="ai-foot-memorial">{t.s("footer.memorial", "In memory of Steve Jobs, 1955–2011.")}</p>
                <p class="ai-foot-set">
                    {t.s(
                        "footer.set-5",
                        "Set in Inter and DM Mono. Photographs of Steve Jobs are used with the consent of his estate. Every picture is credited on the credits page.",
                    )}
                </p>
                <div class="ai-foot-base">
                    <a class="ai-foot-link" href="/">
                        <span aria-hidden="true" class="ai-foot-arrow">
                            "←"
                        </span>
                        " "
                        "RMH Studios"
                    </a>
                    <span>{t.s("copyright", "© 2026 Adaptive Intelligence")}</span>
                    <span>{t.s("venture-credit-2", "A venture from RMH Studios")}</span>
                </div>
                <p class="ai-foot-note">
                    {t.s(
                        "footer.note-v2",
                        "Everything here is computational (models, numerics and software). Nothing on this site is medical, and no simulation described claims to be conscious.",
                    )}
                </p>
            </div>
        </footer>
    }
}

/// The frame around a page, with the band of photograph and quote at its foot (`page` names which).
pub fn frame(data: &Data, page: &'static str, content: impl IntoView + 'static) -> AnyView {
    let t = use_t("c-rmhtech");
    view! {
        <div class="tmc-root" data-ai-ground="paper">
            <a class="ai-skip" href="#main">
                {t.s("skip-to-content", "Skip to content")}
            </a>
            {bar(t)}
            {menu(t)}
            <main id="main">
                {content}
                {band(t, data, page)}
            </main>
            {footer(t)}
        </div>
    }
    .into_any()
}

/// Which photograph is at the foot of each page, in the order the pages are listed (`useBands`).
pub const BAND_PHOTOS: [(&str, &str); 13] = [
    ("models", "talk-portrait-2008"),
    ("model", "bitmap-1984"),
    ("simulations", "wraps-up-2007"),
    ("simulation", "leopard-2008"),
    ("emulator", "macworld-2005"),
    ("method", "wwdc-2007"),
    ("ledger", "lasica-2007"),
    ("compute", "tablet-2010"),
    ("neuromorphic", "gotfryd-1984"),
    ("ethics", "headshot-2010"),
    ("open-problems", "bitmap-1972"),
    ("careers", "joi-2007"),
    ("contact", "bitmap-2010"),
];

pub fn photo<'a>(data: &'a Data, id: &str) -> Option<&'a Photo> {
    data.photos.iter().find(|photo| photo.id == id)
}

/// The quotation, its source and what the print shows, for the pages drawn here.
fn words(t: T, page: &str) -> Option<(&'static str, &'static str, &'static str)> {
    Some(match page {
        "ethics" => (
            t.s("keynote.band.ethics.quote", "“It’s technology married with liberal arts, married with the humanities, that yields us the result that makes our heart sing.”"),
            t.s("keynote.band.ethics.cite", "Introducing the second iPad, 2011"),
            t.s("keynote.band.alt-2010", "Steve Jobs smiling and holding up a phone, in black and white."),
        ),
        "open-problems" => (
            t.s("keynote.band.open-problems.quote", "“Stay hungry. Stay foolish.”"),
            t.s("keynote.band.open-problems.cite", "Commencement address, Stanford, 2005, after the Whole Earth Catalog"),
            t.s("keynote.band.alt-1972", "A teenage Steve Jobs in 1972, printed as a one-bit dither."),
        ),
        "careers" => (
            t.s("keynote.band.careers.quote", "“The only way to do great work is to love what you do.”"),
            t.s("keynote.band.careers.cite", "Commencement address, Stanford, 2005"),
            t.s("keynote.band.alt-chair", "Steve Jobs seated in a leather armchair, mid-sentence, in black and white."),
        ),
        "contact" => (
            t.s("keynote.band.contact.quote", "“Your time is limited, so don’t waste it living someone else’s life.”"),
            t.s("keynote.band.contact.cite", "Commencement address, Stanford, 2005"),
            t.s("keynote.band.alt-2010-bitmap", "Steve Jobs smiling and holding up a phone, printed as a one-bit dither."),
        ),
        _ => return None,
    })
}

fn band(t: T, data: &Data, page: &str) -> Option<impl IntoView + use<>> {
    let (quote, cite, alt) = words(t, page)?;
    let id = BAND_PHOTOS.iter().find(|(of, _)| *of == page)?.1;
    let p = photo(data, id)?.clone();
    let wide = p.width > p.height;
    let sizes = if wide { "(min-width: 900px) 560px, 92vw" } else { "(min-width: 900px) 360px, 70vw" };
    Some(view! {
        <aside
            class="kn-band"
            data-wide=wide.then_some("")
            aria-label=t.s("keynote.band.label", "In memory of Steve Jobs")
        >
            <div class="kn-band-in">
                <figure class="kn-band-fig">
                    <div class="kn-band-frame">
                        <div class="kn-band-print" data-bitmap=p.bitmap.then_some("")>
                            <img
                                src=p.src
                                srcset=p.srcset
                                width=p.width
                                height=p.height
                                sizes=sizes
                                alt=alt
                                loading="lazy"
                                decoding="async"
                            />
                        </div>
                    </div>
                    <figcaption class="kn-band-credit">{p.year}</figcaption>
                </figure>
                <blockquote class="kn-band-quote">
                    <p>{quote}</p>
                    <footer>
                        <span class="kn-band-who">"Steve Jobs"</span>
                        " "
                        <cite>{cite}</cite>
                    </footer>
                </blockquote>
            </div>
        </aside>
    })
}
