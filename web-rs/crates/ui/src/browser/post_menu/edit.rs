//! "Edit" (`components/feed/EditPostModal.tsx`), with the GIF search it opens (`GifPicker.tsx`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::set_timeout;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlTextAreaElement};

use super::more::refused;
use super::{Post, api, dom, esc, find, refreshed, set_attr, url};
use crate::browser::compose::popover::{self, Popover};
use crate::browser::{emoji_table, lazy};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::menu::{Align, Side};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, GHOST, GHOST_ICON_SM, GHOST_XS, html};

const MAX_LENGTH: usize = 280;
/// `components/ui/input.tsx` and `textarea.tsx`, what the two share.
pub const FIELD: &str = "flex w-full rounded-site border border-site-border bg-site-surface text-base sm:text-sm \
    text-site-text placeholder:text-site-text-muted transition-[border-color] duration-(--m1) ease-[ease] \
    aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

/// What the post holds beside its words, as the server wrote it on the menu's holder.
#[derive(Deserialize, Default, Clone)]
#[serde(default)]
pub struct Stored {
    pub gif: String,
    pub alt: String,
    pub cw: String,
    pub pictures: Vec<(String, String)>,
}

pub fn stored(post: &Post) -> Stored {
    let written = post.trigger.parent_element().and_then(|holder| holder.get_attribute("data-edit"));
    written.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

pub fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn open(post: Post) {
    spawn_local(async move {
        #[derive(Deserialize)]
        struct Version {
            content: String,
        }
        #[derive(Deserialize)]
        struct History {
            versions: Vec<Version>,
        }
        // The card holds the words as markup; the last version of its history is the words as written.
        match api::get::<History>(&url(&post, "/history")).await {
            Ok(mut history) => {
                if let Some(now) = history.versions.pop() {
                    draw(post, now.content);
                }
            }
            Err(error) => refused(&error, use_t("feed").s("could-not-update-post", "Could not update post")),
        }
    });
}

/// The GIF as chosen so far, and its description.
#[derive(Default)]
struct Gif {
    url: std::cell::RefCell<String>,
    saving: Cell<bool>,
    /// Which search is the newest one asked for.
    asked: Cell<u32>,
    next: std::cell::RefCell<Option<String>>,
    loading: Cell<bool>,
}

fn draw(post: Post, content: String) {
    let t = use_t("feed");
    let cw = use_t("content-warnings");
    let held = stored(&post);
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("edit-post-title", "Edit post")),
        r#"</h2></div><textarea data-slot="textarea" dir="auto" rows="5" class=""#,
        FIELD,
        r#" leading-relaxed min-h-28 px-3 py-2.5 resize-none" aria-label=""#,
        &esc(t.s("edit-post-content-label", "Edit post content")),
        "\">",
        // The parser drops one newline after the tag.
        "\n",
        &esc(&content),
        r#"</textarea><div class="mt-3"><label class="t-label mb-1 block" for="edit-warning">"#,
        &esc(cw.s("warning-field-label", "Content warning")),
        r#"</label><input id="edit-warning" data-slot="input" maxlength="80" aria-invalid="false" class=""#,
        FIELD,
        r#" h-10 px-3" placeholder=""#,
        &esc(cw.s("warning-field-placeholder", "What is it for? Optional")),
        r#"" value=""#,
        &esc(&held.cw),
        r#""><p class="t-meta mt-1">"#,
        &esc(cw.s("warning-field-hint", "A reason covers the post, text and media, until a reader chooses to show it.")),
        r#"</p></div><div data-gif class="mt-3 relative py-3"></div><div class="flex items-center justify-between"><span data-left></span></div><div class=""#,
        dialog::FOOTER,
        r#""><div class="relative mr-auto"><button type="button" data-act="emoji" aria-label=""#,
        &esc(t.s("emoji-picker-open", "Add emoji")),
        r#"" aria-expanded="false" class="p-1.5 transition-colors text-site-text-muted hover:text-site-accent">"#,
        &markup(Icon::Smile, "w-5 h-5"),
        "</button></div>",
        &html("ghost", "default", GHOST, "cancel", t.s("cancel", "Cancel")),
        &html("default", "default", DEFAULT, "save", t.s("save", "Save")),
        "</div>",
    ]
    .concat();
    let look = Look { described: false, fullscreen: true, ..Look::new(dialog::SHEET_LG) };
    let popover = Popover::default();
    let shut = popover.clone();
    let Some(dialog) = Dialog::open(look, &body, move || shut.close()) else { return };
    let root = dialog.content().clone();
    let gif = Rc::new(Gif::default());
    *gif.url.borrow_mut() = held.gif.clone();
    draw_gif(&root, &gif, &held.alt);
    draw_left(&root, &gif);
    if let Some(area) = find::<Element>(&root, "textarea") {
        dom::focus(&area);
    }

    let state = gif.clone();
    dialog.on("input", move |content, event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if at.has_attribute("data-search") {
            return search_soon(content, &state);
        }
        if at.has_attribute("data-gif-alt-input") {
            draw_count(content);
        }
        draw_left(content, &state);
    });
    // Scrolling does not bubble.
    let state = gif.clone();
    crate::browser::listen(&root, "scroll", true, move |event| {
        let Some(list) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        if list.has_attribute("data-list") {
            more(&list, &state);
        }
    });

    let open = dialog.clone();
    let had_reason = !held.cw.trim().is_empty();
    dialog.on("click", move |content, event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(button) = at.closest("[data-act]").ok().flatten() else { return };
        let act = button.get_attribute("data-act").unwrap_or_default();
        match act.as_str() {
            "cancel" => {
                popover.close();
                open.close();
            }
            "emoji" => emoji(&popover, content, &button, gif.clone()),
            "gif-remove" | "gif-swap" | "gif-add" => {
                gif.url.borrow_mut().clear();
                if act == "gif-remove" {
                    draw_gif(content, &gif, "");
                } else {
                    picker(content, &gif);
                }
                draw_left(content, &gif);
            }
            "gif-pick" => {
                *gif.url.borrow_mut() = button.get_attribute("data-url").unwrap_or_default();
                // Choosing a different GIF restarts the description from that GIF's provider text.
                let said = button.get_attribute("data-said").unwrap_or_default();
                draw_gif(content, &gif, &said);
                draw_left(content, &gif);
            }
            "save" => save(&open, &post, &gif, had_reason),
            _ => {}
        }
    });
}

fn value(content: &Element, selector: &str) -> String {
    find::<HtmlInputElement>(content, selector).map(|input| input.value()).unwrap_or_default()
}

fn words(content: &Element) -> String {
    find::<HtmlTextAreaElement>(content, "textarea").map(|area| area.value()).unwrap_or_default()
}

/// The characters left, and whether "Save" may be pressed.
fn draw_left(content: &Element, gif: &Gif) {
    let text = words(content);
    let left = MAX_LENGTH as i64 - units(&text) as i64;
    if let Some(shown) = find::<Element>(content, "[data-left]") {
        let tone = if left < 0 { "text-xs text-site-danger" } else { "text-xs text-site-text-muted" };
        set_attr(&shown, "class", Some(tone));
        shown.set_text_content(Some(&left.to_string()));
    }
    let empty = text.trim().is_empty() && gif.url.borrow().is_empty();
    if let Some(save) = find::<Element>(content, "[data-act='save']") {
        set_attr(&save, "disabled", (gif.saving.get() || empty || left < 0).then_some(""));
    }
}

fn draw_count(content: &Element) {
    let used = units(&value(content, "[data-gif-alt-input]"));
    let Some(shown) = find::<Element>(content, "#edit-gif-hint") else { return };
    let said =
        use_t("gif-descriptions").with("describe-count", "{{used}} / {{max}}", &[("used", &used), ("max", &1000)]);
    shown.set_text_content(Some(&said));
}

/// The GIF's part of the dialog: the one chosen with its description, or the button that looks for one.
fn draw_gif(content: &Element, gif: &Gif, said: &str) {
    let t = use_t("feed");
    let Some(slot) = find::<Element>(content, "[data-gif]") else { return };
    // Any search still on its way is for a picker that is gone.
    gif.asked.set(gif.asked.get() + 1);
    let held = gif.url.borrow().clone();
    let remove = t.s("remove-gif-aria", "Remove GIF");
    let cross = if held.is_empty() {
        String::new()
    } else {
        [
            r#"<span class="inline-flex" role="presentation"><button data-slot="button" data-variant="ghost" data-size="icon-sm" type="button" data-act="gif-remove" class=""#,
            GHOST_ICON_SM,
            r#" rounded-full" aria-label=""#,
            &esc(remove),
            "\">",
            &markup(Icon::X, ""),
            "</button></span>",
        ]
        .concat()
    };
    let below = if held.is_empty() {
        html("ghost", "xs", GHOST_XS, "gif-add", t.s("add-gif", "Add GIF"))
    } else {
        let d = use_t("gif-descriptions");
        let alt = if said.is_empty() { d.s("gif-fallback-alt", "GIF") } else { said };
        let picture = match crate::calc::gif::gif_source(&held) {
            Some(src) => [
                r#"<a href=""#,
                &esc(&held),
                r#"" target="_blank" rel="noopener noreferrer" class="block rounded-site overflow-hidden"><img src=""#,
                &esc(&src),
                r#"" alt=""#,
                &esc(alt),
                r#"" loading="lazy" class="w-full max-h-72 object-contain"></a>"#,
            ]
            .concat(),
            None => String::new(),
        };
        [
            r#"<div class="relative">"#,
            &picture,
            r#"<button type="button" data-act="gif-swap" aria-label=""#,
            &esc(t.s("swap-gif-aria", "Swap GIF")),
            r#"" class="absolute top-2 right-2 rounded-full bg-site-media-scrim-strong px-3 py-1 text-xs text-site-media-ink hover:bg-site-media-scrim-hover transition-colors">"#,
            &esc(t.s("swap", "Swap")),
            r#"</button><div class="mt-2"><label class="t-label" for="edit-gif-alt">"#,
            &esc(d.s("describe-label", "Describe this GIF")),
            r#"</label><input id="edit-gif-alt" data-slot="input" data-gif-alt-input="" maxlength="1000" aria-describedby="edit-gif-hint" class=""#,
            FIELD,
            r#" h-10 px-3 mt-1" placeholder=""#,
            &esc(d.s("describe-placeholder", "What happens in the GIF")),
            r#"" value=""#,
            &esc(said),
            r#""><p id="edit-gif-hint" class="t-meta mt-1" aria-live="off"></p></div></div>"#,
        ]
        .concat()
    };
    slot.set_inner_html(&heading(&cross, &below));
    draw_count(content);
}

fn heading(cross: &str, below: &str) -> String {
    [
        r#"<div class="flex items-center justify-between mb-2"><span class="text-xs font-semibold text-site-text-muted">"#,
        &esc(use_t("feed").s("gif-heading", "GIF")),
        "</span>",
        cross,
        "</div>",
        below,
    ]
    .concat()
}

const TILES: &str = r#"<div class="grid grid-cols-2 gap-1 mt-1"><div data-slot="skeleton" class="rounded-site bg-site-surface-hover h-24" aria-hidden="true"></div><div data-slot="skeleton" class="rounded-site bg-site-surface-hover h-24" aria-hidden="true"></div></div>"#;

fn picker(content: &Element, gif: &Rc<Gif>) {
    let t = use_t("feed");
    let Some(slot) = find::<Element>(content, "[data-gif]") else { return };
    let body = [
        r#"<div data-picker class="p-4 "><div class="flex items-center justify-between gap-2 mb-2"><div class="relative flex-1">"#,
        &markup(Icon::Search, "absolute start-3 top-1/2 -translate-y-1/2 w-4 h-4 text-site-text-muted"),
        r#"<input data-search aria-label=""#,
        &esc(t.s("field-search-gifs", "Search GIFs")),
        r#"" placeholder=""#,
        &esc(t.s("gif-search-placeholder", "Search GIFs...")),
        r#"" class="w-full surface-field text-site-text placeholder:text-site-text-muted text-sm rounded-site-sm ps-9 pe-3 py-2 outline-none focus:border-site-accent transition-colors"></div></div><div data-list class="max-h-72 overflow-y-auto"><div data-said></div><div data-results class="grid grid-cols-2 gap-1"></div>"#,
        TILES,
        r#"<div class="h-2"></div></div><div class="pt-1.5 text-micro text-site-text-muted text-end">"#,
        &esc(t.s("powered-by-klipy", "Powered by KLIPY")),
        "</div></div>",
    ]
    .concat();
    slot.set_inner_html(&heading("", &body));
    if let Some(input) = find::<Element>(&slot, "[data-search]") {
        dom::focus(&input);
    }
    search_soon(content, gif);
}

/// A new search, once the typing has paused.
fn search_soon(content: &Element, gif: &Rc<Gif>) {
    let asked = gif.asked.get() + 1;
    gif.asked.set(asked);
    let (content, gif) = (content.clone(), gif.clone());
    set_timeout(
        move || {
            if gif.asked.get() == asked {
                fetch(content, gif, None);
            }
        },
        Duration::from_millis(300),
    );
}

fn more(list: &Element, gif: &Rc<Gif>) {
    let near = list.scroll_height() - list.scroll_top() - list.client_height() < 16;
    let next = gif.next.borrow().clone();
    if near
        && !gif.loading.get()
        && let Some(next) = next
        && let Some(content) = list.closest("[role='dialog']").ok().flatten()
    {
        fetch(content, gif.clone(), Some(next));
    }
}

#[derive(Deserialize)]
struct Found {
    url: String,
    preview: String,
    #[serde(default)]
    description: Option<String>,
}

fn fetch(content: Element, gif: Rc<Gif>, pos: Option<String>) {
    let Some(tiles) = find::<Element>(&content, "[data-results] + div") else { return };
    set_attr(&tiles, "hidden", None);
    gif.loading.set(true);
    let asked = gif.asked.get();
    let query = value(&content, "[data-search]");
    let encode = |text: &str| String::from(js_sys::encode_uri_component(text));
    let mut path = "/api/gif/search?q=".to_owned() + &encode(query.trim());
    if let Some(pos) = &pos {
        path = [&path, "&pos=", &encode(pos)].concat();
    }
    spawn_local(async move {
        let answer = api::raw("GET", &path, None, &[], None).await;
        if gif.asked.get() != asked {
            return;
        }
        gif.loading.set(false);
        set_attr(&tiles, "hidden", Some(""));
        let t = use_t("feed");
        let status = answer.as_ref().map_or(0, |answer| answer.status);
        // Search is switched off on this server: the picker goes, as React's inline one does.
        if status == 503 {
            if let Some(picker) = find::<Element>(&content, "[data-picker]") {
                picker.remove();
            }
            return;
        }
        let (Some(said), Some(list)) =
            (find::<Element>(&content, "[data-said]"), find::<Element>(&content, "[data-results]"))
        else {
            return;
        };
        let Some(body) = answer.ok().filter(|answer| answer.ok()).map(|answer| answer.body) else {
            said.set_inner_html(
                &[
                    r#"<div class="flex items-center justify-center gap-2 py-6 text-site-text-muted text-xs">"#,
                    &markup(Icon::ImageOff, "w-4 h-4"),
                    &esc(t.s("gif-search-failed", "Could not load GIFs. Try again.")),
                    "</div>",
                ]
                .concat(),
            );
            return;
        };
        let found: Vec<Found> = serde_json::from_value(body["results"].clone()).unwrap_or_default();
        *gif.next.borrow_mut() = body["next"].as_str().map(str::to_owned);
        let drawn: String = found.iter().map(tile).collect();
        if pos.is_none() {
            list.set_inner_html(&drawn);
        } else {
            let _ = list.insert_adjacent_html("beforeend", &drawn);
        }
        let none = if list.child_element_count() == 0 {
            [
                r#"<div class="py-6 text-center text-xs text-site-text-muted">"#,
                &esc(t.s("gif-search-empty", "No GIFs found")),
                "</div>",
            ]
            .concat()
        } else {
            String::new()
        };
        said.set_inner_html(&none);
    });
}

fn tile(found: &Found) -> String {
    let t = use_t("feed");
    let said = found.description.as_deref().unwrap_or_default();
    // `prefillGifAlt`: one line, capped.
    let line = said.split(|c: char| c.is_whitespace() || c.is_control()).filter(|w| !w.is_empty());
    let line: String = line.collect::<Vec<_>>().join(" ").chars().take(1000).collect();
    let alt = if said.is_empty() { t.s("gif-alt", "GIF") } else { said };
    [
        r#"<button type="button" data-act="gif-pick" data-url=""#,
        &esc(&found.url),
        r#"" data-said=""#,
        &esc(&line),
        r#"" class="arrive block rounded-site-sm overflow-hidden border border-site-border hover:border-site-accent transition-colors"><img src=""#,
        &esc(&found.preview),
        r#"" alt=""#,
        &esc(alt),
        r#"" loading="lazy" class="w-full h-auto"></button>"#,
    ]
    .concat()
}

/// `EmojiPickerButton`: the choice goes in at the caret.
fn emoji(popover: &Popover, content: &Element, at: &Element, gif: Rc<Gif>) {
    if popover.is_open() {
        return popover.close();
    }
    let spec = popover::Menu {
        role: "menu",
        label: use_t("feed").s("emoji-picker-open", "Add emoji"),
        class: "p-0",
        side: Side::Top,
        align: Align::End,
        focus: false,
    };
    let Some(panel) = popover.open(at, &spec, r#"<div data-no-twemoji="true"></div>"#) else { return };
    emoji_table::warm();
    let Some(host) = panel.first_element_child() else { return };
    let (popover, content) = (popover.clone(), content.clone());
    spawn_local(async move {
        let pick: Rc<dyn Fn(String)> = Rc::new(move |emoji: String| {
            let Some(area) = find::<HtmlTextAreaElement>(&content, "textarea") else { return };
            let value = js_sys::JsString::from(area.value());
            let start = area.selection_start().ok().flatten().unwrap_or_else(|| value.length());
            let end = area.selection_end().ok().flatten().unwrap_or(start);
            let head = String::from(value.slice(0, start)) + &emoji;
            let caret = units(&head) as u32;
            area.set_value(&(head + &String::from(value.slice(end, value.length()))));
            let _ = area.set_selection_range(caret, caret);
            draw_left(&content, &gif);
        });
        if let Ok(listeners) = lazy::emoji(host, pick).await {
            popover.listen(listeners);
        }
    });
}

fn save(open: &Dialog, post: &Post, gif: &Rc<Gif>, had_reason: bool) {
    let content = open.content().clone();
    if gif.saving.replace(true) {
        return;
    }
    let url_of_gif = gif.url.borrow().trim().to_owned();
    let alt = value(&content, "[data-gif-alt-input]");
    let reason = value(&content, "#edit-warning");
    let reason = reason.trim();
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    let mut body = json!({
        "content": words(&content).trim(),
        "gifUrl": some(&url_of_gif),
        // Always sent with the GIF, so the server stores what this field shows.
        "gifAlt": some(&url_of_gif).and_then(|_| some(alt.trim())),
    });
    // Clearing a reason removes the whole warning; one that never had a reason is left as it was.
    if !reason.is_empty() {
        body["isSensitive"] = true.into();
        body["contentWarning"] = reason.into();
    } else if had_reason {
        body["isSensitive"] = false.into();
        body["contentWarning"] = serde_json::Value::Null;
    }
    let label = find::<Element>(&content, "[data-act='save'] [data-slot='button-label']");
    let say = |label: &Option<Element>, key: &str, english: &'static str| {
        if let Some(label) = label {
            label.set_text_content(Some(use_t("feed").s(key, english)));
        }
    };
    say(&label, "saving", "Saving…");
    for button in dom::all::<Element>(&content, "[data-act='save'], [data-act='cancel']") {
        set_attr(&button, "disabled", Some(""));
    }
    let (open, post, gif) = (open.clone(), post.clone(), gif.clone());
    spawn_local(async move {
        match api::send::<serde::de::IgnoredAny>("PATCH", &url(&post, ""), &body).await {
            Ok(_) => {
                open.close();
                toast::success(use_t("feed").s("post-updated", "Post updated"));
                refreshed(&post).await;
            }
            Err(error) => {
                gif.saving.set(false);
                say(&label, "save", "Save");
                if let Some(cancel) = find::<Element>(open.content(), "[data-act='cancel']") {
                    set_attr(&cancel, "disabled", None);
                }
                draw_left(open.content(), &gif);
                refused(&error, use_t("feed").s("could-not-update-post", "Could not update post"));
            }
        }
    });
}
