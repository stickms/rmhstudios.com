//! The controls of a wire article and of the news stories (`ShareButton.tsx`, `NewsSummary.tsx`, `NewsDiscussion.tsx`,
//! `StoryFollowToggle.tsx`, `StoriesIndex.tsx`), on the markup `pages/news_article.rs` and `news_stories.rs` draw.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlElement, HtmlImageElement, HtmlTextAreaElement};

use super::dom::{all, find, set_attr};
use super::{api, listen, member};
use crate::address::{href, segment};
use crate::i18n::use_t;
use crate::icons::Icon;
use crate::islands::toast;
use crate::ui::button;

/// The site, as a copied link names it (`SITE_URL`).
const SITE: &str = "https://rmhstudios.com";
/// A summary is written by a model on the first request.
const SUMMARY_MS: u32 = 45_000;
const COPIED: Duration = Duration::from_secs(2);

pub fn attach() {
    let path = window().location().pathname().unwrap_or_default();
    let Some(rest) = path.strip_prefix("/news/") else { return };
    let Some(page) = document().query_selector("[data-slot=\"site-main-column\"]").ok().flatten() else { return };
    let decoded = |part: &str| js_sys::decode_uri_component(part).ok().and_then(|s| s.as_string());
    match rest.split_once('/') {
        None if rest == "stories" => more_stories(&page),
        None => {
            let Some(slug) = decoded(rest) else { return };
            share(&page, &slug);
            summary(&page, &slug);
            discussion(&page, &slug);
            pictures(&page);
            if let Some(button) = find::<Element>(&page, "button[data-follow]") {
                let story = button.previous_element_sibling().and_then(|link| link.get_attribute("href"));
                if let Some(story) = story.as_deref().and_then(|to| to.strip_prefix("/news/stories/")) {
                    follow(button, format!("/api/news/stories/{story}/follow"));
                }
            }
        }
        Some(("stories", story)) => {
            if let (Some(button), Some(story)) = (find::<Element>(&page, "button[data-follow]"), decoded(story)) {
                follow(button, format!("/api/news/stories/{}/follow", segment(&story)));
            }
        }
        _ => {}
    }
}

fn done(text: &str) {
    toast::success(text);
}

fn failed(text: &str) {
    toast::error(text);
}

fn svg(icon: Icon, class: &str) -> String {
    let (name, body) = icon.data();
    let space = if class.is_empty() { "" } else { " " };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" class="{name}{space}{class}" aria-hidden="true">{body}</svg>"#
    )
}

/// A new element with its classes and, for what people or the server wrote, its text.
fn make(tag: &str, class: &str, text: &str) -> Option<Element> {
    let element = document().create_element(tag).ok()?;
    if !class.is_empty() {
        element.set_class_name(class);
    }
    if !text.is_empty() {
        element.set_text_content(Some(text));
    }
    Some(element)
}

fn add(parent: &Element, child: Option<Element>) -> Option<()> {
    parent.append_child(&*child?).ok().map(drop)
}

fn click(element: &Element, mut then: impl FnMut() + 'static) {
    listen(element, "click", false, move |_| then());
}

/// A picture that does not load leaves its empty frame, not its alternative text (`NewsPicture`).
fn pictures(page: &Element) {
    for picture in all::<HtmlImageElement>(page, "article > div > img") {
        if picture.complete() && picture.natural_width() == 0 {
            picture.remove();
        } else {
            let gone = picture.clone();
            listen(&picture, "error", false, move |_| gone.remove());
        }
    }
}

fn share(page: &Element, slug: &str) {
    let Some(button) = find::<Element>(page, "article > div > button[title]") else { return };
    let link: Rc<str> = format!("{SITE}/news/{slug}").into();
    let reset = Rc::new(Cell::new(None::<TimeoutHandle>));
    let target = button.clone();
    click(&target, move || {
        let (button, link, reset) = (button.clone(), link.clone(), reset.clone());
        spawn_local(async move {
            if !copy(&link).await {
                return;
            }
            let copied_text = use_t("c-ui").s("copied", "Copied");
            copied(&button, Some(copied_text));
            done(copied_text);
            if let Some(timer) = reset.take() {
                timer.clear();
            }
            let back = button.clone();
            reset.set(set_timeout_with_handle(move || copied(&back, None), COPIED).ok());
        });
    });
}

fn copied(button: &Element, done: Option<&str>) {
    let idle = button.get_attribute("title").unwrap_or_default();
    set_attr(button, "data-copied", done.map(|_| "true"));
    set_attr(button, "aria-label", Some(done.unwrap_or(&idle)));
    let Some(status) = find::<Element>(button, "span[role=status]") else { return };
    let icon = if done.is_some() { svg(Icon::Check, "text-site-success") } else { svg(Icon::Share2, "") };
    if let Ok(Some(old)) = button.query_selector("svg") {
        old.set_outer_html(&icon);
    }
    status.set_text_content(done);
}

async fn copy(text: &str) -> bool {
    let clipboard = window().navigator().clipboard();
    if !clipboard.is_undefined() && JsFuture::from(clipboard.write_text(text)).await.is_ok() {
        return true;
    }
    // Refused, or a browser without it: the old way still works inside the press.
    let page = document();
    let Some(body) = page.body() else { return false };
    let Ok(area) = page.create_element("textarea") else { return false };
    let area: HtmlTextAreaElement = area.unchecked_into();
    area.set_value(text);
    let _ = area.set_attribute("readonly", "");
    let _ = area.set_attribute("style", "position:fixed;opacity:0");
    if body.append_child(&area).is_err() {
        return false;
    }
    area.select();
    let done = page.unchecked_ref::<web_sys::HtmlDocument>().exec_command("copy").unwrap_or(false);
    area.remove();
    done
}

/// The spinner of a button that has one (`Button` with `loading`).
fn busy(button: &Element, on: bool) {
    set_attr(button, "disabled", on.then_some(""));
    set_attr(button, "data-loading", on.then_some(""));
    set_attr(button, "aria-busy", on.then_some("true"));
    let cells = all::<Element>(button, "[data-slot=button-content] > span");
    let [label, spinner] = cells.as_slice() else { return };
    let _ = label.class_list().toggle_with_force("opacity-0", on);
    let _ = spinner.class_list().toggle_with_force("invisible", !on);
    if let Ok(Some(turning)) = spinner.query_selector("svg") {
        let _ = turning.class_list().toggle_with_force("animate-spin", on);
    }
}

#[derive(Deserialize)]
struct Answer {
    status: String,
    summary: Option<Summary>,
    reason: Option<String>,
}

#[derive(Deserialize)]
struct Summary {
    tldr: String,
    points: Vec<String>,
}

/// Asks for the summary the page does not have yet.
fn summary(page: &Element, slug: &str) {
    let selector = "section[aria-labelledby=news-summary-heading][aria-busy=true]";
    if let Some(section) = find::<Element>(page, selector) {
        ask(section, slug.into());
    }
}

fn ask(section: Element, slug: Rc<str>) {
    spawn_local(async move {
        let body = json!({ "slug": &*slug });
        let answer = api::post_within::<Answer>("/api/news/summary", &body, SUMMARY_MS).await;
        let drawn = match answer {
            Ok(Answer { status, summary: Some(summary), .. }) if status == "ready" => ready(&summary),
            Ok(answer) => unavailable(&section, &slug, answer.reason.as_deref().unwrap_or("error")),
            Err(_) => unavailable(&section, &slug, "error"),
        };
        let _ = section.set_attribute("aria-busy", "false");
        if let (Some(old), Some(new)) = (section.last_element_child(), drawn) {
            let _ = section.replace_child(&new, &old);
        }
    });
}

fn ready(summary: &Summary) -> Option<Element> {
    let whole = make("div", "arrive", "")?;
    let list = make("ul", "t-post mt-3 list-disc space-y-1.5 ps-5 text-site-text", "")?;
    for point in &summary.points {
        add(&list, make("li", "", point))?;
    }
    add(&whole, make("p", "t-prose text-site-text", &summary.tldr))?;
    whole.append_child(&list).ok()?;
    Some(whole)
}

fn unavailable(section: &Element, slug: &Rc<str>, reason: &str) -> Option<Element> {
    let t = use_t("c-news");
    let text = match reason {
        "no-text" => t.s(
            "summary-no-text",
            "No summary for this one: the original page could not be read. The excerpt is below.",
        ),
        "ai-off" => t.s("summary-ai-off", "Summaries are switched off on this server."),
        "busy" => t.s("summary-busy", "Summaries are paused for today. Try again tomorrow."),
        _ => t.s("summary-error", "The summary could not be written right now."),
    };
    let whole = make("div", "arrive flex flex-wrap items-center gap-3", "")?;
    add(&whole, make("p", "t-body text-site-text-muted", text))?;
    if !matches!(reason, "no-text" | "ai-off" | "busy") {
        let again = make("button", button::DEFAULT_SM, "")?;
        for (name, value) in [("data-slot", "button"), ("data-variant", "default"), ("data-size", "sm")] {
            let _ = again.set_attribute(name, value);
        }
        again.set_inner_html(concat!(
            r#"<span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]">"#,
            r#"<span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]"></span>"#,
            r#"<span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit] invisible" aria-hidden="true"></span></span>"#
        ));
        let cells = all::<Element>(&again, "[data-slot=button-content] > span");
        if let [label, spinner] = cells.as_slice() {
            label.set_text_content(Some(t.s("summary-retry", "Try again")));
            spinner.set_inner_html(&svg(Icon::LoaderCircle, ""));
        }
        let (button, section, slug) = (again.clone(), section.clone(), slug.clone());
        click(&again, move || {
            busy(&button, true);
            ask(section.clone(), slug.clone());
        });
        whole.append_child(&again).ok()?;
    }
    Some(whole)
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct State {
    post_id: Option<String>,
    post_href: Option<String>,
    comment_count: usize,
    repost_count: usize,
    reposted: bool,
    closed: bool,
}

struct Discussion {
    section: Element,
    slug: String,
    state: RefCell<State>,
    busy: Cell<bool>,
}

/// The page came with counts that may be minutes old; these are the reader's own.
fn discussion(page: &Element, slug: &str) {
    let Some(section) = find::<Element>(page, "section[aria-labelledby=news-discussion-heading]") else { return };
    let this =
        Rc::new(Discussion { section, slug: slug.to_owned(), state: RefCell::default(), busy: Cell::new(false) });
    if member().is_some() {
        if let Some(comment) = find::<Element>(&this.section, "div > button:first-child") {
            let this = this.clone();
            click(&comment, move || press(this.clone(), false));
        }
        if let Some(repost) = find::<Element>(&this.section, "button[aria-pressed]") {
            let this = this.clone();
            click(&repost, move || press(this.clone(), true));
        }
    }
    spawn_local(async move {
        let path = href("/api/news/discussion", &[("slug", Some(&this.slug))]);
        if let Ok(state) = api::get::<State>(&path).await {
            *this.state.borrow_mut() = state;
            draw(&this);
        }
    });
}

async fn open(this: &Discussion) -> Result<State, api::ApiError> {
    let known = this.state.borrow().clone();
    if known.post_id.is_some() {
        return Ok(known);
    }
    let opened: State = api::send("POST", "/api/news/discussion", &json!({ "slug": this.slug })).await?;
    *this.state.borrow_mut() = opened.clone();
    Ok(opened)
}

#[derive(Deserialize)]
struct Reposted {
    reposted: bool,
}

fn press(this: Rc<Discussion>, repost: bool) {
    if this.busy.replace(true) {
        return;
    }
    let buttons = all::<Element>(&this.section, "button");
    let pressed = if repost { "button[aria-pressed]" } else { "div > button:first-child" };
    if let Some(button) = find::<Element>(&this.section, pressed) {
        busy(&button, true);
    }
    for button in &buttons {
        let _ = button.set_attribute("disabled", "");
    }
    spawn_local(async move {
        let t = use_t("c-news");
        if repost {
            match send_repost(&this).await {
                Ok(Some(reposted)) => done(if reposted {
                    t.s("reposted", "Reposted to your followers")
                } else {
                    t.s("repost-undone", "Repost removed")
                }),
                Ok(None) => {}
                Err(_) => failed(t.s("repost-failed", "The repost did not go through. Try again.")),
            }
        } else {
            match open(&this).await {
                Ok(State { post_href: Some(to), .. }) => {
                    let _ = window().location().assign(&to);
                }
                Ok(_) => {}
                Err(_) => failed(t.s("discussion-open-failed", "The discussion could not be opened. Try again.")),
            }
        }
        for button in &buttons {
            busy(button, false);
        }
        this.busy.set(false);
        draw(&this);
    });
}

async fn send_repost(this: &Discussion) -> Result<Option<bool>, api::ApiError> {
    let Some(post) = open(this).await?.post_id else { return Ok(None) };
    let path = format!("/api/rmharks/{}/repost", segment(&post));
    let answer: Reposted = api::act("POST", &path).await?;
    let mut state = this.state.borrow_mut();
    if answer.reposted != state.reposted {
        state.repost_count =
            if answer.reposted { state.repost_count + 1 } else { state.repost_count.saturating_sub(1) };
    }
    state.reposted = answer.reposted;
    Ok(Some(answer.reposted))
}

fn draw(this: &Discussion) {
    let t = use_t("c-news");
    let state = this.state.borrow();
    let section = &this.section;
    if let Some(counts) = find::<Element>(section, ".t-meta") {
        let comments = t.count("discussion-comments", "{{count}} comment", "{{count}} comments", state.comment_count);
        let reposts = t.count("discussion-reposts", "{{count}} repost", "{{count}} reposts", state.repost_count);
        counts.set_text_content(Some(&format!("{comments} · {reposts}")));
    }
    let Some(body) = section.last_element_child() else { return };
    if state.closed {
        let text = t.s("discussion-closed", "Comments are closed for this story.");
        if let Some(closed) = make("p", "t-body text-site-text-muted", text) {
            let _ = section.replace_child(&closed, &body);
        }
        return;
    }
    // Once the story has its post, "Comment" is a link to it.
    if let (Some(to), Some(button)) = (&state.post_href, find::<Element>(&body, "button:not([aria-pressed])"))
        && let Some(link) = make("a", &button.class_name(), "")
    {
        for (name, value) in [("data-slot", "button"), ("data-variant", "default"), ("data-size", "default")] {
            let _ = link.set_attribute(name, value);
        }
        let _ = link.set_attribute("href", to);
        if let Some(label) = find::<Element>(&button, "[data-slot=button-content] > span") {
            link.set_inner_html(&label.inner_html());
        }
        let _ = body.replace_child(&link, &button);
    }
    if let Some(repost) = find::<Element>(&body, "button[aria-pressed]") {
        let _ = repost.set_attribute("aria-pressed", if state.reposted { "true" } else { "false" });
        if let Some(label) = find::<Element>(&repost, "[data-slot=button-content] > span") {
            let word = if state.reposted { t.s("reposted-label", "Reposted") } else { t.s("repost", "Repost") };
            label.set_inner_html(&svg(Icon::Repeat2, "size-4"));
            let _ = label.append_with_str_1(word);
        }
    }
    let read = find::<Element>(&body, "a.ms-auto");
    match (&state.post_href, read) {
        (Some(to), None) if state.comment_count > 0 => {
            let text = t.s("read-comments", "Read the comments");
            if let Some(link) = make("a", "t-body ms-auto text-site-text-muted underline", text) {
                let _ = link.set_attribute("href", to);
                let _ = body.append_child(&link);
            }
        }
        (_, Some(link)) if state.comment_count == 0 => link.remove(),
        _ => {}
    }
}

#[derive(Deserialize)]
struct Following {
    following: bool,
}

/// The member's follow of a story: drawn disabled, then as they have it.
fn follow(button: Element, path: String) {
    let following = Rc::new(Cell::new(false));
    let path: Rc<str> = path.into();
    {
        let (button, path, following) = (button.clone(), path.clone(), following.clone());
        spawn_local(async move {
            match api::get::<Following>(&path).await {
                Ok(state) => {
                    following.set(state.following);
                    followed(&button, state.following);
                }
                Err(_) => button.remove(),
            }
        });
    }
    let target = button.clone();
    click(&target, move || {
        let (button, path, following) = (button.clone(), path.clone(), following.clone());
        let _ = button.set_attribute("disabled", "");
        let _ = button.set_attribute("aria-busy", "true");
        spawn_local(async move {
            let method = if following.get() { "DELETE" } else { "PUT" };
            match api::act::<Following>(method, &path).await {
                Ok(state) => following.set(state.following),
                Err(error) if error.status == 409 => {
                    let t = use_t("errors");
                    let text = t.with(
                        "newsStoryFollowLimit",
                        "You can follow up to {{max}} stories. Unfollow one first",
                        &[("max", &200)],
                    );
                    failed(&text);
                }
                Err(error) => {
                    let text = use_t("news-stories").s("error-toggle", "Could not update your follow. Try again.");
                    failed(error.message.as_deref().unwrap_or(text));
                }
            }
            followed(&button, following.get());
        });
    });
}

fn followed(button: &Element, following: bool) {
    let t = use_t("news-stories");
    let (icon, word) =
        if following { (Icon::BellRing, t.s("following", "Following")) } else { (Icon::Bell, t.s("follow", "Follow")) };
    let _ = button.set_attribute("aria-pressed", if following { "true" } else { "false" });
    let _ = button.set_attribute("aria-label", t.s("follow-label", "Follow this story"));
    let _ = button.set_attribute("aria-busy", "false");
    let _ = button.remove_attribute("disabled");
    button.set_inner_html(&svg(icon, ""));
    let _ = button.append_with_str_1(word);
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Page {
    stories: Vec<Row>,
    next_cursor: Option<String>,
}

#[derive(Deserialize)]
struct Row {
    slug: String,
    title: String,
    summary: String,
    count: usize,
    latest: String,
}

/// "More stories" appends the next thirty.
fn more_stories(page: &Element) {
    let Some(button) = find::<HtmlElement>(page, "button[data-cursor]") else { return };
    let Some(list) = find::<Element>(page, "ul[aria-label]") else { return };
    let target = button.clone();
    click(&target, move || {
        let (button, list) = (button.clone(), list.clone());
        let Some(cursor) = button.get_attribute("data-cursor") else { return };
        let _ = button.set_attribute("disabled", "");
        let _ = button.set_attribute("aria-busy", "true");
        let Some(wrap) = button.parent_element() else { return };
        if let Some(old) = wrap.previous_element_sibling().filter(|e| e.has_attribute("role")) {
            old.remove();
        }
        spawn_local(async move {
            match api::get::<Page>(&href("/api/news/stories", &[("cursor", Some(&cursor))])).await {
                Ok(page) => {
                    for story in &page.stories {
                        if let Some(row) = story_row(story) {
                            let _ = list.append_child(&row);
                        }
                    }
                    match page.next_cursor {
                        Some(next) => {
                            let _ = button.set_attribute("data-cursor", &next);
                        }
                        None => wrap.remove(),
                    }
                }
                Err(_) => {
                    let text = use_t("news-stories").s("error-more", "Could not load more stories. Try again.");
                    let class = "t-body border-b border-site-border py-3 text-site-danger";
                    if let Some(failed) = make("p", class, text) {
                        let _ = failed.set_attribute("role", "alert");
                        let _ = wrap.before_with_node_1(&failed);
                    }
                }
            }
            let _ = button.remove_attribute("disabled");
            let _ = button.set_attribute("aria-busy", "false");
        });
    });
}

fn story_row(story: &Row) -> Option<Element> {
    let row = make("li", "border-b border-site-border last:border-b-0 arrive", "")?;
    let link = make("a", "group block space-y-1 py-4", "")?;
    link.set_attribute("href", &format!("/news/stories/{}", segment(&story.slug))).ok()?;
    let title = make("h2", "t-heading text-site-text group-hover:underline", &story.title)?;
    title.set_attribute("dir", "auto").ok()?;
    link.append_child(&title).ok()?;
    if !story.summary.is_empty() {
        let summary = make("p", "t-body line-clamp-2 text-site-text-muted", &story.summary)?;
        summary.set_attribute("dir", "auto").ok()?;
        link.append_child(&summary).ok()?;
    }
    let count = use_t("news-stories").count("story-count", "{{count}} article", "{{count}} articles", story.count);
    let meta = make("p", "t-meta", &format!("{count} · "))?;
    let latest = make("time", "", &story.latest)?;
    latest.set_attribute("datetime", &story.latest).ok()?;
    meta.append_child(&latest).ok()?;
    link.append_child(&meta).ok()?;
    row.append_child(&link).ok()?;
    Some(row)
}
