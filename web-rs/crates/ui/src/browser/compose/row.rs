//! The home feed's composer at work (`components/feed/ComposeBox.tsx`, variant `row`), on the markup
//! `ui/composer_row.rs` drew. Unlike React's light first row it is whole from the start.

use std::cell::Cell;
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{DragEvent, Element};

use super::{Composer, Sent, Surface, carries_files, files_of, posted, queued, refused, send_post, set_html};
use super::{stored_draft, tools};
use crate::browser::dom::{self, esc};
use crate::calc::compose::{self, Draft, Post};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};

const XS: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border \
    border-transparent font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) \
    ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 \
    aria-invalid:border-site-danger text-site-text hover:bg-site-bg-subtle h-7 gap-1 px-3 text-xs \
    pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3";

/// Takes over every row on the page.
pub fn attach() {
    let Some(body) = dom::body() else { return };
    for root in dom::all::<Element>(&body, "[data-composer]") {
        start(root);
    }
}

fn start(root: Element) {
    let _ = root.remove_attribute("data-composer");
    // What was typed before the code arrived is not a draft to restore over.
    let typed: Option<web_sys::HtmlTextAreaElement> = dom::find(&root, "textarea");
    let post = Post { content: typed.map(|t| t.value()).unwrap_or_default(), ..Post::default() };
    let area = root.closest("[data-community-compose]").ok().flatten();
    let fixed: Option<serde_json::Map<String, serde_json::Value>> =
        root.get_attribute("data-fields").and_then(|fields| serde_json::from_str(&fields).ok());
    // The stored draft is the home composer's.
    let keeps = fixed.is_none();
    let Some(composer) = Composer::new(Surface::Row, root, post, keeps) else { return };
    match fixed {
        Some(fixed) => *composer.0.fixed.borrow_mut() = fixed,
        None => *composer.0.pending.borrow_mut() = stored_draft(),
    }
    // A community may want every picture described.
    if area.as_ref().is_some_and(|area| area.has_attribute("data-need-alt")) {
        composer.0.requires_alt.set(Some(true));
    }
    let this = composer.clone();
    composer.listen("click", move |event| {
        let act = dom::act(&event);
        match act.as_deref() {
            Some("restore") => {
                let draft = this.0.pending.take();
                if let Some(draft) = draft {
                    this.change(|post| {
                        post.content = draft.content;
                        post.gif_url = draft.gif_url;
                        post.gif_alt = draft.gif_alt.unwrap_or_default();
                        if !post.gif_url.is_empty() {
                            post.attachment = compose::Attachment::Gif;
                        }
                    });
                }
            }
            Some("discard") => {
                this.0.pending.take();
                crate::browser::storage::remove(compose::DRAFT_KEY);
                this.draw();
            }
            _ => {}
        }
    });
    drops(&composer);
    composer.paste();
    composer.draw();
}

/// Files dragged over the row show where they will go.
fn drops(composer: &Composer) {
    let depth = Rc::new(Cell::new(0u32));
    let hint = |composer: &Composer, show: bool| {
        let Some(slot) = composer.slot("drop") else { return };
        let html = if show {
            [
                r#"<div class="surface-overlay pointer-events-none absolute inset-0 z-20 flex items-center justify-center"><span class="flex items-center gap-2 text-sm font-semibold text-site-text">"#,
                &markup(Icon::ImagePlus, "h-4 w-4"),
                &esc(use_t("feed").s("drop-images-here", "Drop images to attach")),
                "</span></div>",
            ]
            .concat()
        } else {
            String::new()
        };
        set_html(&slot, &html);
    };
    let (this, count) = (composer.clone(), depth.clone());
    composer.listen("dragenter", move |event| {
        let event: DragEvent = event.unchecked_into();
        if carries_files(&event) && !this.submitting() {
            event.prevent_default();
            count.set(count.get() + 1);
            hint(&this, true);
        }
    });
    let this = composer.clone();
    composer.listen("dragover", move |event| {
        let event: DragEvent = event.unchecked_into();
        if carries_files(&event) && !this.submitting() {
            event.prevent_default();
        }
    });
    let (this, count) = (composer.clone(), depth.clone());
    composer.listen("dragleave", move |event| {
        if carries_files(&event.unchecked_into()) {
            count.set(count.get().saturating_sub(1));
            if count.get() == 0 {
                hint(&this, false);
            }
        }
    });
    let this = composer.clone();
    composer.listen("drop", move |event| {
        let event: DragEvent = event.unchecked_into();
        depth.set(0);
        hint(&this, false);
        let files = files_of(event.data_transfer().and_then(|d| d.files()));
        if !files.is_empty() && !this.submitting() {
            event.prevent_default();
            this.take_files(files);
        }
    });
}

pub fn draw(composer: &Composer) {
    let (remaining, empty) = composer.read(|p| (p.remaining(), p.content.is_empty()));
    if let Some(count) = dom::find::<Element>(composer.root(), "[data-count]") {
        dom::set_attr(&count, "hidden", (remaining > 20).then_some(""));
        count.set_class_name(&["t-meta me-3 ", compose::counter_tone(remaining)].concat());
        count.set_text_content(Some(&remaining.to_string()));
    }
    let Some(slot) = composer.slot("draft") else { return };
    let html = match composer.0.pending.borrow().as_ref() {
        Some(draft) if empty => banner(draft),
        _ => String::new(),
    };
    set_html(&slot, &html);
}

fn banner(draft: &Draft) -> String {
    let t = use_t("feed");
    let button = |act: &str, label: &str| {
        [
            r#"<button data-slot="button" data-variant="ghost" data-size="xs" type="button" data-act=""#,
            act,
            r#"" class=""#,
            XS,
            r#""><span data-slot="button-label" class="contents">"#,
            &esc(label),
            "</span></button>",
        ]
        .concat()
    };
    [
        r#"<div class="mb-3 flex items-center gap-2 py-2">"#,
        &markup(Icon::History, "h-4 w-4 shrink-0 text-site-accent"),
        r#"<p class="min-w-0 flex-1 truncate text-xs text-site-text-muted">"#,
        &esc(t.s("draft-restore-prompt", "You have an unsent draft:")),
        r#" <span dir="auto" class="text-site-text">"#,
        &esc(&draft.content),
        "</span></p>",
        &button("restore", t.s("draft-restore", "Restore")),
        &button("discard", t.s("draft-discard", "Discard")),
        "</div>",
    ]
    .concat()
}

/// The form empties at once and the post goes behind it; a refusal gives the text back.
pub fn submit(composer: &Composer) {
    let post = composer.read(Post::clone);
    let mut body = composer.body(false);
    // A post written on a community's page goes there, with the flair chosen above the field.
    let area = composer.0.root.closest("[data-community-compose]").ok().flatten();
    if let Some(area) = &area {
        body["communityId"] = area.get_attribute("data-community-compose").into();
        if let Some(flair) = area.get_attribute("data-flair") {
            body["flairId"] = flair.into();
        }
    }
    composer.menu().close();
    tools::clear_saved(composer);
    composer.reset(composer.0.keeps);
    composer.0.pending.take();
    let composer = composer.clone();
    leptos::task::spawn_local(async move {
        match send_post(&body).await {
            Sent::Posted(item) if item["held"] == true => {
                let said = item["message"].as_str().map(str::to_owned);
                let said = said.or_else(|| area.and_then(|area| area.get_attribute("data-say-held")));
                crate::islands::toast::info(said.unwrap_or_default());
            }
            Sent::Posted(item) => {
                posted(&item);
                // The panel a row with its own fields stands in draws itself again (`community_tabs.rs`).
                if !composer.0.fixed.borrow().is_empty() {
                    super::posted_on(composer.root(), "rmh:posted-here", &item);
                }
            }
            Sent::Queued => queued(),
            Sent::Refused(said) => {
                composer.change(|now| {
                    if now.is_empty() {
                        *now = post;
                    } else {
                        now.content = compose::prepend_failed(&post.content, &now.content);
                    }
                });
                refused(said);
            }
        }
    });
}
