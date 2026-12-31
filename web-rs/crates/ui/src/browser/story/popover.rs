//! The small panel of a footnote and of a glossary term (`InlinePopover.tsx`, `ArticleNotes.tsx`): opened by a press,
//! closed by Escape (focus returns), a press outside, a scroll or a resize. One at a time.

use std::cell::RefCell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, Node};

use super::super::dom::{self, Listener, capture, esc, on, passive, set_attr, set_style};
use super::super::listen as hear;
use crate::i18n::use_t;

const WIDTH: f64 = 352.0;

struct Panel {
    panel: Element,
    trigger: Element,
    _listeners: Vec<Listener>,
}

thread_local!(static OPEN: RefCell<Option<Panel>> = const { RefCell::new(None) });

fn close(focus: bool) {
    let Some(open) = OPEN.with(|open| open.borrow_mut().take()) else { return };
    open.panel.remove();
    set_attr(&open.trigger, "aria-expanded", Some("false"));
    set_attr(&open.trigger, "aria-controls", None);
    if focus {
        dom::focus(&open.trigger);
    }
}

pub fn attach(article: &Element) {
    let holder = article.clone();
    hear(article, "click", false, move |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Ok(Some(trigger)) = target.closest("a.rf-fn__ref, button.rf-term") else { return };
        event.prevent_default();
        // With margin sidenotes showing, a note is already on screen.
        if trigger.tag_name() == "A" && holder.get_attribute("data-sidenotes").as_deref() == Some("on") {
            return;
        }
        toggle(&holder, trigger);
    });
    hear(&window(), "pagehide", false, |_| close(false));
}

/// The label and the html of what `trigger` opens.
fn said(article: &Element, trigger: &Element) -> Option<(String, String)> {
    let attr = |name: &str| trigger.get_attribute(name).unwrap_or_default();
    if trigger.tag_name() == "A" {
        let index = attr("href").strip_prefix("#rf-fnl-")?.to_owned();
        let note: Element = dom::find(article, &["[id=\"rf-fnl-", &index, "\"]"].concat())?;
        let copy: Element = note.clone_node_with_deep(true).ok()?.unchecked_into();
        // The way back to the text belongs to the list.
        if let Some(back) = copy.last_element_child() {
            back.remove();
        }
        return Some((attr("aria-label"), copy.inner_html()));
    }
    let link = attr("data-link");
    let more = (!link.is_empty()).then(|| {
        let outside = if link.starts_with("http") { r#" target="_blank" rel="noopener noreferrer""# } else { "" };
        let words = use_t("f-reading").s("glossary-learn-more", "Learn more");
        [r#"<p class="mt-2"><a href=""#, &esc(&link), "\"", outside, ">", &esc(words), "</a></p>"].concat()
    });
    let html = [
        r#"<p class="rf-pop__title">"#,
        &esc(&attr("data-name")),
        "</p><p>",
        &esc(&attr("data-definition")),
        "</p>",
        &more.unwrap_or_default(),
    ]
    .concat();
    Some((attr("data-label"), html))
}

fn toggle(article: &Element, trigger: Element) {
    let open = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    close(false);
    if open {
        return;
    }
    let Some((label, html)) = said(article, &trigger) else { return };
    let panel = [
        r#"<div id="rf-pop" role="dialog" aria-label=""#,
        &esc(&label),
        r#"" class="rf-pop surface-overlay">"#,
        &html,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&panel) else { return };
    let at = trigger.get_bounding_client_rect();
    let wide = document().document_element().map_or(0.0, |root| f64::from(root.client_width()));
    let high = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or(0.0);
    let width = WIDTH.min(wide - 24.0);
    let px = |value: f64| [dom::number(value), "px".to_owned()].concat();
    set_style(&panel, "left", Some(&px(at.left().min(wide - width - 12.0).max(12.0))));
    if at.bottom() + 180.0 > high && at.top() > 200.0 {
        set_style(&panel, "bottom", Some(&px(high - at.top() + 6.0)));
    } else {
        set_style(&panel, "top", Some(&px(at.bottom() + 6.0)));
    }
    set_attr(&trigger, "aria-expanded", Some("true"));
    set_attr(&trigger, "aria-controls", Some("rf-pop"));
    let (inside, anchor) = (panel.clone(), trigger.clone());
    let listeners = vec![
        on(&document(), "keydown", |event| {
            if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
                close(true);
            }
        }),
        on(&document(), "pointerdown", move |event| {
            let target = event.target().and_then(|t| t.dyn_into::<Node>().ok());
            if !inside.contains(target.as_ref()) && !anchor.contains(target.as_ref()) {
                close(false);
            }
        }),
        passive(&window(), "resize", |_| close(false)),
        capture(&window(), "scroll", |_| close(false)),
    ];
    OPEN.with(|open| *open.borrow_mut() = Some(Panel { panel, trigger, _listeners: listeners }));
}
