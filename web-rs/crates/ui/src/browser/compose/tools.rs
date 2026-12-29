//! The composer's tools, in the order their buttons and menu rows stand, and the options menu. See [`super`] for how
//! to add one.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, Node};

use super::popover::{Menu, Popover, leave, overlay};
use super::{Composer, Surface, set_html};
use super::{ai, extras, gif, more};
use crate::browser::dom::{self, Listener, capture, esc, on};
use crate::browser::{api, emoji_table, lazy};
use crate::calc::compose::{self, MAX_ALT, MAX_IMAGES, Picture, Post};
use crate::calc::placement::{Align, Side};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button;
use crate::ui::composer_row::tool_button;

/// Where a tool is pressed.
#[derive(Clone, Copy, PartialEq)]
pub enum Place {
    Button,
    Menu,
    /// A button that under 380px is a menu row instead.
    Both,
}

pub type Draw = fn(&Composer, &Element);

pub struct Tool {
    pub id: &'static str,
    /// Menu rows of different groups are ruled apart.
    pub group: u8,
    pub place: fn(&Composer) -> Option<Place>,
    pub icon: Icon,
    pub label: fn(&Composer) -> &'static str,
    pub enabled: fn(&Composer) -> bool,
    /// What a menu row says at its end, and whether it is a checked one.
    pub hint: Option<fn(&Composer) -> &'static str>,
    pub checked: Option<fn(&Composer) -> bool>,
    /// A menu row that only goes somewhere.
    pub href: Option<&'static str>,
    pub press: fn(&Composer, &str, &Element),
    /// The slot it draws in, and how.
    pub draw: Option<(&'static str, Draw)>,
}

pub const TOOLS: &[Tool] = &[
    IMAGE,
    extras::AUDIENCE,
    extras::REPLIES,
    extras::WARNING,
    extras::TAKE,
    more::CODE,
    more::EXPIRY,
    more::SERIES,
    more::CAPSULE,
    more::THREAD,
    gif::GIF,
    extras::POLL,
    ai::AI,
    EMOJI,
    extras::DIALOG_POLL,
    extras::PRICE,
    FORMATTING,
    SAVE,
    extras::SCHEDULE,
    DRAFTS,
];

pub(super) fn word(key: &str, english: &'static str) -> &'static str {
    use_t("feed").s(key, english)
}

pub(super) fn row_menu(composer: &Composer) -> Option<Place> {
    (composer.surface() == Surface::Row).then_some(Place::Menu)
}

const IMAGE: Tool = Tool {
    id: "image",
    group: 0,
    place: |_| Some(Place::Button),
    icon: Icon::ImagePlus,
    label: |c| match (c.surface(), c.read(|p| p.pictures.len() >= MAX_IMAGES)) {
        (Surface::Row, _) => word("menu-add-image", "Add Image"),
        (_, true) => word("max-images", "Maximum 4 images"),
        (_, false) => word("attach-images", "Attach images"),
    },
    enabled: |c| c.read(|p| p.pictures.len() < MAX_IMAGES),
    hint: None,
    checked: None,
    href: None,
    press: |c, arg, _| {
        let index = |arg: &str| arg.split_once('-').and_then(|(_, i)| i.parse::<usize>().ok());
        match (arg.split('-').next(), index(arg)) {
            (Some("alt"), Some(at)) => describe(c, at),
            (Some("remove"), Some(at)) => c.change(|post| {
                if at < post.pictures.len() {
                    post.pictures.remove(at);
                }
            }),
            _ => c.pick_files(),
        }
    },
    draw: Some(("pictures", pictures)),
};

const EMOJI: Tool = Tool {
    id: "emoji",
    group: 1,
    place: |_| Some(Place::Menu),
    icon: Icon::Smile,
    label: |_| word("emoji-picker-open", "Add emoji"),
    enabled: |_| true,
    hint: None,
    checked: None,
    href: None,
    press: |c, _, at| emoji(c, at),
    draw: None,
};

const FORMATTING: Tool = Tool {
    id: "formatting",
    group: 1,
    place: row_menu,
    icon: Icon::Type,
    label: |_| word("menu-markdown-cheatsheet", "Formatting help"),
    enabled: |_| true,
    hint: None,
    checked: None,
    href: None,
    press: |_, _, _| cheat_sheet(),
    draw: None,
};

const SAVE: Tool = Tool {
    id: "save-draft",
    group: 2,
    place: row_menu,
    icon: Icon::FileText,
    label: |_| word("menu-save-draft", "Save as draft"),
    enabled: Composer::can_submit,
    hint: None,
    checked: None,
    href: None,
    press: |c, _, _| save_draft(c, None),
    draw: None,
};

const DRAFTS: Tool = Tool {
    id: "drafts",
    group: 2,
    place: row_menu,
    icon: Icon::FileText,
    label: |_| word("menu-view-drafts", "View drafts"),
    enabled: |_| true,
    hint: None,
    checked: None,
    href: Some("/drafts"),
    press: |_, _, _| {},
    draw: None,
};

/// The server draws the image button and the three dots; other buttons stand before the dots.
pub fn draw(composer: &Composer) {
    for tool in TOOLS {
        if matches!((tool.place)(composer), Some(Place::Button | Place::Both)) {
            let selector = ["[data-act=", tool.id, "]"].concat();
            let label = (tool.label)(composer);
            let found: Option<Element> = dom::find(composer.root(), &selector);
            let button = found.or_else(|| {
                let more = dom::find::<Element>(composer.root(), "[data-act=more]")?;
                // In the dialog the dots sit in a wrapper of their own.
                let before = more.closest("[data-more]").ok().flatten().unwrap_or(more);
                let made = dom::build(&tool_button(tool.id, tool.icon, label, ""))?;
                before.parent_element()?.insert_before(&made, Some(&before)).ok()?;
                Some(made)
            });
            if let Some(button) = button {
                dom::set_attr(&button, "disabled", (!(tool.enabled)(composer)).then_some(""));
                dom::set_attr(&button, "aria-label", Some(label));
                dom::set_attr(&button, "title", Some(label));
                if tool.id == "gif" {
                    dom::set_attr(&button, "aria-haspopup", Some("dialog"));
                }
                if (tool.place)(composer) == Some(Place::Both) {
                    let _ = button.class_list().add_1("max-[379.98px]:hidden");
                }
            }
        }
        if let Some((slot, draw)) = tool.draw
            && let Some(slot) = composer.slot(slot)
        {
            draw(composer, &slot);
        }
    }
}

pub fn press(composer: &Composer, id: &str, arg: &str, at: &Element) {
    if id == "more" {
        return toggle_menu(composer, at);
    }
    if let Some(tool) = TOOLS.iter().find(|t| t.id == id)
        && (tool.enabled)(composer)
    {
        (tool.press)(composer, arg, at);
    }
}

// ── The options menu ──

pub(super) const ROW: &str = "relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center \
    gap-2.5 rounded-none px-3 py-2 text-start text-sm outline-none transition-colors duration-(--m1) ease-[ease] \
    hover:bg-site-bg-subtle focus-visible:bg-site-bg-subtle disabled:pointer-events-none disabled:opacity-50 \
    aria-disabled:pointer-events-none aria-disabled:opacity-50 text-site-text";

fn rows(composer: &Composer) -> String {
    let mut html = String::new();
    let mut group = None;
    for tool in TOOLS {
        let place = (tool.place)(composer);
        if !matches!(place, Some(Place::Menu | Place::Both)) {
            continue;
        }
        if group.is_some_and(|g| g != tool.group) && composer.surface() == Surface::Row {
            html.push_str(
                r#"<div role="separator" aria-orientation="horizontal" class="my-1 h-px bg-site-border"></div>"#,
            );
        }
        group = Some(tool.group);
        if more::OWN_ROWS.contains(&tool.id) {
            html.push_str(&more::row(composer, tool));
            continue;
        }
        let (tag, extra) = match tool.href {
            Some(href) => ("a", [" href=\"", href, "\""].concat()),
            None => {
                let off = if (tool.enabled)(composer) { "" } else { " disabled" };
                ("button", [" type=\"button\"", off].concat())
            }
        };
        html.extend(["<", tag, " data-menu-item=\"\" data-slot=\"menu-item\" data-tone=\"default\""]);
        if tool.checked.is_none() {
            html.push_str(" role=\"menuitem\"");
        }
        let narrow = if place == Some(Place::Both) { " min-[380px]:hidden" } else { "" };
        if let Some(checked) = tool.checked {
            let on = if checked(composer) { "true" } else { "false" };
            let state = if tool.id == "take" { " aria-pressed=\"" } else { " role=\"menuitemradio\" aria-checked=\"" };
            html.extend([state, on, "\""]);
        }
        html.extend([" data-act=\"", tool.id, "\" class=\"", ROW, narrow, "\"", &extra, ">"]);
        html.push_str(&markup(tool.icon, "h-4 w-4 shrink-0 text-site-text-muted"));
        html.push_str(r#"<span class="min-w-0 flex-1 truncate [unicode-bidi:plaintext] rtl:text-right">"#);
        html.extend([&esc((tool.label)(composer)), "</span>"]);
        if let Some(hint) = tool.hint {
            html.extend([
                r#"<span class="shrink-0 text-xs tabular-nums text-site-text-muted">"#,
                &esc(hint(composer)),
                "</span>",
            ]);
        }
        if tool.checked.is_some_and(|checked| checked(composer)) {
            html.push_str(&markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent"));
        }
        html.extend(["</", tag, ">"]);
    }
    html
}

thread_local!(static DIALOG_MENU: Cell<Option<Vec<Listener>>> = const { Cell::new(None) });

fn toggle_menu(composer: &Composer, more: &Element) {
    let label = word("compose-post-options", "Post options");
    if composer.surface() == Surface::Row {
        let popover = composer.menu();
        if popover.is_open() {
            popover.close();
            return dom::set_attr(more, "aria-expanded", Some("false"));
        }
        let spec =
            Menu { role: "menu", label, class: "py-1.5 w-56", side: Side::Bottom, align: Align::Start, focus: true };
        let Some(panel) = popover.open(more, &spec, &rows(composer)) else { return };
        let _ = more.set_attribute("aria-expanded", "true");
        let (composer, more, held) = (composer.clone(), more.clone(), popover.clone());
        let Some(body) = dom::body() else { return };
        let click = on(&panel, "click", move |event| {
            let Some(act) = dom::act(&event) else { return };
            // A switch flips in place, so its check is seen; the menu stays.
            if TOOLS.iter().any(|t| t.id == act && t.checked.is_some()) {
                press(&composer, &act, "", &more);
                if let Some(panel) = dom::find::<Element>(&body, &["[data-act=", &act, "][data-menu-item]"].concat())
                    .and_then(|row| row.parent_element())
                {
                    panel.set_inner_html(&rows(&composer));
                    if let Some(again) = dom::find::<web_sys::HtmlElement>(&panel, &["[data-act=", &act, "]"].concat())
                    {
                        let _ = again.focus();
                    }
                }
                return;
            }
            held.close();
            dom::set_attr(&more, "aria-expanded", Some("false"));
            press(&composer, &act, "", &more);
        });
        popover.listen([click]);
        return;
    }
    if close_dialog_menu(composer) {
        return;
    }
    let Some(wrapper) = more.closest("[data-more]").ok().flatten() else { return };
    let html = [
        r#"<div data-motion="pop" data-state="open" role="menu" aria-label=""#,
        &esc(label),
        r#"" class="absolute top-full end-0 mt-1 w-52 origin-top-right rtl:origin-top-left surface-overlay overflow-hidden py-1.5 z-50">"#,
        &rows(composer),
        "</div>",
    ]
    .concat();
    let Some(menu) = dom::build(&html) else { return };
    if wrapper.append_child(&menu).is_err() {
        return;
    }
    let _ = more.set_attribute("aria-expanded", "true");
    let this = composer.clone();
    // Escape backs out of the menu before the dialog hears of it.
    let escape = capture(&window(), "keydown", move |event| {
        if event.unchecked_ref::<KeyboardEvent>().key() == "Escape" {
            event.prevent_default();
            close_dialog_menu(&this);
        }
    });
    let this = composer.clone();
    let outside = on(&document(), "mousedown", move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Node>().ok());
        if !wrapper.contains(target.as_ref()) {
            close_dialog_menu(&this);
        }
    });
    let this = composer.clone();
    let chosen = on(&menu, "click", move |_| {
        // The composer's own listener, above, runs the row's tool.
        close_dialog_menu(&this);
    });
    DIALOG_MENU.set(Some(vec![escape, outside, chosen]));
}

/// Whether there was one to close.
pub fn close_dialog_menu(composer: &Composer) -> bool {
    let Some(listeners) = DIALOG_MENU.take() else { return false };
    set_timeout(move || drop(listeners), Duration::ZERO);
    let Some(menu) = dom::find::<Element>(composer.root(), "[role=menu]") else { return false };
    if let Some(more) = dom::find::<Element>(composer.root(), "[data-act=more]") {
        dom::set_attr(&more, "aria-expanded", Some("false"));
    }
    // A row with the focus is about to go; the dialog keeps it (Radix does the same).
    if menu.contains(document().active_element().as_deref()) {
        dom::focus(composer.root());
    }
    leave(menu);
    true
}

// ── Pictures ──

const ICON_XS: &str = "inline-flex shrink-0 items-center justify-center gap-2 whitespace-nowrap rounded-site border \
    border-transparent text-sm font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) \
    ease-[ease] disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 \
    aria-invalid:border-site-danger ";

fn pictures(composer: &Composer, slot: &Element) {
    let row = composer.surface() == Surface::Row;
    let html = composer.read(|post| strip(post, row));
    set_html(slot, &html);
    if row {
        alt_notice(composer);
    }
}

fn strip(post: &Post, row: bool) -> String {
    if post.pictures.is_empty() {
        return String::new();
    }
    let columns = if post.pictures.len() == 1 { "grid-cols-1" } else { "grid-cols-2" };
    let mut html = ["<div class=\"mt-2 grid gap-1 ", columns, "\">"].concat();
    for (at, Picture { url, alt }) in post.pictures.iter().enumerate() {
        let described = !compose::trim(alt).is_empty();
        let at = at.to_string();
        let name = if described {
            word("edit-alt-text-aria", "Edit image description")
        } else {
            word("add-alt-text-aria", "Add image description")
        };
        let title = if described {
            compose::trim(alt)
        } else {
            word("alt-text-title", "Describe this image for screen readers")
        };
        let tone = if described {
            "bg-site-accent text-site-accent-fg"
        } else {
            "bg-site-media-scrim-strong text-site-media-ink/90 hover:bg-site-media-scrim-hover"
        };
        let (pill, id) = if row {
            (
                "absolute bottom-1 left-1 rounded-full px-2 py-1 text-xs font-semibold leading-none transition-colors ",
                [" id=\"compose-image-alt-", &at, "\""].concat(),
            )
        } else {
            (
                "absolute bottom-1 start-1 rounded-full px-1.5 py-0.5 text-micro font-bold uppercase leading-none \
                 transition-colors ",
                String::new(),
            )
        };
        html.extend([r#"<div class="relative group"><img src=""#, &esc(url), r#"" alt=""#, &esc(compose::trim(alt))]);
        html.extend([r#"" loading="lazy" class="w-full rounded-site-sm object-cover max-h-48"><button type="button""#]);
        html.extend([&id, " data-act=\"image:alt-", &at, "\" aria-label=\"", &esc(name), "\" title=\"", &esc(title)]);
        html.extend(["\" class=\"", pill, tone, "\">", &esc(word("alt-badge", "Alt")), "</button>"]);
        let remove = |size: &str, classes: &str, label: &str, icon: &str| {
            [
                r#"<button data-slot="button" data-variant="ghost" data-size=""#,
                size,
                r#"" type="button" data-act="image:remove-"#,
                &at,
                r#"" class=""#,
                ICON_XS,
                classes,
                r#"" aria-label=""#,
                &esc(label),
                "\">",
                &markup(Icon::X, icon),
                "</button>",
            ]
            .concat()
        };
        if row {
            let button = remove(
                "icon-sm",
                "[&_svg:not([class*='size-'])]:size-4 hover:bg-site-bg-subtle size-9 pointer-coarse:size-11 absolute \
                 top-1 right-1 rounded-full bg-site-media-scrim-strong text-site-media-ink sm:size-auto sm:opacity-0 \
                 sm:group-hover:opacity-100 sm:group-focus-within:opacity-100",
                word("remove-image-aria", "Remove image"),
                "",
            );
            html.extend([r#"<span role="presentation" class="inline-flex">"#, &button, "</span></div>"]);
        } else {
            let button = remove(
                "icon-xs",
                "size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3 absolute top-1 end-1 rounded-full \
                 bg-site-media-scrim-strong text-site-media-ink hover:bg-site-media-scrim-hover sm:opacity-0 \
                 sm:group-hover:opacity-100 sm:group-focus-within:opacity-100",
                word("remove-image", "Remove image"),
                "",
            );
            html.extend([&button, "</div>"]);
        }
    }
    html.push_str("</div>");
    html
}

/// Shown while the member asks for descriptions and some picture has none (`AltTextNotice`).
fn alt_notice(composer: &Composer) {
    let Some(slot) = composer.slot("notice") else { return };
    let missing = if composer.requires_alt() { composer.read(Post::missing_alts) } else { Vec::new() };
    let Some(first) = missing.first() else { return set_html(&slot, "") };
    let t = use_t("f-feed-plus");
    let said = t.count(
        "alt-required",
        "Alt text is required: {{count}} image still needs a description.",
        "Alt text is required: {{count}} images still need a description.",
        missing.len(),
    );
    let html = [
        r#"<div role="status" class="mt-2 flex items-center gap-2 rounded-site-sm border border-site-warning/50 bg-site-warning/10 px-3 py-2 text-xs text-site-text">"#,
        &markup(Icon::ImageOff, "h-4 w-4 shrink-0 text-site-warning"),
        r#"<span class="min-w-0 flex-1">"#,
        &esc(&said),
        r#"</span><button data-slot="button" data-variant="ghost" data-size="sm" class=""#,
        button::GHOST_SM,
        r#"" data-act="image:alt-"#,
        &first.to_string(),
        r#""><span data-slot="button-label" class="contents">"#,
        &esc(t.s("alt-required-fix", "Describe it")),
        "</span></button></div>",
    ]
    .concat();
    set_html(&slot, &html);
}

/// Opens the description editor of one picture.
fn describe(composer: &Composer, at: usize) {
    let Some(picture) = composer.read(|p| p.pictures.get(at).cloned()) else { return };
    match composer.surface() {
        Surface::Dialog => super::dialog::describe(composer, at, &picture),
        Surface::Row => {
            let heading = esc(word("alt-text-heading", "Describe this image"));
            let close = [
                r#"<span role="presentation" class="inline-flex"><button data-slot="button" data-variant="ghost" data-size="icon-sm" class=""#,
                button::GHOST_ICON_SM,
                r#"" aria-label=""#,
                &esc(word("close", "Close")),
                r#"" data-act="close">"#,
                &markup(Icon::X, ""),
                "</button></span>",
            ]
            .concat();
            let html = [
                r#"<div class="mb-3 flex items-center justify-between"><h3 class="text-sm font-semibold text-site-text">"#,
                &heading,
                "</h3>",
                &close,
                "</div>",
                &alt_body(&picture, "alt-text-input", TEXTAREA, false),
            ]
            .concat();
            // Kept until the panel goes.
            let typing = Rc::new(Cell::new(None));
            let held = typing.clone();
            if let Some(panel) = overlay("max-w-md", &html, move || {
                let held = held.take();
                set_timeout(move || drop(held), Duration::ZERO);
            }) {
                typing.set(wire_alt(composer, at, &panel));
            }
        }
    }
}

const TEXTAREA: &str = "flex w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 text-base \
    sm:text-sm leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] \
    placeholder:text-site-text-muted aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50 \
    min-h-0 resize-none";

/// The editor under its heading: the help, the picture, the field, what is left and Done.
pub fn alt_body(picture: &Picture, id: &str, class: &str, described_by: bool) -> String {
    let help = if described_by { " id=\"compose-alt-help\" data-dialog-description" } else { "" };
    let slot = if described_by { "" } else { " data-slot=\"textarea\"" };
    [
        "<p",
        help,
        r#" class="mb-3 text-xs text-site-text-muted">"#,
        &esc(word(
            "alt-text-help",
            "Alt text lets people who use screen readers understand your image. Describe what's in it.",
        )),
        r#"</p><img src=""#,
        &esc(&picture.url),
        r#"" alt=""#,
        &esc(compose::trim(&picture.alt)),
        r#"" class="mb-3 max-h-40 w-full rounded-site-sm object-contain bg-site-surface"><label for=""#,
        id,
        r#"" class="sr-only">"#,
        &esc(word("alt-text-heading", "Describe this image")),
        "</label><textarea id=\"",
        id,
        "\"",
        slot,
        r#" data-autofocus rows="3" maxlength="1000" placeholder=""#,
        &esc(word("alt-text-placeholder", "e.g. A golden retriever running on a beach at sunset")),
        r#"" class=""#,
        class,
        "\">\n",
        &esc(&picture.alt),
        r#"</textarea><div class="mt-3 flex items-center justify-between"><span data-left class="text-xs font-mono text-site-text-muted">"#,
        &(MAX_ALT.saturating_sub(compose::length(&picture.alt))).to_string(),
        r#"</span><button data-slot="button" data-variant="default" data-size="sm" class=""#,
        button::DEFAULT_SM,
        r#"" data-act="close"><span data-slot="button-label" class="contents">"#,
        &esc(word("done", "Done")),
        "</span></button></div>",
    ]
    .concat()
}

pub fn wire_alt(composer: &Composer, at: usize, panel: &Element) -> Option<Listener> {
    let field: web_sys::HtmlTextAreaElement = dom::find(panel, "textarea")?;
    let _ = field.focus();
    let (composer, left, input) = (composer.clone(), dom::find::<Element>(panel, "[data-left]"), field.clone());
    Some(on(&field, "input", move |_| {
        let value = input.value();
        if let Some(left) = &left {
            left.set_text_content(Some(&MAX_ALT.saturating_sub(compose::length(&value)).to_string()));
        }
        composer.change(|post| {
            if let Some(picture) = post.pictures.get_mut(at) {
                picture.alt = value;
            }
        });
    }))
}

// ── Emoji, formatting help, save as draft ──

fn emoji(composer: &Composer, at: &Element) {
    // In the dialog the panel hangs off the three dots.
    let anchor = dom::find::<Element>(composer.root(), "[data-act=more]").unwrap_or_else(|| at.clone());
    let spec = Menu {
        role: "menu",
        label: word("emoji-picker-open", "Add emoji"),
        class: "p-0",
        side: Side::Bottom,
        align: Align::End,
        focus: false,
    };
    let popover = composer.menu();
    let Some(panel) = popover.open(&anchor, &spec, r#"<div data-no-twemoji="true"></div>"#) else { return };
    emoji_table::warm();
    let Some(host) = panel.first_element_child() else { return };
    let composer = composer.clone();
    let popover: Popover = popover.clone();
    leptos::task::spawn_local(async move {
        let insert = composer.clone();
        let pick: Rc<dyn Fn(String)> = Rc::new(move |emoji: String| insert.insert(&emoji));
        if let Ok(listeners) = lazy::emoji(host, pick).await {
            popover.listen(listeners);
        }
    });
}

fn cheat_sheet() {
    let code = |typed: &str, result: &str| {
        [
            r#"<tr class="border-t border-site-border"><td class="py-2 pr-3"><code class="rounded bg-site-surface px-1.5 py-0.5 text-xs text-site-text">"#,
            typed,
            r#"</code></td><td class="py-2 text-site-text">"#,
            result,
            "</td></tr>",
        ]
        .concat()
    };
    let marked =
        |open: &str, key: &str, english: &'static str, close: &str| [open, &esc(word(key, english)), close].concat();
    let head = |key: &str, english: &'static str| {
        [r#"<th class="pb-2 font-medium">"#, &esc(word(key, english)), "</th>"].concat()
    };
    let html = [
        r#"<div class="mb-3 flex items-center justify-between"><h3 class="flex items-center gap-2 text-sm font-semibold text-site-text">"#,
        &markup(Icon::Type, "h-4 w-4 text-site-text-muted"),
        &esc(word("cheatsheet-title", "Formatting cheat sheet")),
        r#"</h3><span role="presentation" class="inline-flex"><button data-slot="button" data-variant="ghost" data-size="icon-sm" class=""#,
        button::GHOST_ICON_SM,
        r#"" aria-label=""#,
        &esc(word("close", "Close")),
        r#"" data-act="close">"#,
        &markup(Icon::X, ""),
        r#"</button></span></div><table class="w-full text-left text-sm"><thead><tr class="text-xs font-medium text-site-text-muted">"#,
        &head("cheatsheet-col-type", "Type this"),
        &head("cheatsheet-col-result", "Result"),
        r#"</tr></thead><tbody class="align-top">"#,
        &code("**bold**", &marked(r#"<strong class="font-semibold">"#, "cheatsheet-bold", "bold", "</strong>")),
        &code("*italic*", &marked(r#"<em class="italic">"#, "cheatsheet-italic", "italic", "</em>")),
        &code("~~strike~~", &marked("<del>", "cheatsheet-strike", "strike", "</del>")),
        &code(
            "||spoiler||",
            &marked(
                r#"<span class="rounded bg-site-text/15 px-1 text-transparent [filter:blur(3px)]">"#,
                "cheatsheet-spoiler",
                "spoiler",
                "</span>",
            ),
        ),
        "</tbody></table>",
    ]
    .concat();
    overlay("max-w-sm", &html, || {});
}

/// Kept as a draft, or published `at` a time.
pub(super) fn save_draft(composer: &Composer, at: Option<String>) {
    composer.set_submitting(true);
    let mut body = composer.read(|p| p.body(false));
    if body.get("content").is_none() {
        body["content"] = "".into();
    }
    let timed = at.is_some();
    body["scheduledAt"] = at.map_or(serde_json::Value::Null, Into::into);
    let composer = composer.clone();
    leptos::task::spawn_local(async move {
        let json = [("content-type", "application/json")];
        let answer = api::raw("POST", "/api/scheduled", Some(body.to_string().into()), &json, Some(15_000)).await;
        composer.set_submitting(false);
        let said = match &answer {
            Ok(answer) if answer.ok() => {
                composer.reset(true);
                if timed {
                    word("scheduled-msg", "Scheduled").to_owned()
                } else {
                    word("saved-to-drafts-msg", "Saved to drafts").to_owned()
                }
            }
            _ => answer
                .ok()
                .and_then(|a| Some(a.body.get("error")?.as_str()?.to_owned()))
                .unwrap_or_else(|| word("could-not-save", "Could not save").to_owned()),
        };
        saved_note(&composer, &said);
    });
}

pub fn clear_saved(composer: &Composer) {
    if let Some(slot) = composer.slot("saved") {
        set_html(&slot, "");
    }
}

fn saved_note(composer: &Composer, said: &str) {
    let Some(slot) = composer.slot("saved") else { return };
    set_html(
        &slot,
        &[
            r#"<p class="mt-2 inline-flex items-center gap-1 text-xs text-site-accent">"#,
            &markup(Icon::Check, "h-3.5 w-3.5"),
            " ",
            &esc(said),
            "</p>",
        ]
        .concat(),
    );
    if said == word("saved-to-drafts-msg", "Saved to drafts") || said == word("scheduled-msg", "Scheduled") {
        set_timeout(move || set_html(&slot, ""), Duration::from_secs(3));
    }
}
