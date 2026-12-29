//! The newest live sitewide announcement, once (`components/announcements/SitewideAnnouncementModal.tsx`), in its
//! two panes: the article, and beside it the discussion (`discussion.rs`).

use std::cell::{Cell, RefCell};
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};

use super::{ANNOUNCING, LANG_KEY, WELCOME_KEY, WHATS_NEW, discussion, localized, seen, whats_new};
use crate::browser::dom::{self, esc};
use crate::browser::{api, cookie, storage};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Close, Dialog, Look};
use crate::ui::markdown;

const SEEN: &str = "rmh-sitewide-announcements-seen";
const CLASS: &str = "surface-overlay fixed z-50 rounded-site text-site-text inset-0 left-0 top-0 h-dvh max-h-none w-dvw max-w-none translate-x-0 translate-y-0 content-start rounded-none sm:inset-auto sm:left-1/2 sm:top-1/2 sm:w-full sm:-translate-x-1/2 sm:-translate-y-1/2 sm:content-normal sm:rounded-site flex flex-col gap-0 overflow-hidden p-0 pt-[max(0.25rem,env(safe-area-inset-top))] outline-none sm:h-[min(48rem,calc(100dvh-3rem))] sm:max-h-none sm:max-w-2xl sm:gap-0 sm:p-0 lg:grid lg:grid-rows-[minmax(0,1fr)] lg:max-w-6xl lg:grid-cols-[minmax(0,1fr)_23.75rem]";
const GOT_IT: &str = "relative inline-flex items-center justify-center gap-2 whitespace-nowrap rounded-site border border-transparent text-sm font-semibold transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] disabled:pointer-events-none disabled:opacity-50 [&_svg]:pointer-events-none [&_svg:not([class*=size-])]:size-4 aria-invalid:border-site-danger bg-site-accent text-site-accent-fg hover:opacity-88 pointer-coarse:h-11 has-[>svg]:px-3 h-11 flex-1 px-6 sm:ms-auto sm:flex-none";

thread_local! {
    static MEMBER: Cell<bool> = const { Cell::new(false) };
    static SUMMARY: RefCell<Option<Value>> = const { RefCell::new(None) };
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static TIMER: Cell<Option<TimeoutHandle>> = const { Cell::new(None) };
    /// The whole post: not asked for, on its way, or the answer.
    static FULL: RefCell<Full> = const { RefCell::new(Full::No) };
}

enum Full {
    No,
    Coming(Option<Dialog>),
    Here(Option<String>),
}

pub fn start(member: bool) {
    MEMBER.set(member);
    leptos::task::spawn_local(async {
        let Ok(mut latest) = api::get::<Value>("/api/sitewide-announcement").await else { return };
        let post = latest["announcement"].take();
        if latest["seen"] != true && post.is_object() {
            SUMMARY.set(Some(post));
            check();
        }
    });
}

/// A field of the post, empty if it has none.
fn field<'a>(post: &'a Value, name: &str) -> &'a str {
    post[name].as_str().unwrap_or_default()
}

fn versions() -> Vec<String> {
    let kept = storage::read_json::<Vec<Value>>(SEEN).unwrap_or_default();
    kept.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}

fn version(post: &Value) -> String {
    [field(post, "id"), "@", field(post, "announcedAt")].concat()
}

/// Opens it if its conditions hold now.
pub fn check() {
    if let Some(timer) = TIMER.take() {
        timer.clear();
    }
    if SHOWN.get() || WHATS_NEW.get() || !cookie::answered() {
        return;
    }
    let Some(post) = SUMMARY.with_borrow(Clone::clone) else { return };
    let expires = js_sys::Date::parse(field(&post, "expiresAt"));
    if expires.is_nan() || expires <= js_sys::Date::now() || versions().contains(&version(&post)) {
        return;
    }
    fetch();
    if !seen(LANG_KEY) || (MEMBER.get() && !seen(WELCOME_KEY)) {
        return;
    }
    let show = move || {
        if SHOWN.get() || WHATS_NEW.get() {
            return;
        }
        SHOWN.set(true);
        ANNOUNCING.set(true);
        open(post.clone());
    };
    TIMER.set(set_timeout_with_handle(show, Duration::from_millis(700)).ok());
}

/// Fetched as soon as it is due, so that it is there when the dialog is.
fn fetch() {
    if !FULL.with_borrow(|f| matches!(f, Full::No)) {
        return;
    }
    FULL.set(Full::Coming(None));
    leptos::task::spawn_local(async {
        let full = api::get::<Value>("/api/sitewide-announcement?full=1").await;
        let content = full.ok().and_then(|f| f["announcement"]["content"].as_str().map(str::to_owned));
        if let Full::Coming(Some(dialog)) = FULL.replace(Full::Here(content.clone())) {
            put_body(&dialog, content.as_deref());
        }
    });
}

fn put_body(dialog: &Dialog, content: Option<&str>) {
    let Some(body) = dom::find::<web_sys::Element>(dialog.content(), "[data-part=body]") else { return };
    // Without the article there is nothing to discuss.
    if content.is_none() {
        discussion::without(dialog.content());
    }
    body.set_inner_html(&match content {
        Some(content) => [
            r#"<div class="arrive-group"><div class="t-prose max-w-[65ch] [overflow-wrap:anywhere] [&_img]:max-w-full arrive">"#,
            &markdown::render(markdown::without_leading_title(content)),
            "</div></div>",
        ]
        .concat(),
        None => [
            r#"<p class="t-body text-site-text-muted arrive">"#,
            &esc(use_t("feed").s("sitewide-announcement-error", "The full announcement could not be loaded.")),
            "</p>",
        ]
        .concat(),
    });
}

fn close_button(label: &str) -> String {
    [
        r#"<button type="button" data-act="dismiss" class="inline-flex size-11 shrink-0 items-center justify-center rounded-[var(--site-radius-pill)] bg-site-bg-subtle text-site-text transition-colors duration-(--m1) ease-[ease] hover:bg-site-border">"#,
        &markup(Icon::X, "size-4"),
        r#"<span class="sr-only">"#,
        label,
        "</span></button>",
    ]
    .concat()
}

fn open(post: Value) {
    let t = use_t("feed");
    let close = esc(t.s("sitewide-announcement-close", "Close"));
    let skeleton: String = (0..6)
        .map(|line| {
            let width = if line == 5 { "60%" } else { "100%" };
            [
                r#"<span data-slot="skeleton" aria-hidden="true" class="skeleton block h-[1em]" style="width: "#,
                width,
                ";\"></span>",
            ]
            .concat()
        })
        .collect();
    let text = field(&post, "description");
    let description = if text.is_empty() {
        String::new()
    } else {
        [r#"<p data-dialog-description class="text-sm t-prose mt-3 text-site-text-muted">"#, &esc(text), "</p>"]
            .concat()
    };
    let image = post["image"].as_str().map(|image| {
        [
            r#"<div class="mt-6 aspect-video overflow-hidden rounded-site border border-site-border bg-site-bg-subtle"><img src=""#,
            &esc(image),
            r#"" alt="" loading="lazy" class="size-full object-cover"></div>"#,
        ]
        .concat()
    });
    let body = [
        r#"<div class="flex shrink-0 items-center gap-2 ps-3 pe-2 pb-1 sm:pt-2 lg:hidden"><div class="min-w-0 flex-1">"#,
        &discussion::tabs(),
        "</div>",
        &close_button(&close),
        r#"</div><div data-part="article" class="flex min-h-0 min-w-0 flex-1 flex-col"><div class="hidden h-16 shrink-0 items-center justify-between border-b border-site-border ps-8 pe-3 lg:flex"><p class="t-body font-semibold text-site-text">"#,
        &esc(t.s("sitewide-announcement-label", "Announcement")),
        r#"</p><span data-alone class="hidden">"#,
        &close_button(&close),
        r#"</span></div><div class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 pt-6 pb-8 sm:px-8 sm:pt-7"><h2 data-dialog-title class="t-heading t-title [overflow-wrap:anywhere]">"#,
        &esc(field(&post, "title")),
        "</h2>",
        &description,
        &image.unwrap_or_default(),
        r#"<div data-part="body" class="mt-6"><div role="status" aria-label=""#,
        &esc(t.s("sitewide-announcement-loading", "Loading announcement")),
        r#""><div class="t-prose space-y-2">"#,
        &skeleton,
        r#"</div></div></div><div data-part="related" class="mt-8"></div></div><div class="flex shrink-0 items-center gap-4 border-t border-site-border px-5 pt-3 pb-[max(0.75rem,env(safe-area-inset-bottom))] sm:px-8 sm:pb-3 lg:pe-4"><a data-act="view" href=""#,
        &esc(&localized(&["/blog/", field(&post, "slug")].concat())),
        r#"" class="t-body inline-flex min-h-11 items-center gap-1.5 font-medium text-site-text underline underline-offset-4">"#,
        &esc(t.s("sitewide-announcement-view", "View")),
        &markup(Icon::ArrowUpRight, "size-4"),
        r#"</a><button data-slot="button" data-variant="primary" data-size="default" data-act="dismiss" class=""#,
        GOT_IT,
        r#""><span data-slot="button-label" class="contents">"#,
        &esc(t.s("sitewide-announcement-dismiss", "Got it")),
        "</span></button></div></div>",
        &discussion::pane(field(&post, "slug"), &close_button(&close)),
    ]
    .concat();
    let look = Look {
        close: Close::Hidden,
        fullscreen: true,
        focus_self: true,
        described: !text.is_empty(),
        ..Look::new(CLASS)
    };
    let closed = post.clone();
    let Some(dialog) = Dialog::open(look, &body, move || dismiss(&closed)) else { return };
    discussion::attach(&dialog, field(&post, "slug"));
    // Orbit's controls inside, as on the page beneath.
    let _ = dialog.content().set_attribute("data-orbit-scope", "true");
    let open = dialog.clone();
    dialog.on("click", move |_, event| {
        // The link takes them there.
        if dom::act(&event).as_deref() == Some("view") {
            open.close();
            dismiss(&post);
        }
    });
    FULL.with_borrow_mut(|full| match full {
        Full::Here(content) => put_body(&dialog, content.as_deref()),
        _ => *full = Full::Coming(Some(dialog.clone())),
    });
}

fn dismiss(post: &Value) {
    let version = version(post);
    let mut kept = versions();
    kept.retain(|v| *v != version);
    kept.insert(0, version);
    kept.truncate(20);
    storage::write_json(SEEN, &kept);
    ANNOUNCING.set(false);
    if MEMBER.get() {
        let body = json!({ "id": post["id"] });
        leptos::task::spawn_local(async move {
            let _ = api::send::<Value>("POST", "/api/sitewide-announcement/seen", &body).await;
        });
    }
    // What's new was waiting for the screen.
    whats_new::check(MEMBER.get());
}
