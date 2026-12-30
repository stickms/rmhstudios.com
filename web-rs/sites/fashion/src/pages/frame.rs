//! The house's own furniture: the woven-label nav with its pattern-piece menu, the care-label footer and the links.

use leptos::prelude::*;
use site_ui::i18n::use_t;
use site_ui::pages::{Drawn, drawn};

use super::copy;
use crate::data::COLLECTIONS;
use crate::html::e;
use crate::plate;

/// A link as the router's `Link` writes one: marked when `here` is its address or under it.
pub fn a(here: &str, to: &str, class: &str, attrs: &str, inner: &str) -> String {
    let path = to.split(['#', '?']).next().unwrap_or(to);
    let active = here.strip_prefix(path).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'));
    let (space, mark) = if active {
        (if class.is_empty() { "active" } else { " active" }, " data-status=\"active\" aria-current=\"page\"")
    } else {
        ("", "")
    };
    format!("<a href=\"{to}\" class=\"{class}{space}\"{attrs}{mark}>{inner}</a>")
}

pub fn collection_path(id: &str) -> String {
    format!("/rmh-fashion/collections/{id}")
}

const GRAIN: &str = r#"<svg class="fx-grain" viewBox="0 0 12 80" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true" focusable="false" preserveAspectRatio="none"><path d="M6 4V76M2 10L6 3L10 10M2 70L6 77L10 70"></path></svg>"#;

const CARE: &str = concat!(
    r#"<div class="fx-care" aria-hidden="true">"#,
    r#"<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M3 9h22l-3 14H6z"></path><path d="M8 14q2-2 4 0t4 0 4 0"></path></svg>"#,
    r#"<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M14 3L26 25H2z"></path></svg>"#,
    r#"<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.5"><rect x="3" y="3" width="22" height="22"></rect><circle cx="14" cy="14" r="8"></circle></svg>"#,
    r#"<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.5"><path d="M2 22h24V16Q24 8 14 8H4z"></path><circle cx="9" cy="16" r="1"></circle></svg>"#,
    r#"<svg viewBox="0 0 28 28" fill="none" stroke="currentColor" stroke-width="1.5"><circle cx="14" cy="14" r="11"></circle><circle cx="14" cy="14" r="5"></circle></svg>"#,
    "</div>",
);

fn nav_items() -> [(&'static str, &'static str); 5] {
    let t = use_t("c-rmhfashion");
    [
        ("/rmh-fashion/maison", t.s("nav.maison", "The Maison")),
        ("/rmh-fashion/collections", t.s("nav.collections", "Collections")),
        ("/rmh-fashion/atelier", t.s("nav.atelier", "Atelier")),
        ("/rmh-fashion/studio", t.s("nav.studio", "Studio")),
        ("/rmh-fashion/lookbook", t.s("nav.lookbook", "Lookbook")),
    ]
}

fn nav(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let brand = format!(
        "<span class=\"fx-mono-mark\" aria-hidden=\"true\">RF</span><span class=\"fx-brand-word\"><span class=\"fx-brand-rmh\">{}</span><span class=\"fx-brand-name\">{}</span></span>",
        e(t.s("brand-rmh", "RMH")),
        e(t.s("brand-name", "Fashion"))
    );
    let brand = a(
        here,
        "/rmh-fashion",
        "fx-brand",
        &format!(" aria-label=\"{}\"", e(t.s("home-label", "RMH Fashion home"))),
        &brand,
    );
    let links: String = nav_items().iter().map(|(to, label)| a(here, to, "fx-link-nav", "", &e(label))).collect();
    let book = a(here, "/rmh-fashion/appointments", "fx-book", "", &e(t.s("book-fitting", "Book a fitting")));
    let open = e(t.s("nav.open", "Menu"));
    format!(
        "<header class=\"fx-nav\"><div class=\"fx-nav-in\">{brand}<nav class=\"fx-links\" aria-label=\"{}\">{links}</nav>\
         <div class=\"fx-end\">{book}<button type=\"button\" class=\"fx-toggle\" aria-expanded=\"false\" \
         aria-controls=\"rmhf-menu\" data-say-open=\"{open}\" data-say-close=\"{}\">{open}</button></div></div>\
         <div class=\"fx-stitch\" aria-hidden=\"true\"></div></header>",
        e(t.s("nav.primary-label", "Primary")),
        e(t.s("nav.close", "Close")),
    )
}

fn menu(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let piece = |to: &str, name: &str, sub: Option<&str>, small: bool| {
        let is_here = here == to;
        let sub = if is_here { Some(t.s("nav.here", "You are here")) } else { sub };
        let sub = sub.map(|s| format!("<span class=\"fx-piece-sub\">{}</span>", e(s))).unwrap_or_default();
        let inner = format!("{GRAIN}<span class=\"fx-piece-name\">{}</span>{sub}", e(name));
        let class = if small { "fx-piece fx-piece-sm" } else { "fx-piece" };
        format!("<li>{}</li>", a(here, to, class, "", &inner))
    };
    let mut pieces: String = nav_items().iter().map(|(to, label)| piece(to, label, None, false)).collect();
    pieces.push_str(&piece("/rmh-fashion", t.s("nav.home", "Home"), None, true));
    pieces.push_str(&piece(
        "/rmh-fashion/appointments",
        t.s("footer.appointments", "Salons and appointments"),
        None,
        true,
    ));
    let rooms: String = COLLECTIONS
        .iter()
        .map(|c| {
            let words = copy::collection(c.id);
            piece(&collection_path(c.id), words.name, Some(words.season), true)
        })
        .collect();
    format!(
        "<div id=\"rmhf-menu\" class=\"fx-menu\" data-open=\"false\" hidden><nav class=\"fx-menu-in\" aria-label=\"{}\">\
         <ul class=\"fx-pieces\">{pieces}</ul><h2 class=\"fx-caps\">{}</h2><ul class=\"fx-pieces\">{rooms}</ul></nav></div>",
        e(t.s("nav.menu-label", "Menu")),
        e(t.s("footer.collections", "Collections")),
    )
}

fn footer(here: &str) -> String {
    let t = use_t("c-rmhfashion");
    let li = |link: String| format!("<li>{link}</li>");
    let cols: String = COLLECTIONS
        .iter()
        .map(|c| li(a(here, &collection_path(c.id), "fx-link", "", &e(copy::collection(c.id).name))))
        .collect();
    let house: String = [
        ("/rmh-fashion/maison", t.s("nav.maison", "The Maison")),
        ("/rmh-fashion/atelier", t.s("nav.atelier", "Atelier")),
        ("/rmh-fashion/studio", t.s("nav.studio", "Studio")),
        ("/rmh-fashion/lookbook", t.s("nav.lookbook", "Lookbook")),
        ("/rmh-fashion/appointments", t.s("footer.appointments", "Salons and appointments")),
    ]
    .iter()
    .map(|(to, label)| li(a(here, to, "fx-link", "", &e(label))))
    .collect();
    format!(
        "<footer class=\"fx-foot\"><div class=\"fx-stitch\" aria-hidden=\"true\"></div><div class=\"fx-wrap\">\
         <div class=\"fx-foot-in\"><div><p class=\"fx-foot-line\">{}</p>{CARE}</div>\
         <div><h2 class=\"fx-caps\">{}</h2><ul>{cols}</ul></div><div><h2 class=\"fx-caps\">{}</h2><ul>{house}</ul></div>\
         <div><h2 class=\"fx-caps\">{}</h2><p class=\"fx-foot-note\">{}</p></div></div>\
         <div class=\"fx-foot-bottom\"><span>{}</span><a href=\"/\" class=\"fx-link\">{}</a></div></div></footer>",
        e(t.s("footer.line", "Cut from the body outward.")),
        e(t.s("footer.collections", "Collections")),
        e(t.s("footer.house", "The house")),
        e(t.s("footer.fibre", "Content")),
        e(t.s(
            "footer.note-v2",
            "Every look on this site is dressed in your browser from the same wardrobe as the studio. Nothing here is for sale."
        )),
        e(t.s("footer.copyright", "© 2026 RMH Fashion · An RMH Studios company")),
        e(t.s("footer.back", "← RMH Studios")),
    )
}

/// Everything inside `.rmhf-root`, around `page`.
pub fn inner(here: &str, page: &str) -> String {
    let skip = use_t("c-rmhfashion").s("skip", "Skip to content");
    format!(
        "{}<a class=\"fskip\" href=\"#main\">{}</a>{}{}<main id=\"main\">{page}</main>{}",
        plate::DEFS,
        e(skip),
        nav(here),
        menu(here),
        footer(here)
    )
}

pub fn draw(here: &str, scene: &'static str, page: String) -> Option<Drawn> {
    let inner = inner(here, &page);
    drawn(view! { <div class="rmhf-root" data-scene=scene inner_html=inner></div> })
}
