//! What a Log's page does besides its reading tools (`story/`), on the markup `pages/blog.rs` draws: the copied link,
//! the AI's summary (`ArticleTakeaways.tsx`), a member's follows (`FollowButton.tsx`, `FollowTagMenu.tsx`) and the
//! discussion (`AnnouncementDiscussion.tsx`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlTextAreaElement};

use super::dom::{self, esc, find, set_attr};
use super::menu::{self, Options};
use super::{api, lazy, listen, overlays};
use crate::address::{href, segment};
use crate::calc::compose::trim;
use crate::dates::Moment;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::menu::{Align, ROW, Side};
use crate::islands::toast;

/// A summary is written by a model on the first request.
const SUMMARY_MS: u32 = 45_000;

pub fn attach() {
    let Some(page) = find::<Element>(&document().document_element().expect("a document"), "[data-blog]") else {
        return;
    };
    let slug = page.get_attribute("data-blog").unwrap_or_default();
    copy_link(&page);
    takeaways(&page, &slug);
    follows(&page);
    discussion(&page, &slug);
}

fn copy_link(page: &Element) {
    let Some(button) = find::<Element>(page, "button[data-copy]") else { return };
    let link = button.get_attribute("data-copy").unwrap_or_default();
    let turn = Rc::new(Cell::new(0_u32));
    let shown = button.clone();
    listen(&button, "click", false, move |_| {
        let (button, link, turn) = (shown.clone(), link.clone(), turn.clone());
        let mine = turn.get() + 1;
        turn.set(mine);
        spawn_local(async move {
            // A browser that refuses says nothing, as React's button does not.
            if !super::reading::copy(&link).await {
                return;
            }
            let said = use_t("c-ui").s("copied", "Copied");
            toast::success(said);
            super::reading::copied(&button, Some(said));
            set_timeout(
                move || {
                    if turn.get() == mine {
                        super::reading::copied(&button, None);
                    }
                },
                std::time::Duration::from_secs(2),
            );
        });
    });
}

#[derive(Deserialize)]
struct Takeaways {
    takeaways: Vec<String>,
}

/// Fills the summary's place, or takes it away when there is none.
fn takeaways(page: &Element, slug: &str) {
    let Some(aside) = find::<Element>(page, "[data-takeaways]") else { return };
    let path = href("/api/ai/takeaways", &[("slug", Some(slug))]);
    spawn_local(async move {
        let said = api::raw("GET", &path, None, &[], Some(SUMMARY_MS)).await;
        let lines = said
            .ok()
            .filter(api::Raw::ok)
            .and_then(|answer| serde_json::from_value::<Takeaways>(answer.body).ok())
            .map_or_else(Vec::new, |t| t.takeaways);
        let Some(list) = find::<Element>(&aside, "[data-lines]") else { return };
        if lines.is_empty() {
            aside.remove();
            return;
        }
        let items: String = lines.iter().map(|line| ["<li>", &esc(line), "</li>"].concat()).collect();
        list.set_inner_html(&items);
        set_attr(&aside, "aria-busy", Some("false"));
    });
}

// ─── Follows ────────────────────────────────────────────────────────────

#[derive(Deserialize)]
struct Follow {
    id: String,
    kind: String,
    target: String,
}

#[derive(Deserialize)]
struct Following {
    subscriptions: Vec<Follow>,
}

struct Follows {
    /// The Logs' own button.
    logs: Element,
    tags: Option<Element>,
    held: RefCell<Vec<Follow>>,
    loading: Cell<bool>,
    busy: Cell<bool>,
    menu: RefCell<Option<(menu::Open, HtmlElement)>>,
}

const SUBSCRIPTIONS: &str = "/api/reading/subscriptions";

impl Follows {
    fn id_of(&self, kind: &str, target: &str) -> Option<String> {
        self.held.borrow().iter().find(|f| f.kind == kind && f.target == target).map(|f| f.id.clone())
    }

    fn draw(&self) {
        let t = use_t("subscriptions");
        let following = self.id_of("blog", "").is_some();
        let waiting = self.loading.get() || self.busy.get();
        let (glyph, words) = if following {
            (Icon::BellRing, t.s("following", "Following"))
        } else {
            (Icon::Bell, t.s("follow", "Follow"))
        };
        self.logs.set_inner_html(&[markup(glyph, ""), esc(words)].concat());
        set_attr(&self.logs, "aria-pressed", Some(if following { "true" } else { "false" }));
        set_attr(&self.logs, "aria-busy", Some(if waiting { "true" } else { "false" }));
        set_attr(&self.logs, "disabled", waiting.then_some(""));
        if let Some(tags) = &self.tags {
            set_attr(tags, "disabled", self.loading.get().then_some(""));
        }
    }

    fn close(&self) {
        if let Some((held, panel)) = self.menu.borrow_mut().take() {
            panel.remove();
            drop(held);
        }
        if let Some(tags) = &self.tags {
            set_attr(tags, "aria-expanded", Some("false"));
        }
    }
}

async fn read_follows(follows: &Follows) {
    // A list that did not come leaves "Follow", as React's does.
    if let Ok(said) = api::get::<Following>(SUBSCRIPTIONS).await {
        *follows.held.borrow_mut() = said.subscriptions;
    }
    follows.loading.set(false);
    follows.draw();
}

fn toggle(follows: Rc<Follows>, kind: &'static str, target: String) {
    if follows.busy.replace(true) {
        return;
    }
    follows.draw();
    spawn_local(async move {
        let answer = match follows.id_of(kind, &target) {
            Some(id) => api::raw("DELETE", &[SUBSCRIPTIONS, "/", &segment(&id)].concat(), None, &[], None).await,
            None => {
                let body = json!({ "kind": kind, "target": target }).to_string();
                let json = [("content-type", "application/json")];
                api::raw("POST", SUBSCRIPTIONS, Some(body.into()), &json, None).await
            }
        };
        match answer {
            Ok(mut said) if said.ok() => {
                let added = serde_json::from_value::<Follow>(said.body["subscription"].take()).ok();
                let mut held = follows.held.borrow_mut();
                match added {
                    Some(added) => {
                        held.retain(|f| f.id != added.id);
                        held.push(added);
                    }
                    None => held.retain(|f| !(f.kind == kind && f.target == target)),
                }
            }
            failed => {
                let t = use_t("subscriptions");
                let full = failed.is_ok_and(|said| said.body["reason"] == "limit-reached");
                toast::error(if full {
                    t.s("error-limit", "You follow the most you can. Unfollow something first.")
                } else {
                    t.s("error-follow", "Could not change that. Try again.")
                });
                // Another tab may have changed the list.
                read_follows(&follows).await;
            }
        }
        follows.busy.set(false);
        follows.draw();
    });
}

fn tag_menu(follows: &Rc<Follows>) {
    let Some(trigger) = follows.tags.clone() else { return };
    let open = trigger.get_attribute("aria-expanded").as_deref() == Some("true");
    follows.close();
    if open {
        return;
    }
    let tags: Vec<String> =
        trigger.get_attribute("data-follow-tags").and_then(|tags| serde_json::from_str(&tags).ok()).unwrap_or_default();
    let rows: String = tags
        .iter()
        .map(|tag| {
            let on = follows.id_of("blog_tag", tag).is_some();
            [
                r#"<button type="button" data-menu-item="" data-slot="menu-item" role="menuitemradio" aria-checked=""#,
                if on { "true" } else { "false" },
                r#"" data-act=""#,
                &esc(tag),
                r#"" class=""#,
                ROW,
                r#" text-site-text"><span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">#"#,
                &esc(tag),
                "</span>",
                &if on { markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent") } else { String::new() },
                "</button>",
            ]
            .concat()
        })
        .collect();
    let html = [
        r#"<div role="menu" aria-label=""#,
        &esc(use_t("subscriptions").s("tags-label", "Tags")),
        r#"" tabindex="-1" data-slot="anchored-menu" data-state="open" class="anchored-menu surface-overlay py-1.5 max-h-80 overflow-y-auto w-56" style="top:0;left:0;visibility:hidden">"#,
        &rows,
        "</div>",
    ]
    .concat();
    let Some(panel) = dom::append(&html).and_then(|p| p.dyn_into::<HtmlElement>().ok()) else { return };
    let options = Options { side: Side::Bottom, align: Align::Start, over: None, focus: true };
    let this = follows.clone();
    let held = menu::open(panel.clone(), trigger.clone(), options, Rc::new(move || this.close()));
    set_attr(&trigger, "aria-expanded", Some("true"));
    let this = follows.clone();
    listen(&panel, "click", false, move |event| {
        let Some(tag) = dom::act(&event) else { return };
        this.close();
        toggle(this.clone(), "blog_tag", tag);
    });
    follows.menu.replace(Some((held, panel)));
}

/// A member's page has the controls; a visitor's has none.
fn follows(page: &Element) {
    let Some(logs) = find::<Element>(page, "button[data-follow]") else { return };
    let follows = Rc::new(Follows {
        logs: logs.clone(),
        tags: find(page, "button[data-follow-tags]"),
        held: RefCell::default(),
        loading: Cell::new(true),
        busy: Cell::new(false),
        menu: RefCell::default(),
    });
    let this = follows.clone();
    listen(&logs, "click", false, move |_| toggle(this.clone(), "blog", String::new()));
    if let Some(tags) = &follows.tags {
        let this = follows.clone();
        listen(tags, "click", false, move |_| tag_menu(&this));
    }
    let this = follows.clone();
    listen(&window(), "pagehide", false, move |_| this.close());
    spawn_local(async move { read_follows(&follows).await });
}

// ─── The discussion ─────────────────────────────────────────────────────

/// The count and the line that says there is none.
fn counted(talk: &Element, by: i64) {
    let Some(count) = find::<Element>(talk, "[data-count]") else { return };
    let total = count.text_content().and_then(|n| n.trim().parse::<i64>().ok()).unwrap_or(0);
    count.set_text_content(Some(&(total + by).max(0).to_string()));
    if let Some(empty) = find::<Element>(talk, "[data-empty]") {
        let rows = find::<Element>(talk, "[data-comments] li").is_some();
        set_attr(&empty, "hidden", rows.then_some(""));
    }
}

fn discussion(page: &Element, slug: &str) {
    let Some(talk) = find::<Element>(page, "[data-talk]") else { return };
    let (Some(form), Some(field), Some(send), Some(list)) = (
        find::<Element>(&talk, "form"),
        find::<HtmlTextAreaElement>(&talk, "form textarea"),
        find::<Element>(&talk, "form button"),
        find::<Element>(&talk, "[data-comments]"),
    ) else {
        return;
    };
    let posting = Rc::new(Cell::new(false));
    let ready = {
        let (field, send, posting) = (field.clone(), send.clone(), posting.clone());
        Rc::new(move || {
            let off = posting.get() || trim(&field.value()).is_empty();
            set_attr(&send, "disabled", off.then_some(""));
        })
    };
    // A browser that went back may have kept the words.
    ready();
    let typed = ready.clone();
    listen(&field, "input", false, move |_| typed());
    let path = ["/api/blog/", &segment(slug), "/comments"].concat();
    let (within, rows, words, button) = (talk.clone(), list, field.clone(), send.clone());
    listen(&form, "submit", false, move |event: Event| {
        event.prevent_default();
        let text = trim(&words.value()).to_owned();
        if text.is_empty() || posting.replace(true) {
            return;
        }
        ready();
        let (within, rows, words, button) = (within.clone(), rows.clone(), words.clone(), button.clone());
        let (path, posting, ready) = (path.clone(), posting.clone(), ready.clone());
        spawn_local(async move {
            match api::send::<Value>("POST", &path, &json!({ "content": text })).await {
                Ok(said) => {
                    let now = Moment::from_ms(js_sys::Date::now() as i64);
                    let row = overlays::comment_row(&said["comment"], now, "bl-comment");
                    let _ = rows.insert_adjacent_html("beforeend", &row);
                    words.set_value("");
                    counted(&within, 1);
                }
                Err(error) => {
                    let fallback = button.get_attribute("data-failed").unwrap_or_default();
                    toast::error(error.message.unwrap_or(fallback));
                }
            }
            posting.set(false);
            ready();
        });
    });
    let within = talk.clone();
    let removing = Rc::new(Cell::new(false));
    listen(&talk, "click", false, move |event| {
        let act = dom::act(&event).unwrap_or_default();
        match act.split_once(':') {
            Some(("report", id)) => super::fetch(lazy::report("blog-comment", id.to_owned())),
            Some(("delete", id)) => {
                if removing.replace(true) {
                    return;
                }
                let row = event
                    .target()
                    .and_then(|t| t.dyn_into::<Element>().ok())
                    .and_then(|at| at.closest("li").ok().flatten());
                let path = ["/api/blog/comments/", &segment(id)].concat();
                let (within, removing, send) = (within.clone(), removing.clone(), send.clone());
                spawn_local(async move {
                    if api::act::<Value>("DELETE", &path).await.is_ok() {
                        if let Some(row) = row {
                            row.remove();
                            counted(&within, -1);
                        }
                    } else {
                        toast::error(send.get_attribute("data-kept").unwrap_or_default());
                    }
                    removing.set(false);
                });
            }
            _ => {}
        }
    });
}
