//! The links of a post: the preview card (`components/feed/LinkPreview.tsx`) and the check of where each leads
//! (`components/safety/SafeLink.tsx`). Part of `post`.

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{Element, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit, Url};

use super::dom::{all, build, esc};
use super::{api, listen};
use crate::calc::link_risk::normalize_host;
use crate::calc::link_title::{from_segment, tidy, wayback_iso};
use crate::i18n::{Locale, use_t};
use crate::icons::Icon;

/// The links a member wrote into a post's words.
const WRITTEN: &str = "article[data-feed-post] a[target='_blank'].break-all";

#[derive(Serialize)]
struct Hosts<'a> {
    hosts: &'a [String],
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Og {
    title: Option<String>,
    description: Option<String>,
    image: Option<String>,
    icon: Option<String>,
    site_name: Option<String>,
    archived_url: Option<String>,
    archived_at: Option<String>,
}

fn host_of(href: &str) -> Option<String> {
    let url = Url::new(href).ok()?;
    matches!(url.protocol().as_str(), "http:" | "https:").then(|| normalize_host(&url.hostname())).flatten()
}

fn out(href: &str) -> String {
    ["/out?url=", &String::from(js_sys::encode_uri_component(href))].concat()
}

/// Sends a link through `/out` when its host cannot be read, or the site flags it. The hosts of one page are asked
/// about together.
fn check(links: Vec<Element>) {
    let mut asked: Vec<(Element, String)> = Vec::new();
    for link in links {
        let Some(href) = link.get_attribute("href") else { continue };
        match host_of(&href) {
            Some(host) => asked.push((link, host)),
            None => {
                let _ = link.set_attribute("href", &out(&href));
            }
        }
    }
    let mut hosts: Vec<String> = asked.iter().map(|(_, host)| host.clone()).collect();
    hosts.sort();
    hosts.dedup();
    for batch in hosts.chunks(20) {
        let batch = batch.to_vec();
        let asked = asked.clone();
        spawn_local(async move {
            let body = Hosts { hosts: &batch };
            let Ok(said) = api::send::<Value>("POST", "/api/links/check", &body).await else { return };
            for (link, host) in asked {
                let risk = &said["risk"][&host];
                if (risk == "deny" || risk == "new")
                    && let Some(href) = link.get_attribute("href")
                {
                    let _ = link.set_attribute("href", &out(&href));
                }
            }
        });
    }
}

fn icon(which: Icon, class: &str) -> String {
    let (name, shapes) = which.data();
    [
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" class=""#,
        name,
        " ",
        class,
        "\">",
        shapes,
        "</svg>",
    ]
    .concat()
}

fn archived(at: Option<&str>) -> String {
    let t = use_t("f-posts-plus");
    let words = match at.and_then(wayback_iso) {
        Some(iso) => {
            let date = js_sys::Date::new(&iso.into());
            let date = String::from(date.to_locale_date_string(Locale::current().code, &js_sys::Object::new()));
            t.with("archived-copy-dated", "Archived copy · saved {{date}}", &[("date", &date)]).into_owned()
        }
        None => t.s("archived-copy", "Archived copy").to_owned(),
    };
    [
        r#"<p class="mb-0.5 flex items-center gap-1 text-xs font-semibold text-site-warning">"#,
        &icon(Icon::Archive, "w-3 h-3"),
        &esc(&words),
        "</p>",
    ]
    .concat()
}

/// The card, or with no host to name the bare link the words lost.
fn card(url: &str, og: Option<Og>) -> Option<Element> {
    let parsed = Url::new(url).ok();
    let host = parsed.as_ref().map(Url::hostname).unwrap_or_default();
    let host = host.strip_prefix("www.").unwrap_or(&host);
    if host.is_empty() {
        let url_text = esc(url);
        return build(&[
            r#"<a target="_blank" rel="noopener noreferrer" class="text-site-accent hover:underline break-all" href=""#,
            &url_text,
            "\">",
            &url_text,
            "</a>",
        ]
        .concat());
    }
    let og = og.unwrap_or_default();
    let filled = |text: &Option<String>| text.clone().filter(|t| !t.is_empty());
    // A page that could not be read is still a card: host, icon, and a title from its path.
    let read = filled(&og.title).is_some() || filled(&og.description).is_some();
    let thumb = read.then(|| filled(&og.image)).flatten();
    let title = match (read, filled(&og.title)) {
        (true, Some(title)) => Some(tidy(&title, og.site_name.as_deref(), host)),
        (true, None) => None,
        (false, _) => parsed.as_ref().and_then(|u| {
            let path = u.pathname();
            let last = path.split('/').rfind(|p| !p.is_empty())?.to_owned();
            let decoded = js_sys::decode_uri_component(&last).map(String::from).unwrap_or(last);
            from_segment(&decoded)
        }),
    };
    let favicon = og.icon.clone().unwrap_or_else(|| {
        let at = ["https://www.google.com/s2/favicons?domain=", host, "&sz=64"].concat();
        ["/api/image-proxy?url=", &String::from(js_sys::encode_uri_component(&at))].concat()
    });
    let mut html = String::from(r#"<a target="_blank" rel="noopener noreferrer" class="lq-link mt-4" href=""#);
    html += &esc(og.archived_url.as_deref().unwrap_or(url));
    html += r#""><span class="lq-link__text">"#;
    if og.archived_url.is_some() {
        html += &archived(og.archived_at.as_deref());
    }
    html += r#"<span class="lq-link__host">"#;
    if favicon.is_empty() {
        html += &icon(Icon::Globe, "");
    } else {
        html += &[r#"<img src=""#, &esc(&favicon), r#"" alt="" loading="lazy" decoding="async">"#].concat();
    }
    html += &["<bdi>", &esc(host), "</bdi></span>"].concat();
    let description = read.then(|| filled(&og.description)).flatten();
    for (class, text) in [("lq-link__title", title), ("lq-link__deck", description)] {
        if let Some(text) = text {
            html += &[r#"<span dir="auto" class=""#, class, "\">", &esc(&text), "</span>"].concat();
        }
    }
    html += "</span>";
    match thumb {
        Some(src) => {
            html += &[
                r#"<span class="lq-link__thumb"><img src=""#,
                &esc(&src),
                r#"" alt="" loading="lazy" decoding="async"></span>"#,
            ]
            .concat();
        }
        None => html += &arrow(),
    }
    html += "</a>";
    build(&html)
}

fn arrow() -> String {
    [r#"<span class="lq-link__go" aria-hidden="true">"#, &icon(Icon::ArrowUpRight, ""), "</span>"].concat()
}

fn fill(place: Element) {
    let Some(url) = place.get_attribute("data-preview") else { return };
    spawn_local(async move {
        let ask = ["/api/oembed?type=og&url=", &String::from(js_sys::encode_uri_component(&url))].concat();
        let og = api::get::<Og>(&ask).await.ok();
        let Some(card) = card(&url, og) else { return };
        let _ = place.replace_with_with_node_1(&card);
        check(vec![card]);
    });
}

pub fn attach() {
    let page = document();
    // A card's picture or icon that does not load gives way, as in React.
    listen(&page, "error", true, |event| {
        let Some(img) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(holder) = img.parent_element() else { return };
        let class = holder.class_name();
        let other = match class.as_str() {
            "lq-link__host" => icon(Icon::Globe, ""),
            "lq-link__thumb" => arrow(),
            _ => return,
        };
        let replaced = if class == "lq-link__host" { img } else { holder };
        if let Some(other) = build(&other) {
            let _ = replaced.replace_with_with_node_1(&other);
        }
    });
    if let Some(root) = page.document_element() {
        added(&root);
    }
}

/// What is done to each card under `root`, once.
pub fn added(root: &Element) {
    check(all::<Element>(root, WRITTEN));
    let places = all::<Element>(root, "[data-slot='link-preview-skeleton'][data-preview]");
    if places.is_empty() {
        return;
    }
    let near = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    observer.unobserve(&entry.target());
                    fill(entry.target());
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    let Ok(observer) = IntersectionObserver::new_with_options(near.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for place in places {
        observer.observe(&place);
    }
}
