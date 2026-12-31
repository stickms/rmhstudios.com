//! "New post" (`components/feed/ComposeModal.tsx`). `rmh:compose` on the document opens it (`browser::attach`), with
//! an optional `detail`: `{ quote: { id, content, name, handle }, content, files: File[], fullscreen: false }`.

use std::cell::{Cell, RefCell};

use serde::Deserialize;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{DragEvent, Element};

use super::tools::{self, alt_body, wire_alt};
use super::{Composer, Sent, Surface, avatar_url, files_of, posted, queued, refused, send_post, set_html};
use crate::browser::dom::{self, esc};
use crate::browser::{api, field};
use crate::calc::compose::{self, Picture, Post};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Close, Dialog, Look};
use crate::ui::button as buttons;
use crate::ui::composer_row::tool_button;

const CARD: &str = "surface-overlay fixed z-50 grid rounded-site sm:gap-6 inset-0 left-0 top-0 h-dvh max-h-none \
    w-dvw max-w-none translate-x-0 translate-y-0 content-start rounded-none sm:inset-auto sm:left-1/2 sm:h-auto \
    sm:w-full sm:max-w-lg sm:-translate-x-1/2 sm:content-normal sm:rounded-site gap-0 overflow-y-auto \
    overscroll-contain p-0 text-site-text sm:top-[10vh] sm:max-h-[80dvh] sm:translate-y-0 sm:p-0 \
    pb-[env(safe-area-inset-bottom)] pt-[env(safe-area-inset-top)]";
const CARD_SMALL: &str = "surface-overlay fixed left-1/2 top-1/2 z-50 grid \
    max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] \
    w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] max-w-lg -translate-x-1/2 -translate-y-1/2 \
    rounded-site sm:w-full sm:gap-6 gap-0 overflow-y-auto overscroll-contain p-0 text-site-text sm:top-[10vh] \
    sm:max-h-[80dvh] sm:translate-y-0 sm:p-0";
const ALT_CARD: &str = "surface-overlay fixed left-1/2 top-1/2 z-50 grid \
    max-h-[calc(100dvh-var(--safe-top)-var(--safe-bottom)-var(--site-page-gutter)-var(--site-page-gutter))] \
    w-[calc(100dvw-var(--site-page-gutter)-var(--site-page-gutter))] -translate-x-1/2 -translate-y-1/2 \
    overflow-y-auto rounded-site text-site-text sm:w-full sm:gap-6 max-w-md gap-0 p-4 sm:p-4";
const ALT_FIELD: &str = "w-full resize-none rounded-site-sm surface-field px-3 py-2 text-sm text-site-text \
    placeholder:text-site-text-muted outline-none focus:border-site-accent transition-colors";
const CORNER: &str = "p-1.5 rounded-full text-site-text-muted hover:text-site-accent hover:bg-site-accent/10 \
    transition-colors";

#[derive(Deserialize, Default)]
#[serde(default)]
struct Asked {
    quote: Option<Quote>,
    content: String,
    fullscreen: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Quote {
    id: String,
    content: String,
    name: Option<String>,
    handle: Option<String>,
}

#[derive(Deserialize, Default, Clone)]
#[serde(default)]
struct Member {
    name: Option<String>,
    image: Option<String>,
}

thread_local! {
    static OPEN: RefCell<Option<(Dialog, Composer)>> = const { RefCell::new(None) };
    static ME: RefCell<Option<Member>> = const { RefCell::new(None) };
    static OPENING: Cell<bool> = const { Cell::new(false) };
}

/// Opens it, unless it is open. `detail` is the event's.
pub fn open(detail: &JsValue) {
    if super::super::member().is_none() || OPEN.with_borrow(Option::is_some) || OPENING.replace(true) {
        return;
    }
    let asked: Asked = js_sys::JSON::stringify(detail)
        .ok()
        .and_then(|s| serde_json::from_str(&s.as_string()?).ok())
        .unwrap_or_default();
    let files = field(detail, "files");
    let files: Vec<web_sys::File> = if files.is_undefined() || files.is_null() {
        Vec::new()
    } else {
        js_sys::Array::from(&files).iter().map(JsCast::unchecked_into).collect()
    };
    show(asked, files);
    OPENING.set(false);
}

fn show(asked: Asked, files: Vec<web_sys::File>) {
    let plain = asked.quote.is_none() && asked.content.is_empty();
    let mut post = Post { content: asked.content.clone(), ..Post::default() };
    post.quoted = asked.quote.as_ref().map(|q| q.id.clone());
    let fullscreen = asked.fullscreen != Some(false);
    let mut look = Look::new(if fullscreen { CARD } else { CARD_SMALL });
    look.close = Close::Hidden;
    look.fullscreen = fullscreen;
    look.described = false;
    look.focus_self = false;
    let dismissed = || {
        if let Some((_, composer)) = OPEN.with_borrow_mut(Option::take) {
            closed(composer);
        }
    };
    let Some(dialog) = Dialog::open(look, &html(asked.quote.as_ref()), dismissed) else { return };
    let content = dialog.content().clone();
    let _ = content.set_attribute("data-motion", "rise");
    if !fullscreen {
        let _ = content.set_attribute("data-compose-sheet", "");
    }
    let Some(composer) = Composer::new(Surface::Dialog, content, post, plain) else { return };
    drops(&composer);
    OPEN.with_borrow_mut(|open| *open = Some((dialog, composer.clone())));
    composer.draw();
    if !files.is_empty() {
        composer.upload(files);
    }
    who();
}

/// React's dialog takes no pasted or dropped pictures; this one does, as the row does.
fn drops(composer: &Composer) {
    composer.paste();
    let this = composer.clone();
    composer.listen("dragover", move |event| {
        let event: DragEvent = event.unchecked_into();
        if super::carries_files(&event) && !this.submitting() {
            event.prevent_default();
        }
    });
    let this = composer.clone();
    composer.listen("drop", move |event| {
        let event: DragEvent = event.unchecked_into();
        let files = files_of(event.data_transfer().and_then(|d| d.files()));
        if !files.is_empty() && !this.submitting() {
            event.prevent_default();
            this.take_files(files);
        }
    });
}

fn closed(composer: Composer) {
    composer.stop_keeping();
    tools::close_dialog_menu(&composer);
    composer.menu().close();
    composer.drop_listeners();
    // /share goes home when the composer is shut (`browser/share.rs`).
    if let Ok(event) = web_sys::Event::new("rmh:composed-closed") {
        let _ = leptos::prelude::document().dispatch_event(&event);
    }
}

fn close() {
    let open = OPEN.with_borrow_mut(Option::take);
    if let Some((dialog, composer)) = open {
        dialog.close();
        closed(composer);
    }
}

fn html(quote: Option<&Quote>) -> String {
    let t = use_t("feed");
    let title = t.s("palette-new-post", "New post");
    let shut = esc(t.s("compose-close", "Close"));
    let more = tool_button(
        "more",
        Icon::Ellipsis,
        t.s("compose-post-options", "Post options"),
        r#" aria-haspopup="menu" aria-expanded="false""#,
    );
    let quoted = quote.map_or_else(String::new, |quote| {
        let name = [&quote.name, &quote.handle].into_iter().flatten().find(|n| !n.is_empty());
        [
            r#"<div class="mt-2 border-s border-site-border ps-3 py-1"><p class="text-xs font-semibold text-site-text">"#,
            &esc(name.map_or("Someone", String::as_str)),
            r#"</p><p dir="auto" class="mt-0.5 line-clamp-3 text-sm text-site-text-muted">"#,
            &esc(&quote.content),
            "</p></div>",
        ]
        .concat()
    });
    let slots: String =
        super::SLOTS.iter().flat_map(|slot| [r#"<div data-slot-of=""#, slot, r#"" class="contents"></div>"#]).collect();
    [
        r#"<div class="flex items-center justify-between border-b border-site-border py-3 ps-4 pe-3"><h2 data-dialog-title class="t-heading text-sm font-semibold">"#,
        &esc(title),
        r#"</h2><div class="flex items-center gap-2">"#,
        &super::ai::draft_button(),
        &tool_button("image", Icon::ImagePlus, t.s("attach-images", "Attach images"), ""),
        r#"<div class="relative" data-more>"#,
        &more,
        r#"</div><button type="button" data-act="dismiss" aria-label=""#,
        &shut,
        r#"" title=""#,
        &shut,
        r#"" class=""#,
        CORNER,
        r#"">"#,
        &markup(Icon::X, "w-4.5 h-4.5"),
        r#"</button></div></div><div class="px-4 py-3"><div class="flex gap-3"><div data-face class="w-10 h-10 rounded-full bg-linear-to-tr from-site-accent to-site-accent-hover flex items-center justify-center text-site-bg font-bold text-sm ring-2 ring-site-bg shrink-0"></div><div class="flex-1 min-w-0"><div class="relative"><textarea autocomplete="off" autocorrect="off" autocapitalize="off" dir="auto" data-autofocus aria-label=""#,
        &esc(t.s("field-post-body", "Post text")),
        r#"" placeholder=""#,
        &esc(t.s("compose-placeholder", "What's on your mind?")),
        r#"" rows="4" maxlength="280" class="w-full bg-transparent text-site-text placeholder:text-site-text-muted text-base resize-none border-none outline-none"></textarea></div>"#,
        &quoted,
        &slots,
        r#"<input aria-label=""#,
        &esc(t.s("field-attach-images", "Attach images")),
        r#"" accept=""#,
        compose::IMAGE_TYPES,
        r#"" multiple class="hidden" type="file"></div></div></div><div class="px-4 py-3 border-t border-site-border flex items-center justify-between gap-3"><span data-count></span><button data-slot="button" data-variant="primary" data-size="sm" class=""#,
        buttons::PRIMARY_SM,
        r#"" data-act="send" data-send disabled><span data-slot="button-label" class="contents"></span></button></div>"#,
    ]
    .concat()
}

pub fn draw(composer: &Composer) {
    let root = composer.root();
    if let Some(count) = dom::find::<Element>(root, "[data-count]") {
        let remaining = composer.read(Post::remaining);
        count.set_class_name(&["t-meta ", compose::counter_tone(remaining)].concat());
        count.set_text_content(Some(&remaining.to_string()));
    }
    if let Some(label) = dom::find::<Element>(root, "[data-send] > span") {
        let t = use_t("feed");
        label.set_text_content(Some(if composer.submitting() {
            t.s("posting", "Posting…")
        } else {
            t.s("post", "Post")
        }));
    }
}

/// The member's picture, asked once.
fn who() {
    let draw = |me: &Member| {
        let Some((dialog, _)) = OPEN.with_borrow(Clone::clone) else { return };
        let Some(face) = dom::find::<Element>(dialog.content(), "[data-face]") else { return };
        // Every member has a picture: the site's own when they chose none.
        let image = me.image.as_deref().filter(|i| !i.is_empty()).unwrap_or("/images/social/default_avatar.png");
        let name = me.name.as_deref().filter(|n| !n.is_empty()).unwrap_or(use_t("feed").s("user-alt", "User"));
        let html = [
            r#"<img src=""#,
            &esc(&avatar_url(image, 80)),
            r#"" alt=""#,
            &esc(name),
            r#"" loading="lazy" decoding="async" width="40" height="40" class="w-full h-full rounded-full object-cover">"#,
        ]
        .concat();
        set_html(&face, &html);
    };
    if let Some(me) = ME.with_borrow(Clone::clone) {
        return draw(&me);
    }
    leptos::task::spawn_local(async move {
        #[derive(Deserialize)]
        struct Session {
            user: Member,
        }
        if let Ok(session) = api::get::<Session>("/api/auth/get-session").await {
            draw(&session.user);
            ME.set(Some(session.user));
        }
    });
}

pub fn submit(composer: &Composer) {
    composer.set_submitting(true);
    let body = composer.read(|p| p.body(true));
    let composer = composer.clone();
    leptos::task::spawn_local(async move {
        let sent = send_post(&body).await;
        composer.0.submitting.set(false);
        match sent {
            Sent::Refused(said) => {
                composer.draw();
                return refused(said);
            }
            Sent::Queued => queued(),
            Sent::Posted(item) => posted(&item),
        }
        composer.reset(composer.0.keeps);
        close();
    });
}

/// The description editor, a dialog over this one.
pub fn describe(composer: &Composer, at: usize, picture: &Picture) {
    let mut look = Look::new(ALT_CARD);
    look.focus_self = false;
    let heading = esc(use_t("feed").s("alt-text-heading", "Describe this image"));
    let html = [
        r#"<h2 data-dialog-title class="t-heading mb-2 pe-11 font-sans text-sm font-semibold text-site-text">"#,
        &heading,
        "</h2>",
        &alt_body(picture, "compose-modal-alt-input", ALT_FIELD, true),
    ]
    .concat();
    let Some(dialog) = Dialog::open(look, &html, || {}) else { return };
    let typing = wire_alt(composer, at, dialog.content());
    let done = dialog.clone();
    dialog.on("click", move |_, event| {
        if dom::act(&event).as_deref() == Some("close") {
            done.dismiss();
        }
    });
    let composer = composer.clone();
    dialog.on_closed(move || {
        drop(typing);
        // The pill that opened it is drawn anew, so the focus is put on the new one.
        let pill = ["[data-act=\"image:alt-", &at.to_string(), "\"]"].concat();
        if let Some(pill) = dom::find::<Element>(composer.root(), &pill) {
            dom::focus(&pill);
        }
    });
}
