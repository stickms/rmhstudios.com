//! What a post's take meter, series chip and countdown do (`components/feed/TakeMeter.tsx`,
//! `components/posts-plus/PostPlusBadges.tsx`). Each asks for its own only when it is nearly seen.

use std::cell::Cell;
use std::time::Duration;

use leptos::prelude::*;
use leptos::task::spawn_local;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{
    Element, HtmlTextAreaElement, IntersectionObserver, IntersectionObserverEntry, IntersectionObserverInit,
};

use super::dom::{all, esc, find, set_attr};
use super::post::prompt_sign_in;
use super::{api, listen, member};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::toast;

pub fn attach() {
    // What a cover held back arrives with the press that lifts it, which the posts' own listener saw first.
    listen(&document(), "click", false, |event| {
        let Some(target) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(button)) = target.closest("[data-kind=take] [data-vote]") {
            vote(&button);
        } else if let Ok(Some(button)) = target.closest("[data-kind=notes] [data-note]") {
            rate(&button);
        }
        watch();
    });
    listen(&document(), "input", false, |event| {
        let Some(draft) = event.target().and_then(|t| t.dyn_into::<HtmlTextAreaElement>().ok()) else { return };
        if let Ok(Some(notes)) = draft.closest("[data-kind=notes]") {
            ready(&notes);
        }
    });
    listen(&document(), "submit", false, |event| {
        let Some(form) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if let Ok(Some(notes)) = form.closest("[data-kind=notes]") {
            event.prevent_default();
            propose(notes);
        }
    });
    watch();
}

/// Starts each one not yet watched when it nears the screen.
pub fn watch() {
    let Some(page) = document().document_element() else { return };
    let found = all::<Element>(&page, "[data-kind]:not([data-watched])");
    if found.is_empty() {
        return;
    }
    let seen = Closure::<dyn FnMut(js_sys::Array, IntersectionObserver)>::new(
        |entries: js_sys::Array, observer: IntersectionObserver| {
            for entry in entries.iter() {
                let entry: IntersectionObserverEntry = entry.unchecked_into();
                if entry.is_intersecting() {
                    observer.unobserve(&entry.target());
                    start(entry.target());
                }
            }
        },
    );
    let options = IntersectionObserverInit::new();
    options.set_root_margin(super::ahead::ROW);
    let Ok(observer) = IntersectionObserver::new_with_options(seen.into_js_value().unchecked_ref(), &options) else {
        return;
    };
    for one in found {
        set_attr(&one, "data-watched", Some(""));
        match one.get_attribute("data-kind").as_deref() {
            Some("expiry") => expiry(one),
            _ => observer.observe(&one),
        }
    }
}

fn post_of(element: &Element) -> Option<String> {
    element.closest("article[data-post]").ok().flatten()?.get_attribute("data-post")
}

fn start(element: Element) {
    let Some(id) = post_of(&element) else { return };
    match element.get_attribute("data-kind").as_deref() {
        Some("take") => spawn_local(async move {
            let url = ["/api/rmharks/", &id, "/take"].concat();
            if let Ok(state) = api::get::<Take>(&url).await {
                draw_take(&element, &state);
            }
        }),
        Some("series") => series(element, id),
        Some("notes") => spawn_local(async move { draw_notes(&element, &id).await }),
        _ => {}
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Take {
    counts: Option<Counts>,
    #[serde(default)]
    my_vote: Option<String>,
    #[serde(default)]
    is_author: bool,
}

#[derive(Deserialize)]
struct Counts {
    agree: u64,
    disagree: u64,
}

#[derive(Serialize)]
struct Vote<'a> {
    vote: &'a str,
}

fn vote(button: &Element) {
    let Some(meter) = button.closest("[data-kind=take]").ok().flatten() else { return };
    let (Some(id), Some(vote)) = (post_of(&meter), button.get_attribute("data-vote")) else { return };
    let t = use_t("f-feed-plus");
    if member().is_none() {
        prompt_sign_in(t.s("take-sign-in", "Sign in to vote on takes."));
        return;
    }
    let buttons = all::<Element>(&meter, "[data-vote]");
    buttons.iter().for_each(|b| set_attr(b, "disabled", Some("")));
    spawn_local(async move {
        let url = ["/api/rmharks/", &id, "/take"].concat();
        match api::send::<Take>("POST", &url, &Vote { vote: &vote }).await {
            Ok(state) => draw_take(&meter, &state),
            Err(error) => {
                let failed = t.s("take-vote-failed", "Could not record your vote");
                toast::error(error.message.as_deref().unwrap_or(failed));
                buttons.iter().for_each(|b| set_attr(b, "disabled", None));
            }
        }
    });
}

/// The split in place of the buttons, once the reader may see it.
fn draw_take(meter: &Element, state: &Take) {
    let (Some(counts), Some(body)) = (&state.counts, meter.last_element_child()) else { return };
    let t = use_t("f-feed-plus");
    let total = counts.agree + counts.disagree;
    let (agree, disagree) = match total {
        0 => (0, 0),
        _ => {
            let agree = (counts.agree * 200 + total) / (total * 2);
            (agree, 100 - agree)
        }
    };
    let (yes, no) = (agree.to_string(), disagree.to_string());
    let split =
        t.with("take-split-aria", "{{agree}}% agree, {{disagree}}% disagree", &[("agree", &yes), ("disagree", &no)]);
    let agreed = t.with("take-agree-pct", "Agree {{pct}}%", &[("pct", &yes)]);
    let against = t.with("take-disagree-pct", "Disagree {{pct}}%", &[("pct", &no)]);
    let votes = t.count("take-total", "{{count}} vote", "{{count}} votes", total as usize);
    let note = if state.is_author {
        t.s("take-author-note", "You always see the split. Members see it after they vote.")
    } else if state.my_vote.as_deref() == Some("agree") {
        t.s("take-you-agreed", "You agreed with this take.")
    } else {
        t.s("take-you-disagreed", "You disagreed with this take.")
    };
    body.set_class_name("arrive");
    body.set_inner_html(
        &[
            r#"<div class="flex h-2.5 w-full overflow-hidden rounded-full bg-site-surface-active" role="img" aria-label=""#,
            &esc(&split),
            r#""><div class="h-full bg-site-success" style="width:"#,
            &yes,
            r#"%"></div><div class="h-full bg-site-danger" style="width:"#,
            &no,
            r#"%"></div></div><div class="mt-2 flex items-center justify-between text-xs"><span class="font-semibold text-site-success">"#,
            &esc(&agreed),
            r#"</span><span class="text-site-text-muted">"#,
            &esc(&votes),
            r#"</span><span class="font-semibold text-site-danger">"#,
            &esc(&against),
            r#"</span></div><p class="mt-2 text-xs text-site-text-muted">"#,
            &esc(note),
            "</p>",
        ]
        .concat(),
    );
}

#[derive(Deserialize)]
struct Nav {
    series: Series,
    position: u64,
    prev: Option<Part>,
    next: Option<Part>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Series {
    id: String,
    title: String,
    total: u64,
    author_id: String,
}

#[derive(Deserialize)]
struct Part {
    id: String,
    handle: Option<String>,
}

fn series(slot: Element, id: String) {
    spawn_local(async move {
        let url = ["/api/series/post/", &id].concat();
        // Not in a live series, or no answer: the room stays empty.
        let Ok(nav) = api::get::<Nav>(&url).await else { return };
        let t = use_t("f-posts-plus");
        let step = |part: &Option<Part>, label: &str, icon: Icon| match part {
            Some(part) => {
                let who = part.handle.as_deref().unwrap_or(&nav.series.author_id);
                let label = esc(label);
                [
                    r#"<a href=""#,
                    &esc(&["/u/", who, "/post/", &part.id].concat()),
                    r#"" aria-label=""#,
                    &label,
                    r#"" title=""#,
                    &label,
                    r#"" class="inline-flex h-6 w-6 items-center justify-center rounded-full text-site-text-muted transition-colors hover:bg-site-surface-hover hover:text-site-text">"#,
                    &markup(icon, "h-4 w-4"),
                    "</a>",
                ]
                .concat()
            }
            None => [
                r#"<span class="inline-flex h-6 w-6 items-center justify-center opacity-30" aria-hidden="true">"#,
                &markup(icon, "h-4 w-4"),
                "</span>",
            ]
            .concat(),
        };
        let (k, n) = (nav.position.to_string(), nav.series.total.to_string());
        let words = t.with(
            "series-chip",
            "Part {{k}} of {{n}} · {{title}}",
            &[("k", &k), ("n", &n), ("title", &nav.series.title)],
        );
        slot.set_class_name(
            "inline-flex max-w-full items-center gap-1 rounded-full px-1.5 py-0.5 text-xs text-site-text-muted arrive",
        );
        set_attr(&slot, "aria-hidden", None);
        slot.set_inner_html(
            &[
                step(&nav.prev, t.s("series-prev", "Previous part"), Icon::ChevronLeft),
                [
                    r#"<a href=""#,
                    &esc(&["/series/", &nav.series.id].concat()),
                    r#"" class="inline-flex min-w-0 items-center gap-1.5 hover:text-site-text">"#,
                    &markup(Icon::BookOpen, "h-3.5 w-3.5 shrink-0 text-site-accent"),
                    r#"<span class="truncate">"#,
                    &esc(&words),
                    "</span></a>",
                ]
                .concat(),
                step(&nav.next, t.s("series-next", "Next part"), Icon::ChevronRight),
            ]
            .concat(),
        );
    });
}

/// "Deletes in 3h", by this browser's clock, told again each minute while any is left.
fn expiry(slot: Element) {
    thread_local!(static TICKING: Cell<bool> = const { Cell::new(false) });
    tell(&slot);
    if TICKING.replace(true) {
        return;
    }
    let every = Closure::<dyn FnMut()>::new(|| {
        let Some(page) = document().document_element() else { return };
        all::<Element>(&page, "[data-kind=expiry][data-watched]").iter().for_each(tell);
    });
    let _ = window().set_interval_with_callback_and_timeout_and_arguments_0(
        every.into_js_value().unchecked_ref(),
        Duration::from_secs(60).as_millis() as i32,
    );
}

fn tell(slot: &Element) {
    let Some(at) = slot.get_attribute("data-at") else { return };
    let left = js_sys::Date::parse(&at) - js_sys::Date::now();
    if left <= 0.0 {
        slot.remove();
        return;
    }
    let minutes = (left / 60_000.0).ceil().max(1.0) as u64;
    let t = use_t("f-posts-plus");
    let (key, words, n) = if minutes >= 1440 {
        ("expires-days", "Deletes in {{n}}d", minutes.div_ceil(1440))
    } else if minutes >= 60 {
        ("expires-hours", "Deletes in {{n}}h", minutes.div_ceil(60))
    } else {
        ("expires-minutes", "Deletes in {{n}}m", minutes)
    };
    let n = n.to_string();
    slot.set_class_name(
        "inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs text-site-text-muted arrive",
    );
    set_attr(slot, "aria-hidden", None);
    slot.set_inner_html(
        &[markup(Icon::Hourglass, "h-3.5 w-3.5 text-site-warning"), esc(&t.with(key, words, &[("n", &n)]))].concat(),
    );
}

#[derive(Deserialize)]
struct Notes {
    shown: Vec<Note>,
    pending: Vec<Note>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Note {
    id: String,
    body: String,
    #[serde(default)]
    mine: bool,
    my_rating: Option<bool>,
}

/// A small button of the notes, as `Button size="xs"` draws it.
fn small(ghost: bool, attrs: &str, inner: &str) -> String {
    let (variant, look) = if ghost {
        ("ghost", "border-transparent bg-transparent text-site-text hover:bg-site-bg-subtle")
    } else {
        ("default", "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle")
    };
    [
        r#"<button type="button" data-slot="button" data-variant=""#,
        variant,
        r#"" data-size="xs" class="relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&amp;_svg]:pointer-events-none [&amp;_svg]:shrink-0 aria-invalid:border-site-danger h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[&gt;svg]:px-2 [&amp;_svg:not([class*='size-'])]:size-3 "#,
        look,
        r#"""#,
        attrs,
        ">",
        inner,
        "</button>",
    ]
    .concat()
}

/// Draws what there is to read above the form, and takes the form away from a member who has a note here.
async fn draw_notes(section: &Element, post: &str) {
    let url = ["/api/context-notes?postId=", &String::from(js_sys::encode_uri_component(post))].concat();
    let Ok(notes) = api::get::<Notes>(&url).await else { return };
    let t = use_t("f-canvas");
    let signed_in = member().is_some();
    let ratings = |note: &Note| {
        if !signed_in || note.mine {
            return String::new();
        }
        let one = |helpful: bool, icon: Icon, words: &str| {
            let pressed = if note.my_rating == Some(helpful) { "true" } else { "false" };
            let rating = if helpful { "yes" } else { "no" };
            let id = esc(&note.id);
            let attrs = [r#" aria-pressed=""#, pressed, r#"" data-note=""#, &id, r#"" data-rate=""#, rating, r#"""#];
            small(false, &attrs.concat(), &[markup(icon, ""), esc(words)].concat())
        };
        [
            r#"<div class="flex items-center gap-2">"#,
            &one(true, Icon::ThumbsUp, t.s("note-helpful", "Helpful")),
            &one(false, Icon::ThumbsDown, t.s("note-not-helpful", "Not helpful")),
            "</div>",
        ]
        .concat()
    };
    let words = |note: &Note| [r#"<p dir="auto" class="text-sm text-site-text">"#, &esc(&note.body), "</p>"].concat();
    let mut html = String::new();
    for note in &notes.shown {
        let bridged = t.s("note-bridged", "Rated helpful by people who often disagree with each other.");
        html += &[
            r#"<div data-drawn="" class="space-y-2 arrive">"#,
            &words(note),
            r#"<p class="text-xs text-site-text-muted">"#,
            &esc(bridged),
            "</p>",
            &ratings(note),
            "</div>",
        ]
        .concat();
    }
    if !notes.pending.is_empty() {
        html += r#"<div data-drawn="" class="space-y-3 arrive"><p class="text-xs font-medium text-site-text-muted">"#;
        html += &esc(t.s("note-pending", "Proposed notes waiting for ratings"));
        html += "</p>";
        for note in &notes.pending {
            let under = if note.mine {
                let attrs = [r#" data-note=""#, &esc(&note.id), r#"""#].concat();
                small(true, &attrs, &esc(t.s("note-withdraw", "Withdraw my note")))
            } else {
                ratings(note)
            };
            html += &[r#"<div class="space-y-2">"#, &words(note), &under, "</div>"].concat();
        }
        html += "</div>";
    }
    if notes.shown.is_empty() && notes.pending.is_empty() {
        let none = t.s("note-none", "No notes yet. If this post needs context, add one.");
        html += &[r#"<p data-drawn="" class="text-sm text-site-text-muted arrive">"#, &esc(none), "</p>"].concat();
    }
    all::<Element>(section, "[data-drawn]").iter().for_each(Element::remove);
    let Some(heading) = find::<Element>(section, "h3") else { return };
    let _ = heading.insert_adjacent_html("afterend", &html);
    if let Some(form) = find::<Element>(section, "form") {
        let mine = notes.shown.iter().chain(&notes.pending).any(|note| note.mine);
        set_attr(&form, "hidden", mine.then_some(""));
    }
}

/// The send button waits for a note long enough to send.
fn ready(section: &Element) {
    let (Some(draft), Some(button)) =
        (find::<HtmlTextAreaElement>(section, "textarea"), find::<Element>(section, "button[type=submit]"))
    else {
        return;
    };
    set_attr(&button, "disabled", (draft.value().trim().chars().count() < 10).then_some(""));
}

/// One change to a post's notes, then what they are now.
fn change(section: Element, method: &'static str, url: String, body: Option<serde_json::Value>) {
    let Some(post) = post_of(&section) else { return };
    let proposed = url == "/api/context-notes";
    let buttons = all::<Element>(&section, "button");
    buttons.iter().for_each(|b| set_attr(b, "disabled", Some("")));
    spawn_local(async move {
        let sent = match &body {
            Some(body) => api::send::<serde::de::IgnoredAny>(method, &url, body).await,
            None => api::act::<serde::de::IgnoredAny>(method, &url).await,
        };
        buttons.iter().for_each(|b| set_attr(b, "disabled", None));
        let t = use_t("f-canvas");
        match sent {
            Ok(_) if proposed => {
                if let Some(draft) = find::<HtmlTextAreaElement>(&section, "textarea") {
                    draft.set_value("");
                }
                let _ = toast::success(t.s("note-proposed", "Note proposed. Others can now rate it."));
            }
            Ok(_) => {}
            Err(error) => {
                toast::error(error.message.as_deref().unwrap_or(t.s("note-error", "Something went wrong")));
            }
        }
        draw_notes(&section, &post).await;
        ready(&section);
    });
}

fn rate(button: &Element) {
    let Some(section) = button.closest("[data-kind=notes]").ok().flatten() else { return };
    let Some(id) = button.get_attribute("data-note") else { return };
    match button.get_attribute("data-rate") {
        Some(rating) => {
            let body = serde_json::json!({ "helpful": rating == "yes" });
            change(section, "POST", ["/api/context-notes/", &id, "/rate"].concat(), Some(body));
        }
        None => change(section, "DELETE", ["/api/context-notes/", &id].concat(), None),
    }
}

fn propose(section: Element) {
    let (Some(post), Some(draft)) = (post_of(&section), find::<HtmlTextAreaElement>(&section, "textarea")) else {
        return;
    };
    let body = serde_json::json!({ "postId": post, "body": draft.value() });
    change(section, "POST", "/api/context-notes".to_owned(), Some(body));
}
