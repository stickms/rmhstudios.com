//! The composer's AI: the row's tools menu (`components/feed/compose/ComposeAiMenu.tsx`), its tag suggestions
//! (`TagSuggest.tsx`) and the dialog's draft button (`AIGenerateButton.tsx`).

use std::cell::RefCell;
use std::time::Duration;

use leptos::prelude::*;
use serde_json::{Value, json};
use web_sys::Element;

use super::more::why;
use super::popover::Menu;
use super::tools::{Place, ROW, Tool};
use super::{Composer, Surface, set_html};
use crate::browser::api::{self, ApiError};
use crate::browser::dom::{self, esc, on};
use crate::browser::session;
use crate::calc::compose::{self, MAX_IMAGES};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button;

/// `AI_TIMEOUT_MS` and `AI_IMAGE_TIMEOUT_MS` of `lib/contract/client.ts`.
const WAIT: u32 = 60_000;
const IMAGE_WAIT: u32 = 240_000;
/// What is at work, and why the dialog's button last failed: named on the composer itself.
const BUSY: &str = "data-ai-busy";
const FAILED: &str = "data-ai-failed";
const TAGS: &str = "data-tags";

fn word(key: &str, english: &'static str) -> &'static str {
    use_t("feed").s(key, english)
}

pub const AI: Tool = Tool {
    id: "ai",
    group: 0,
    place: |c| (c.surface() == Surface::Row).then_some(Place::Button),
    icon: Icon::Sparkles,
    label: |_| word("compose-ai-tools", "AI tools"),
    enabled: |c| !c.root().has_attribute(BUSY),
    hint: None,
    checked: None,
    href: None,
    press: |c, arg, at| {
        let (what, rest) = arg.split_once(':').unwrap_or((arg, ""));
        match what {
            "draft" => draft(c),
            "tag" => append_tag(c, rest),
            _ => menu(c, at),
        }
    },
    draw: Some(("tags", draw)),
};

// ── The requests ──

/// One request at a time, the button turning while it is out.
fn ask(
    composer: &Composer,
    path: &'static str,
    body: Value,
    wait: u32,
    then: impl FnOnce(&Composer, Result<Value, ApiError>) + 'static,
) {
    if composer.root().has_attribute(BUSY) {
        return;
    }
    let _ = composer.root().set_attribute(BUSY, "");
    let _ = composer.root().remove_attribute(FAILED);
    composer.change(|_| {});
    let composer = composer.clone();
    leptos::task::spawn_local(async move {
        let answer = api::post_within::<Value>(path, &body, wait).await;
        let _ = composer.root().remove_attribute(BUSY);
        then(&composer, answer);
        composer.change(|_| {});
    });
}

fn put(composer: &Composer, text: &Value) -> bool {
    let Some(text) = text.as_str().filter(|t| !compose::trim(t).is_empty()) else { return false };
    let text = text.to_owned();
    composer.change(|post| post.content = text);
    true
}

fn draft(composer: &Composer) {
    let body = json!({ "mode": "post", "draft": composer.read(|p| p.content.clone()) });
    ask(composer, "/api/rmharks/ai-generate", body, WAIT, |c, answer| match answer {
        Ok(said) => {
            put(c, &said["content"]);
        }
        Err(error) => {
            let why = why(error, word("ai-generate-failed", "Failed to generate"));
            // The row's menu says it in a toast, the dialog's button on itself.
            if c.surface() == Surface::Row {
                toast::error(why);
            } else {
                let _ = c.root().set_attribute(FAILED, &why);
            }
        }
    });
}

fn image(composer: &Composer) {
    let body = json!({ "draft": composer.read(|p| p.content.clone()) });
    ask(composer, "/api/rmharks/ai-image", body, IMAGE_WAIT, |c, answer| match answer {
        Ok(said) => {
            if let Some(url) = said["url"].as_str().filter(|u| !u.is_empty()) {
                let url = url.to_owned();
                c.change(|post| post.add_pictures(vec![url]));
            }
        }
        Err(error) => {
            toast::error(why(error, word("ai-image-failed", "Failed to generate image")));
        }
    });
}

fn rewrite(composer: &Composer, action: &str) {
    let body = json!({ "text": composer.read(|p| p.content.clone()), "action": action });
    ask(composer, "/api/ai/transform", body, WAIT, |c, answer| {
        let failed = word("could-not-rewrite", "Could not rewrite");
        match answer {
            Ok(said) if put(c, &said["text"]) => {}
            Ok(_) => {
                toast::error(failed);
            }
            Err(error) if error.status == 503 => {
                toast::error(word("ai-unavailable", "AI assist is unavailable right now."));
            }
            Err(error) => {
                toast::error(why(error, failed));
            }
        }
    });
}

// ── The menu ──

/// Each call names its key, which is how the build finds the words to send (`build.rs`).
fn actions() -> [(&'static str, &'static str); 6] {
    [
        ("improve", word("action-improve", "Improve")),
        ("fix", word("action-fix-grammar", "Fix grammar")),
        ("shorten", word("action-shorten", "Shorten")),
        ("expand", word("action-expand", "Expand")),
        ("casual", word("action-casual", "Casual")),
        ("formal", word("action-formal", "Formal")),
    ]
}

fn item(act: &str, icon: Option<Icon>, text: &str, attrs: &str, end: &str) -> String {
    let icon = icon.map_or_else(String::new, |icon| markup(icon, "h-4 w-4 shrink-0 text-site-text-muted"));
    [
        r#"<button type="button" data-menu-item="" data-slot="menu-item" data-tone="default" data-act=""#,
        act,
        "\" class=\"",
        ROW,
        "\"",
        attrs,
        ">",
        &icon,
        r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#,
        &esc(text),
        "</span>",
        end,
        "</button>",
    ]
    .concat()
}

fn menu(composer: &Composer, button: &Element) {
    let popover = composer.menu();
    if popover.is_open() {
        popover.close();
        return dom::set_attr(button, "aria-expanded", Some("false"));
    }
    let (content, pictures) = composer.read(|p| (p.content.clone(), p.pictures.len()));
    let item_role = r#" role="menuitem""#;
    let mut rows =
        item("draft", Some(Icon::PenLine), word("ai-generate-button-title", "Generate with AI"), item_role, "");
    let generate = word("ai-image-generate", "Generate an image with AI");
    rows.push_str(&if session::pays() {
        let off = if pictures >= MAX_IMAGES { r#" role="menuitem" disabled"# } else { item_role };
        item("image", Some(Icon::Wand2), generate, off, "")
    } else {
        let locked = esc(word("ai-image-locked-title", "Generate images with AI \u{2014} upgrade to unlock"));
        let attrs = [item_role, " title=\"", &locked, "\" aria-label=\"", &locked, "\""].concat();
        let lock = [
            r#"<span class="shrink-0 text-xs tabular-nums text-site-text-muted">"#,
            &markup(Icon::Lock, "h-3.5 w-3.5"),
            "</span>",
        ]
        .concat();
        item("locked", Some(Icon::Wand2), generate, &attrs, &lock)
    });
    let tags = composer.root().has_attribute(TAGS);
    let (checked, mark) = if tags {
        (r#" role="menuitemradio" aria-checked="true""#, markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent"))
    } else {
        (r#" role="menuitemradio" aria-checked="false""#, String::new())
    };
    rows.push_str(&item("tags", Some(Icon::Hash), word("ai-suggest-tags", "Suggest tags"), checked, &mark));
    rows.extend([
        r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div><div class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted">"#,
        &esc(word("ai-writing-assist", "AI writing assist")),
        "</div>",
    ]);
    let short = compose::trim(&content).encode_utf16().count() < 3;
    for (id, words) in actions() {
        let attrs = if short { r#" role="menuitem" disabled"# } else { item_role };
        rows.push_str(&item(id, None, words, attrs, ""));
    }
    let label = word("compose-ai-tools", "AI tools");
    let spec = Menu { role: "menu", label, class: "py-1.5 w-72", side: Side::Bottom, align: Align::Start, focus: true };
    let Some(panel) = popover.open(button, &spec, &rows) else { return };
    let _ = button.set_attribute("aria-expanded", "true");
    let (composer, button, held) = (composer.clone(), button.clone(), popover.clone());
    let click = on(&panel, "click", move |event| {
        let Some(act) = dom::act(&event) else { return };
        held.close();
        dom::set_attr(&button, "aria-expanded", Some("false"));
        match act.as_str() {
            "draft" => draft(&composer),
            "image" => image(&composer),
            "locked" => upgrade(),
            "tags" => {
                let off = composer.root().has_attribute(TAGS);
                dom::set_attr(composer.root(), TAGS, (!off).then_some(""));
                SUGGESTED.take();
                composer.change(|_| {});
            }
            action => rewrite(&composer, action),
        }
    });
    popover.listen([click]);
}

/// What stands where image generation is not part of the plan.
fn upgrade() {
    let html = [
        r#"<div class="relative px-6 pb-6 pt-8"><div class="mx-auto flex h-14 w-14 items-center justify-center rounded-site border border-site-accent/30 bg-site-bg-subtle">"#,
        &markup(Icon::Wand2, "h-7 w-7 text-site-accent"),
        r#"</div></div><div class="px-6 pb-6"><h2 data-dialog-title class="t-heading inline-flex items-center gap-2 text-xl font-semibold text-site-text">"#,
        &markup(Icon::Sparkles, "h-5 w-5 text-site-accent"),
        &esc(word("ai-image-upgrade-title", "Unlock AI image generation")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted mx-auto mt-2 max-w-xs">"#,
        &esc(word("ai-image-upgrade-body", "Turn your posts into eye-catching art. Generate custom AI images straight from the composer \u{2014} available on Pro and above.")),
        r#"</p><div class="mt-6 flex flex-col gap-2"><a data-act="close" href=""#,
        &esc(&crate::browser::localized("/store?tab=membership")),
        r#""><span data-slot="button" data-variant="default" class=""#,
        button::DEFAULT,
        r#" w-full">"#,
        &markup(Icon::Sparkles, "h-4 w-4"),
        &esc(word("ai-image-upgrade-cta", "Upgrade to unlock")),
        r#"</span></a><button type="button" data-slot="button" data-variant="ghost" data-size="sm" data-act="dismiss" class=""#,
        button::GHOST_SM,
        r#" w-full text-site-text-muted">"#,
        &esc(word("maybe-later", "Maybe later")),
        "</button></div></div>",
    ]
    .concat();
    Dialog::open(Look::new(dialog::SM_FLUSH), &html, || {});
}

// ── The dialog's button and the suggestions ──

pub fn draft_button() -> String {
    [
        r#"<button type="button" data-act="ai:draft" aria-label=""#,
        &esc(word("generate-post-ai", "Generate a post with AI")),
        r#"">"#,
        &markup(Icon::Sparkles, "w-4.5 h-4.5"),
        "</button>",
    ]
    .concat()
}

#[derive(Default)]
struct Suggested {
    /// The text last waited on, and the text last asked about.
    armed: String,
    asked: String,
    timer: Option<TimeoutHandle>,
    tags: Vec<String>,
    loading: bool,
}

thread_local!(static SUGGESTED: RefCell<Suggested> = RefCell::default());

fn draw(composer: &Composer, slot: &Element) {
    let busy = composer.root().has_attribute(BUSY);
    if composer.surface() == Surface::Dialog {
        return draw_draft(composer, busy);
    }
    if let Some(button) = dom::find::<Element>(composer.root(), "[data-act=ai]") {
        let icon = if busy { Icon::LoaderCircle } else { Icon::Sparkles };
        set_html(&button, &markup(icon, if busy { "animate-spin" } else { "" }));
        dom::set_attr(&button, "aria-busy", busy.then_some("true"));
        if !button.has_attribute("aria-haspopup") {
            let _ = button.set_attribute("aria-haspopup", "menu");
            let _ = button.set_attribute("aria-expanded", "false");
        }
    }
    if !composer.root().has_attribute(TAGS) {
        return set_html(slot, "");
    }
    let text = composer.read(|p| compose::trim(&p.content).to_owned());
    wait_for_tags(composer, text);
    show_tags(slot);
}

fn draw_draft(composer: &Composer, busy: bool) {
    let Some(button) = dom::find::<Element>(composer.root(), "[data-act=\"ai:draft\"]") else { return };
    let failed = composer.root().get_attribute(FAILED);
    let label = word("generate-post-ai", "Generate a post with AI");
    let tone = if failed.is_some() {
        "p-1.5 rounded-full transition-colors disabled:opacity-60 text-site-danger hover:bg-site-danger/10"
    } else {
        "p-1.5 rounded-full transition-colors disabled:opacity-60 text-site-text-muted hover:text-site-accent hover:bg-site-accent/10"
    };
    button.set_class_name(tone);
    dom::set_attr(&button, "title", Some(failed.as_deref().unwrap_or(label)));
    dom::set_attr(&button, "disabled", busy.then_some(""));
    let icon = if busy { Icon::LoaderCircle } else { Icon::Sparkles };
    set_html(&button, &markup(icon, if busy { "w-4.5 h-4.5 animate-spin" } else { "w-4.5 h-4.5" }));
}

/// Asks once the writing has rested for 1.2 seconds.
fn wait_for_tags(composer: &Composer, text: String) {
    let due = SUGGESTED.with_borrow_mut(|s| {
        if s.armed == text {
            return false;
        }
        if let Some(timer) = s.timer.take() {
            timer.clear();
        }
        s.armed.clone_from(&text);
        if text.encode_utf16().count() < 12 {
            s.tags.clear();
            return false;
        }
        s.asked != text
    });
    if !due {
        return;
    }
    let composer = composer.clone();
    let send = move || {
        SUGGESTED.with_borrow_mut(|s| {
            s.asked.clone_from(&text);
            s.loading = true;
        });
        composer.change(|_| {});
        leptos::task::spawn_local(async move {
            let body = json!({ "text": text });
            let answer = api::post_within::<Value>("/api/ai/suggest-tags", &body, WAIT).await;
            SUGGESTED.with_borrow_mut(|s| {
                // Writing since then makes this answer old.
                if s.armed == text {
                    let tags = answer.ok().and_then(|a| Some(a["tags"].as_array()?.clone())).unwrap_or_default();
                    s.tags = tags.iter().filter_map(|t| t.as_str().map(str::to_owned)).collect();
                }
                s.loading = false;
            });
            composer.change(|_| {});
        });
    };
    let timer = set_timeout_with_handle(send, Duration::from_millis(1200)).ok();
    SUGGESTED.with_borrow_mut(|s| s.timer = timer);
}

fn show_tags(slot: &Element) {
    let html = SUGGESTED.with_borrow(|s| {
        if s.tags.is_empty() && !s.loading {
            return String::new();
        }
        let icon = if s.loading {
            markup(Icon::LoaderCircle, "h-3.5 w-3.5 animate-spin")
        } else {
            markup(Icon::Hash, "h-3.5 w-3.5 text-site-accent")
        };
        let mut html = [
            r#"<div class="mt-2 flex flex-wrap items-center gap-2" role="group" aria-label=""#,
            &esc(word("tag-suggest-label", "Suggested tags")),
            "\" aria-busy=\"",
            if s.loading { "true" } else { "false" },
            r#""><span class="flex items-center gap-1 text-xs text-site-text-muted">"#,
            &icon,
            &esc(word("tag-suggest-title", "Tags")),
            "</span>",
        ]
        .concat();
        for tag in &s.tags {
            let tag = esc(tag);
            html.extend([r#"<button type="button" data-act="ai:tag:"#, &tag, r#"" class="rounded-full border border-site-border px-3 py-1 text-xs text-site-text-muted transition-colors hover:bg-site-surface-hover hover:text-site-text arrive">#"#, &tag, "</button>"]);
        }
        html.push_str("</div>");
        html
    });
    set_html(slot, &html);
}

fn append_tag(composer: &Composer, tag: &str) {
    SUGGESTED.with_borrow_mut(|s| s.tags.retain(|t| t != tag));
    let tag = tag.to_owned();
    composer.change(|post| {
        let gap = if post.content.is_empty() || post.content.ends_with(char::is_whitespace) { "" } else { " " };
        post.content.extend([gap, "#", &tag, " "]);
    });
}
