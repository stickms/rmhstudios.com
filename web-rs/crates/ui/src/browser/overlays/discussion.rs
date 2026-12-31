//! The discussion beside the sitewide announcement, and the posts about it under its article
//! (`components/announcements/{AnnouncementDiscussion,AnnouncementRelatedPosts}.tsx`).

use std::cell::RefCell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use web_sys::{Element, HtmlTextAreaElement};

use crate::browser::dom::{self, esc};
use crate::browser::{api, lazy, localized};
use crate::calc::compose::trim;
use crate::dates::{Moment, ago};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::Dialog;
use crate::islands::toast;
use crate::ui::button;
use crate::ui::history::tab_class;

/// The dialog's width with a second pane and without one.
pub const WIDE: &str = "lg:max-w-6xl lg:grid-cols-[minmax(0,1fr)_23.75rem]";
pub const NARROW: &str = "lg:max-w-3xl lg:grid-cols-1";

#[derive(Default)]
struct Thread {
    comments: Vec<Value>,
}

type Held = Rc<RefCell<Thread>>;

fn word(key: &str, english: &'static str) -> &'static str {
    use_t("feed").s(key, english)
}

fn tab(id: &str, label: &str, on: bool) -> String {
    [
        r#"<button type="button" role="tab" data-act="tab:"#,
        id,
        r#"" aria-selected=""#,
        if on { "true" } else { "false" },
        r#"" tabindex=""#,
        if on { "0" } else { "-1" },
        r#"" data-tab-active=""#,
        if on { "true" } else { "false" },
        r#"" class=""#,
        &tab_class(on),
        r#""><span class="liquid-tabs__label relative z-1">"#,
        &esc(label),
        "</span>",
        // Only the discussion's says how much there is.
        if id == "discussion" {
            r#"<span data-count class="relative z-1 text-xs tabular-nums" hidden></span>"#
        } else {
            ""
        },
        "</button>",
    ]
    .concat()
}

/// The two tabs that stand in the top row below `lg`.
pub fn tabs() -> String {
    [
        r#"<div role="tablist" aria-label=""#,
        &esc(word("sitewide-announcement-sections", "Announcement sections")),
        r#"" data-slot="liquid-tabs" data-tab-size="default" data-tab-fit="content" data-tab-appearance="rule" data-fade-start="false" data-fade-end="false" class="relative w-full min-w-0" style="--tab-i:0;--tab-n:2"><span aria-hidden="true" data-tab-indicator=""><span data-tab-indicator-slice="start"></span><span data-tab-indicator-slice="mid"></span><span data-tab-indicator-slice="end"></span></span>"#,
        &tab("article", word("sitewide-announcement-article-tab", "Article"), true),
        &tab("discussion", word("discussion-heading", "Discussion"), false),
        "</div>",
    ]
    .concat()
}

/// The second pane, its list still to come.
pub fn pane(slug: &str, close: &str) -> String {
    let title = esc(word("discussion-heading", "Discussion"));
    let slug = esc(slug);
    let foot = if crate::browser::member().is_some() {
        let ask = esc(word("discussion-composer-placeholder", "Add a comment"));
        let post = esc(word("discussion-post", "Post"));
        [
            r#"<form class="flex items-end gap-2"><textarea data-slot="textarea" maxlength="2000" rows="1" aria-label=""#,
            &esc(word("discussion-composer-label", "Add a comment")),
            r#"" placeholder=""#,
            &ask,
            r#"" class="textarea-autosize flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base sm:text-sm leading-relaxed text-site-text placeholder:text-site-text-muted max-h-40 min-h-11 min-w-0 flex-1"></textarea><button type="submit" data-slot="button" data-variant="primary" data-size="icon" aria-label=""#,
            &post,
            r#"" title=""#,
            &post,
            r#"" disabled class=""#,
            button::PRIMARY_ICON_SM,
            r#" size-11 pointer-coarse:size-11 rounded-[var(--site-radius-pill)]">"#,
            &markup(Icon::ArrowUp, ""),
            "</button></form>",
        ]
        .concat()
    } else {
        [
            r#"<div class="flex min-h-11 items-center"><a href=""#,
            &esc(&localized(&["/login?callbackURL=%2Fblog%2F", &slug].concat())),
            r#"" class="t-body font-medium text-site-text underline underline-offset-4">"#,
            &esc(word("discussion-sign-in", "Sign in to join the discussion")),
            "</a></div>",
        ]
        .concat()
    };
    [
        r#"<aside data-part="discussion" aria-label=""#,
        &title,
        r#"" class="flex min-h-0 min-w-0 flex-1 flex-col lg:border-s lg:border-site-border lg:bg-site-bg max-lg:hidden"><div class="hidden h-16 shrink-0 items-center gap-2 border-b border-site-border ps-5 pe-3 lg:flex">"#,
        &markup(Icon::MessageCircle, "size-4 text-site-text-muted"),
        r#"<p class="t-heading">"#,
        &title,
        r#"</p><span data-count class="t-meta" hidden></span><span class="ms-auto inline-flex">"#,
        close,
        r#"</span></div><section aria-labelledby="discussion-"#,
        &slug,
        r#"" class="flex min-h-0 flex-1 flex-col"><h2 id="discussion-"#,
        &slug,
        r#"" class="sr-only">"#,
        &title,
        r#"<span data-count class="t-meta ms-2" hidden></span></h2><div data-part="comments" class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5"><div class="flex justify-center py-6"><span role="status" aria-label=""#,
        &esc(word("discussion-loading", "Loading discussion")),
        r#"">"#,
        &markup(Icon::LoaderCircle, "size-5 animate-spin"),
        r#"</span></div></div><div class="shrink-0 border-t border-site-border px-5 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:pb-4">"#,
        &foot,
        "</div></section></aside>",
    ]
    .concat()
}

/// One comment's row under `class`, for the dialog and for a comment just posted on a Log's page.
pub fn row(comment: &Value, now: Moment, class: &str) -> String {
    let user = &comment["user"];
    let name = user["name"].as_str().or_else(|| user["username"].as_str()).unwrap_or_default();
    let id = esc(comment["id"].as_str().unwrap_or_default());
    let at = comment["createdAt"].as_str().and_then(Moment::read);
    let mut acts = String::new();
    let me = crate::browser::member();
    if me.is_some() && me.as_deref() != user["id"].as_str() {
        let label = esc(use_t("member-text-reports").s("report-blog-comment", "Report comment"));
        acts.extend([
            r#"<button type="button" data-act="report:"#,
            &id,
            r#"" aria-label=""#,
            &label,
            r#"" title=""#,
            &label,
            r#"" class=""#,
            button::GHOST_ICON_SM,
            r#"">"#,
            &markup(Icon::Flag, ""),
            "</button>",
        ]);
    }
    if comment["canDelete"] == true {
        let label = esc(word("discussion-delete", "Delete comment"));
        acts.extend([
            r#"<button type="button" data-act="delete:"#,
            &id,
            r#"" aria-label=""#,
            &label,
            r#"" title=""#,
            &label,
            r#"" class=""#,
            button::GHOST_ICON_SM,
            r#"">"#,
            &markup(Icon::Trash2, ""),
            "</button>",
        ]);
    }
    [
        r#"<li class=""#,
        class,
        "\">",
        &crate::avatar::html(user["image"].as_str(), name, 32, ""),
        r#"<div class="min-w-0 flex-1"><div class="flex items-center gap-2"><span class="t-label truncate text-site-text">"#,
        &esc(name),
        r#"</span><time class="t-meta" datetime=""#,
        &esc(comment["createdAt"].as_str().unwrap_or_default()),
        "\">",
        &esc(&at.map(|at| ago(at, now)).unwrap_or_default()),
        r#"</time><span class="ms-auto -my-2 flex shrink-0">"#,
        &acts,
        r#"</span></div><p dir="auto" class="t-post mt-1 break-words whitespace-pre-wrap">"#,
        &esc(comment["content"].as_str().unwrap_or_default()),
        "</p></div></li>",
    ]
    .concat()
}

fn draw(content: &Element, thread: &Thread) {
    let n = thread.comments.len().to_string();
    for count in dom::all::<Element>(content, "[data-count]") {
        count.set_text_content(Some(&n));
        dom::set_attr(&count, "hidden", None);
    }
    let Some(list) = dom::find::<Element>(content, "[data-part=comments]") else { return };
    let now = Moment::from_ms(js_sys::Date::now() as i64);
    list.set_inner_html(&if thread.comments.is_empty() {
        [
            r#"<p class="t-body py-4 text-site-text-muted arrive">"#,
            &esc(word("discussion-empty", "No comments yet.")),
            "</p>",
        ]
        .concat()
    } else {
        let class = "flex gap-3 border-b border-site-border py-4 last:border-b-0";
        let rows: String = thread.comments.iter().map(|c| row(c, now, class)).collect();
        [r#"<ul class="arrive">"#, &rows, "</ul>"].concat()
    });
}

/// No discussion to be had: the article takes the dialog to itself.
pub fn without(content: &Element) {
    let Some(pane) = dom::find::<Element>(content, "[data-part=discussion]") else { return };
    pane.remove();
    if let Some(tabs) = dom::find::<Element>(content, "[role=tablist]") {
        tabs.remove();
    }
    choose(content, "article");
    for only in dom::all::<Element>(content, "[data-alone]") {
        let _ = only.class_list().remove_1("hidden");
    }
    let class = content.get_attribute("class").unwrap_or_default().replace(WIDE, NARROW);
    content.set_class_name(&class);
    if let Some(article) = dom::find::<Element>(content, "[data-part=article]") {
        let _ = article.class_list().add_2("border-t", "border-site-border");
        let _ = article.class_list().add_1("lg:border-t-0");
    }
}

fn choose(content: &Element, chosen: &str) {
    for part in ["article", "discussion"] {
        if let Some(pane) = dom::find::<Element>(content, &["[data-part=", part, "]"].concat()) {
            let _ = pane.class_list().toggle_with_force("max-lg:hidden", part != chosen);
        }
        let Some(tab) = dom::find::<Element>(content, &["[data-act=\"tab:", part, "\"]"].concat()) else { continue };
        let on = part == chosen;
        tab.set_class_name(&tab_class(on));
        let state = if on { "true" } else { "false" };
        dom::set_attr(&tab, "aria-selected", Some(state));
        dom::set_attr(&tab, "data-tab-active", Some(state));
        dom::set_attr(&tab, "tabindex", Some(if on { "0" } else { "-1" }));
        if let Some(strip) = tab.parent_element() {
            let _ = strip.set_attribute(
                "style",
                if chosen == "article" { "--tab-i:0;--tab-n:2" } else { "--tab-i:1;--tab-n:2" },
            );
        }
    }
}

/// Fetches the comments and makes the pane work.
pub fn attach(dialog: &Dialog, slug: &str) {
    let held: Held = Rc::new(RefCell::new(Thread::default()));
    let path = ["/api/blog/", &String::from(js_sys::encode_uri_component(slug)), "/comments"].concat();
    let (thread, content, at) = (held.clone(), dialog.content().clone(), path.clone());
    leptos::task::spawn_local(async move {
        match api::get::<Value>(&at).await {
            Ok(mut answer) => {
                thread.borrow_mut().comments =
                    answer["comments"].as_array_mut().map(std::mem::take).unwrap_or_default();
                draw(&content, &thread.borrow());
            }
            Err(_) => without(&content),
        }
    });

    let field = |content: &Element| dom::find::<HtmlTextAreaElement>(content, "form textarea");
    let ready = move |content: &Element| {
        let empty = field(content).is_none_or(|f| trim(&f.value()).is_empty());
        if let Some(send) = dom::find::<Element>(content, "form button") {
            let busy = send.has_attribute("data-busy");
            dom::set_attr(&send, "disabled", (empty || busy).then_some(""));
        }
    };
    dialog.on("input", move |content, _| ready(content));

    let thread = held.clone();
    dialog.on("submit", move |content, event| {
        event.prevent_default();
        let Some(send) = dom::find::<Element>(content, "form button") else { return };
        let Some(text) = field(content).map(|f| trim(&f.value()).to_owned()) else { return };
        if text.is_empty() || send.has_attribute("data-busy") {
            return;
        }
        let _ = send.set_attribute("data-busy", "");
        ready(content);
        let (thread, content, path) = (thread.clone(), content.clone(), path.clone());
        leptos::task::spawn_local(async move {
            let answer = api::send::<Value>("POST", &path, &json!({ "content": text })).await;
            let _ = send.remove_attribute("data-busy");
            match answer {
                Ok(mut said) => {
                    thread.borrow_mut().comments.push(said["comment"].take());
                    if let Some(field) = field(&content) {
                        field.set_value("");
                    }
                    draw(&content, &thread.borrow());
                }
                Err(error) => {
                    let fallback = word("discussion-post-error", "Your comment could not be posted.");
                    toast::error(error.message.unwrap_or_else(|| fallback.to_owned()));
                }
            }
            ready(&content);
        });
    });

    let thread = held;
    dialog.on("click", move |content, event| {
        let act = dom::act(&event).unwrap_or_default();
        match act.split_once(':') {
            Some(("tab", chosen)) => choose(content, chosen),
            Some(("report", id)) => {
                let id = id.to_owned();
                crate::browser::fetch(lazy::report("blog-comment", id));
            }
            Some(("delete", id)) => {
                let (thread, content, id) = (thread.clone(), content.clone(), id.to_owned());
                leptos::task::spawn_local(async move {
                    let path = ["/api/blog/comments/", &String::from(js_sys::encode_uri_component(&id))].concat();
                    if api::act::<Value>("DELETE", &path).await.is_ok() {
                        thread.borrow_mut().comments.retain(|c| c["id"] != id.as_str());
                        draw(&content, &thread.borrow());
                    } else {
                        toast::error(word("discussion-delete-error", "The comment could not be deleted."));
                    }
                });
            }
            _ => {}
        }
    });
    related(dialog.content().clone(), String::from(js_sys::encode_uri_component(slug)));
}

/// The posts about it, drawn by the server as the feed's cards are.
fn related(content: Element, slug: String) {
    leptos::task::spawn_local(async move {
        let Ok(html) = api::part(&["/api/rs/announcement-related/", &slug].concat()).await else { return };
        let Some(holder) = dom::find::<Element>(&content, "[data-part=related]") else { return };
        // Cards work from the page's own listeners, which are set once.
        let working = document().query_selector(crate::browser::post::CARD).ok().flatten().is_some();
        holder.set_inner_html(&html);
        if !working && holder.query_selector(crate::browser::post::CARD).ok().flatten().is_some() {
            crate::browser::fetch(lazy::posts());
        }
    });
}
