//! The frame every page of this crate is drawn in (`components/homes/chrome/`): the bar, the menu that is the atlas's
//! index sheet, and the foot. `browser/shell.rs` works the menu.

use leptos::prelude::*;
use site_ui::Address;
use site_ui::address::href;
use site_ui::i18n::use_t;
use site_ui::viewer::Viewer;

/// `SURVEY_GROUND` of `lib/homes/pages.ts`: `html` takes it, so the overscroll and the notch match the sheet.
const SURVEY_GROUND: &str = "#f1e5bc";

/// The page an address is, as `lib/homes/pages.ts` names them, and its sheet number.
pub fn page_of(path: &str) -> (&'static str, u8) {
    match path {
        "/homes" => ("index", 1),
        "/homes/compare" => ("compare", 3),
        "/homes/submit" => ("submit", 4),
        "/homes/manage" => ("manage", 5),
        "/homes/rent-split" => ("split", 6),
        _ if path.starts_with("/homes/listing/") => ("listing", 2),
        _ => ("status", 0),
    }
}

/// Whether the reader is a member.
pub fn member() -> bool {
    use_context::<StoredValue<Viewer>>().is_some_and(|v| v.with_value(|v| v.user.is_some()))
}

/// Where "Post a listing" goes: the form, or the sign-in that returns to it.
pub fn post_link() -> String {
    if member() { "/homes/submit".to_owned() } else { login("/homes/submit") }
}

pub fn login(back: &str) -> String {
    href("/login", &[("callbackURL", Some(back))])
}

/// The RMHHomes mark. `open` leaves the right wall off.
pub fn mark(open: bool, class: &'static str) -> impl IntoView {
    let roof = if open { "M5 18V10.5L12 4.5l4.2 3.6" } else { "M5 18V10.5L12 4.5l7 6V18" };
    view! {
        <svg
            class=(!class.is_empty()).then_some(class)
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.6"
            stroke-linecap="square"
            stroke-linejoin="miter"
            aria-hidden="true"
            focusable="false"
        >
            <path class="hm-roof" d=roof></path>
            <path d="M0.8 18H23.2"></path>
            <path d="M0.8 15.6v4.8M23.2 15.6v4.8" stroke-width="1.2"></path>
        </svg>
    }
}

/// The line over every page's heading: "Sheet 3 of 6 / Compare".
pub fn sheet_ref(page: &'static str) -> impl IntoView {
    let t = use_t("c-homes");
    let (name, n) = match page {
        "index" => (t.s("menu-index", "Browse"), 1),
        "listing" => (t.s("sheet-name-listing", "Listing"), 2),
        "compare" => (t.s("menu-compare", "Compare"), 3),
        "submit" => (t.s("menu-submit", "Post a listing"), 4),
        "manage" => (t.s("menu-manage", "Your homes"), 5),
        _ => (t.s("menu-split", "Rent split"), 6),
    };
    let text = t.with("sheet-ref", "Sheet {{n}} of 6 / {{name}}", &[("n", &n), ("name", &name)]).into_owned();
    view! { <p class="hm-ref hm-sheetref">{text}</p> }
}

/// `body` inside the frame. It reads the viewer and the address from the context.
pub fn frame(body: AnyView) -> AnyView {
    let t = use_t("c-homes");
    let path = expect_context::<StoredValue<Address>>().with_value(|a| a.path.to_string());
    let (key, sheet) = page_of(&path);
    let post = post_link();
    let current = |to: &str| (path == to || (to != "/homes" && path.starts_with(&format!("{to}/")))).then_some("page");
    let links = [
        ("/homes", t.s("nav-browse", "Browse")),
        ("/homes/compare", t.s("nav-compare", "Compare")),
        ("/homes/rent-split", t.s("nav-rent-split", "Rent split")),
        ("/homes/manage", t.s("nav-your-homes", "Your homes")),
    ]
    .map(|(to, label)| view! { <a class="hm-link" href=to aria-current=current(to)>{label}</a> })
    .collect_view();
    let rows = [
        (
            "/homes",
            "index",
            1,
            t.s("menu-index", "Browse"),
            t.s("menu-index-line", "A map of every home posted by members"),
        ),
        (
            "/homes/compare",
            "compare",
            3,
            t.s("menu-compare", "Compare"),
            t.s("menu-compare-line", "Saved homes side by side, one ruler per row"),
        ),
        (
            "/homes/submit",
            "submit",
            4,
            t.s("menu-submit", "Post a listing"),
            t.s("menu-submit-line", "Paint the sign, add the photos"),
        ),
        (
            "/homes/manage",
            "manage",
            5,
            t.s("menu-manage", "Your homes"),
            t.s("menu-manage-line", "Your listings, saved homes and alerts"),
        ),
        (
            "/homes/rent-split",
            "split",
            6,
            t.s("menu-split", "Rent split"),
            t.s("menu-split-line", "A floor plan whose areas are what each room pays"),
        ),
    ];
    let sheet_n = |n: u8| t.with("menu-sheet", "Sheet {{n}}", &[("n", &n)]).into_owned();
    let rows = rows
        .map(|(to, id, n, label, line)| {
            let to_href = if to == "/homes/submit" { post.clone() } else { to.to_owned() };
            let any_listing = (id == "index").then(|| {
                view! {
                    <li>
                        <div class="hm-mrow hm-mrow-sub">
                            <span class="hm-mrow-n hm-ref" aria-hidden="true">{sheet_n(2)}</span>
                            <span class="hm-mrow-name">{t.s("menu-listing", "Any listing")}</span>
                            <span class="hm-mrow-line">{t.s("menu-listing-line", "Opened from a lot on the map or a card")}</span>
                            <span class="hm-sw hm-sw-listing" aria-hidden="true"><u></u></span>
                        </div>
                    </li>
                }
            });
            view! {
                <li>
                    <a href=to_href class="hm-mrow" aria-current=(path == to).then_some("page")>
                        <span class="hm-mrow-n hm-ref" aria-hidden="true">{sheet_n(n)}</span>
                        <span class="hm-mrow-name">{label}</span>
                        <span class="hm-mrow-line">{line}</span>
                        <span class=format!("hm-sw hm-sw-{id}") aria-hidden="true"><u></u></span>
                    </a>
                </li>
                {any_listing}
            }
        })
        .collect_view();
    let stamp = if sheet > 0 {
        t.with("stamp", "RMH-HOMES / sheet {{n}} of 6", &[("n", &sheet)]).into_owned()
    } else {
        t.s("stamp-none", "RMH-HOMES / no such sheet").to_owned()
    };
    view! {
        <style>{format!("html{{background-color:{SURVEY_GROUND}}}")}</style>
        <div class="hm-root" data-hm-page=key data-homes-shell>
            <a class="hm-skip" href="#main">{t.s("skip", "Skip to the page")}</a>
            <header class="hm-nav">
                <div class="hm-nav-in">
                    <a href="/homes" class="hm-brand" aria-label=t.s("brand-label", "RMHHomes, all homes")>
                        {mark(false, "hm-brand-mark")}
                        <span class="hm-word" aria-hidden="true">
                            <span>"RMH"</span>
                            <b>"Homes"</b>
                        </span>
                    </a>
                    <nav class="hm-links" aria-label=t.s("nav-label", "RMHHomes")>{links}</nav>
                    <a href=post.clone() class="hm-post">
                        <span class="hm-post-long">{t.s("nav-post", "Post a listing")}</span>
                        <span class="hm-post-short" aria-hidden="true">{t.s("nav-post-short", "Post")}</span>
                    </a>
                    <button
                        type="button"
                        class="hm-menu-btn"
                        aria-expanded="false"
                        aria-controls="hm-menu"
                        data-open=t.s("menu-open", "Menu")
                        data-close=t.s("menu-close", "Close")
                    >
                        {t.s("menu-open", "Menu")}
                    </button>
                </div>
                <div
                    id="hm-menu"
                    class="hm-menu"
                    hidden
                    role="dialog"
                    aria-modal="true"
                    aria-label=t.s("menu-label", "All pages of RMHHomes")
                >
                    <div class="hm-menu-in">
                        <p class="hm-menu-lede">{t.s("menu-lede-atlas", "Every page is one sheet of the atlas.")}</p>
                        <ul class="hm-mrows">{rows}</ul>
                        <p class="hm-menu-back">
                            <a href="/" class="hm-textlink">
                                {t.s("back-to-studios", "Back to RMH Studios")} " " <span aria-hidden="true" class="hm-arw">"→"</span>
                            </a>
                        </p>
                        <div class="hm-menu-end" aria-hidden="true">
                            {mark(false, "")}
                            <span class="hm-ref">{t.s("menu-end", "RMH-HOMES / 6 sheets")}</span>
                        </div>
                    </div>
                </div>
            </header>
            <main id="main" class="hm-main">{body}</main>
            <footer class="hm-foot">
                <div class="hm-foot-rule" aria-hidden="true">{mark(false, "")}</div>
                <div class="hm-foot-in">
                    <p class="hm-stamp">{stamp}</p>
                    <nav class="hm-foot-links" aria-label=t.s("foot-label", "More from RMHHomes")>
                        <a href=post>{t.s("nav-post", "Post a listing")}</a>
                        <a href="/homes/manage">{t.s("nav-your-homes", "Your homes")}</a>
                        <a href="/homes/rent-split">{t.s("nav-rent-split", "Rent split")}</a>
                        <a href="/">"RMH Studios"</a>
                        <a href="/privacy">{t.s("foot-privacy", "Privacy")}</a>
                        <a href="/terms">{t.s("foot-terms", "Terms")}</a>
                    </nav>
                    <p class="hm-credit">
                        {t.s("osm-credit-pre", "Map data ©")} " "
                        <a href="https://www.openstreetmap.org/copyright" rel="noreferrer noopener">
                            {t.s("osm-credit", "OpenStreetMap contributors")}
                        </a>
                    </p>
                </div>
            </footer>
        </div>
    }
    .into_any()
}
