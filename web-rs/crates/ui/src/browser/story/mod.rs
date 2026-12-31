//! The reading tools of a news article written for the site and of a Log, on the markup `pages/news_story.rs` and
//! `pages/blog.rs` draw: footnote and
//! glossary popovers, sidenotes, the reading ruler, Listen, highlights and notes with their dialogs, passage links and
//! the reading clock (`components/reading/`). Anchoring, painting and speaking are the site's own TypeScript, a widget
//! of the island build (`components/reading/rust-widget.ts`). A part of its own, fetched on such a page only.

mod cards;
pub(super) mod highlights;
pub(super) mod listen;
pub(super) mod popover;
pub(super) mod ruler;

use std::rc::Rc;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::Element;

use super::dom::{find, set_attr};
use super::{field, listen as hear};

/// The widget, once its file has run. The book reader's text view works with it and with the parts above as well.
#[derive(Clone)]
pub struct Tools(JsValue);

impl Tools {
    fn loaded() -> Option<Self> {
        let api = field(&window(), "__rmhReading");
        api.is_object().then_some(Self(api))
    }

    pub(super) fn call(&self, name: &str, args: &[JsValue]) -> JsValue {
        let Ok(run) = field(&self.0, name).dyn_into::<js_sys::Function>() else { return JsValue::UNDEFINED };
        run.apply(&self.0, &args.iter().collect::<js_sys::Array>()).unwrap_or(JsValue::UNDEFINED)
    }

    /// What a call answers as JSON; None for the empty string that says "nothing".
    pub(super) fn read<T: serde::de::DeserializeOwned>(&self, name: &str, args: &[JsValue]) -> Option<T> {
        serde_json::from_str(&self.call(name, args).as_string()?).ok()
    }

    pub(super) fn text(&self, name: &str, args: &[JsValue]) -> String {
        self.call(name, args).as_string().unwrap_or_default()
    }
}

/// Runs `then` with the widget: at once when an earlier page of this document loaded it.
pub(super) fn widget(src: &str, then: impl FnOnce(Tools) + 'static) {
    if let Some(tools) = Tools::loaded() {
        return then(tools);
    }
    let Some(head) = document().head() else { return };
    let Ok(script) = document().create_element("script") else { return };
    set_attr(&script, "type", Some("module"));
    set_attr(&script, "src", Some(src));
    let loaded = Closure::once_into_js(move || {
        if let Some(tools) = Tools::loaded() {
            then(tools);
        }
    });
    let _ = script.add_event_listener_with_callback("load", loaded.unchecked_ref());
    let _ = head.append_child(&script);
}

/// `?p=`, a passage link's code (`parsePassageSearch`).
pub(super) fn passage() -> Option<String> {
    let search = window().location().search().ok()?;
    let code = search.trim_start_matches('?').split('&').find_map(|pair| pair.strip_prefix("p="))?;
    let code = js_sys::decode_uri_component(code).ok()?.as_string()?;
    (!code.is_empty() && code.len() <= 900).then_some(code)
}

struct Story {
    /// The wrapper of the toolbar, the article and what stands under it.
    holder: Element,
    article: Element,
    /// "news" or "blog".
    kind: &'static str,
    slug: String,
    title: String,
}

pub fn attach() {
    let Ok(Some(holder)) = document().query_selector("[data-rf-tools]") else { return };
    let Some(article) = find::<Element>(&holder, ".rf-article") else { return };
    let Some((kind, slug)) = article.get_attribute("data-rf-doc").and_then(|doc| {
        let (kind, slug) = doc.split_once(':')?;
        Some((if kind == "blog" { "blog" } else { "news" }, slug.to_owned()))
    }) else {
        return;
    };
    let title = document()
        .query_selector("h1")
        .ok()
        .flatten()
        .and_then(|h| h.text_content())
        .unwrap_or_default()
        .trim()
        .to_owned();
    let src = holder.get_attribute("data-rf-tools").unwrap_or_default();
    let story = Rc::new(Story { holder, article, kind, slug, title });
    popover::attach(&story.article);
    ruler::attach(&story);
    sidenotes(&story.article);
    if src.is_empty() {
        return;
    }
    widget(&src, move |tools| {
        tools.call("open", &[story.article.clone().into()]);
        // Back to the page as it was left: another article may have been opened since. Heard before the others.
        let (again, article) = (tools.clone(), story.article.clone());
        hear(&window(), "pageshow", false, move |event| {
            if field(&event, "persisted").is_truthy() {
                again.call("open", &[article.clone().into()]);
            }
        });
        listen::attach(&story, &tools);
        highlights::attach(&story, &tools);
        arrive(&story, &tools);
        // The marks are the whole document's, and a page that is left shares it with the next.
        let gone = tools.clone();
        hear(&window(), "pagehide", false, move |_| {
            gone.call("clear", &[]);
        });
    });
}

/// Arrival at a linked passage, or one line saying it is gone (`usePassageArrival`, `PassageMissingNote`).
fn arrive(story: &Story, tools: &Tools) {
    let Some(code) = passage() else { return };
    let t = crate::i18n::use_t("passage-links");
    let label = t.s("linked-passage", "Linked passage");
    if tools.call("arrive", &[code.into(), label.into()]).is_truthy() {
        return;
    }
    let Ok(note) = document().create_element("p") else { return };
    set_attr(&note, "role", Some("status"));
    set_attr(&note, "class", Some("t-meta mb-4 border-b border-site-border pb-2 arrive"));
    note.set_text_content(Some(t.s("passage-missing", "That passage is no longer in this text.")));
    let _ = story.article.before_with_node_1(&note);
}

/// Footnotes stand in the margin where 16rem of it are free beside the column (`ArticleBody`).
fn sidenotes(article: &Element) {
    if article.query_selector(".rf-fn").ok().flatten().is_none() {
        return;
    }
    let article = article.clone();
    let check = move || {
        let own = article.get_bounding_client_rect();
        let main = article.closest("main").ok().flatten().map(|m| m.get_bounding_client_rect());
        let styled = |element: &Element, name: &str| super::motion::computed(element, None, name);
        let rem = document()
            .document_element()
            .map(|root| styled(&root, "font-size"))
            .and_then(|size| size.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(16.0);
        let room = if styled(&article, "direction") == "rtl" {
            own.left() - main.map_or(0.0, |m| m.left())
        } else {
            let edge = document().document_element().map_or(0.0, |root| f64::from(root.client_width()));
            main.map_or(edge, |m| m.right()) - own.right()
        };
        set_attr(&article, "data-sidenotes", Some(if room >= 16.0 * rem { "on" } else { "off" }));
    };
    check();
    hear(&window(), "resize", false, move |_| check());
}
