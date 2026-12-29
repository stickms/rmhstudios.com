//! What a post carries besides its words and pictures: the poll, audience, replies, content warning, take, unlock
//! price and schedule (`components/feed/compose/{PollEditor,PickerDialogs,ComposeChips,ComposeDialogs}.tsx`).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, HtmlInputElement};

use super::popover::overlay;
use super::tools::{Place, Tool, row_menu, save_draft, word};
use super::{Composer, Surface};
use crate::browser::dom::{self, Listener, esc, on};
use crate::calc::compose::{Attachment, Audience, Poll, Post, Replies};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button;

// ── Shared ──

/// Draws `slot` anew only when its shape (`key`) changed, so typing keeps the caret; the focus goes back to the
/// control with the same `data-k`.
pub(super) fn redraw(slot: &Element, key: &str, html: impl FnOnce() -> String) {
    if slot.get_attribute("data-key").unwrap_or_default() == key {
        return;
    }
    let held = document().active_element().filter(|a| slot.contains(Some(a))).and_then(|a| a.get_attribute("data-k"));
    let _ = slot.set_attribute("data-key", key);
    slot.set_inner_html(&if key.is_empty() { String::new() } else { html() });
    if let Some(held) = held
        && let Some(again) = dom::find::<HtmlElement>(slot, &["[data-k=\"", &held, "\"]"].concat())
    {
        let _ = again.focus();
    }
}

/// A field or choice of a tool: its `data-k` and what it now holds.
fn changed(event: &web_sys::Event) -> Option<(String, HtmlInputElement)> {
    // A `select` answers `value` as an input does.
    let input: HtmlInputElement = event.target()?.unchecked_into();
    let key = input.get_attribute("data-k")?;
    Some((key, input))
}

fn value(input: &HtmlInputElement) -> String {
    js_sys::Reflect::get(input, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default()
}

/// Listens once on the composer for what a tool's own fields say.
fn wire(composer: &Composer, slot: &Element, run: fn(&Composer, &str, &HtmlInputElement)) {
    if slot.has_attribute("data-wired") {
        return;
    }
    let _ = slot.set_attribute("data-wired", "");
    for name in ["input", "change"] {
        let (this, within) = (composer.clone(), slot.clone());
        composer.listen(name, move |event| {
            if let Some((key, input)) = changed(&event)
                && within.contains(Some(&input))
            {
                run(&this, &key, &input);
            }
        });
    }
}

const FIELD: &str = "surface-field text-site-text placeholder:text-site-text-muted text-sm rounded-site-sm px-3 py-2 \
    outline-none focus:border-site-accent transition-colors";
const CHECK: &str = "size-4 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5";
const SELECT: &str = "h-9 px-3 py-1 rounded-site border border-site-border bg-site-surface text-site-text text-base \
    sm:text-sm w-auto min-w-28 cursor-pointer";
const BUTTON: &str = "relative inline-flex shrink-0 items-center justify-center whitespace-nowrap rounded-site border \
    font-medium transition-[background-color,border-color,color,opacity] duration-(--m1) ease-[ease] \
    disabled:pointer-events-none disabled:opacity-45 [&_svg]:pointer-events-none [&_svg]:shrink-0 ";
const XS: &str = "h-7 gap-1 px-3 text-xs pointer-coarse:h-11 has-[>svg]:px-2 [&_svg:not([class*='size-'])]:size-3 ";

/// An icon button of one of the sizes, named by `label`.
pub(super) fn icon_button(act: &str, icon: Icon, label: &str, class: &str, drawn: &str) -> String {
    // The shared control's mark brings its styles, which want a positioned button; a plain one covers its row.
    let slot = if class.starts_with("relative") { r#" data-slot="button""# } else { "" };
    [
        r#"<button type="button""#,
        slot,
        r#" class=""#,
        class,
        r#"" data-act=""#,
        act,
        r#"" data-k=""#,
        act,
        r#"" aria-label=""#,
        &esc(label),
        "\">",
        &markup(icon, drawn),
        "</button>",
    ]
    .concat()
}

fn small_x(act: &str, label: &str) -> String {
    let class = [
        BUTTON,
        "border-transparent text-site-text hover:bg-site-bg-subtle size-7 pointer-coarse:size-11 [&_svg:not([class*='size-'])]:size-3",
    ];
    icon_button(act, Icon::X, label, &class.concat(), "")
}

fn text_input(key: &str, value: &str, name: &str, hint: &str, max: &str, class: &str) -> String {
    [
        r#"<input type="text" data-k=""#,
        key,
        r#"" aria-label=""#,
        &esc(name),
        r#"" placeholder=""#,
        &esc(hint),
        r#"" maxlength=""#,
        max,
        r#"" value=""#,
        &esc(value),
        r#"" class=""#,
        class,
        " ",
        FIELD,
        "\">",
    ]
    .concat()
}

// ── Poll ──

fn add_poll(composer: &Composer, arg: &str) {
    match arg.split_once('-') {
        Some(("remove", at)) => {
            if let Ok(at) = at.parse() {
                composer.change(|post| post.poll.remove(at));
            }
        }
        _ if arg == "quiz" => composer.change(|post| post.poll.set_quiz(!post.poll.quiz)),
        _ if arg == "add" => composer.change(|post| post.poll.options.push(String::new())),
        _ if arg == "close" => composer.change(|post| {
            post.attachment = Attachment::None;
            post.poll = Poll::default();
        }),
        _ => composer.change(|post| {
            post.attachment = Attachment::Poll;
            post.gif_url.clear();
            post.gif_alt.clear();
        }),
    }
}

pub(super) const POLL: Tool = Tool {
    id: "poll",
    group: 1,
    place: |c| (c.surface() == Surface::Row).then_some(Place::Both),
    icon: Icon::BarChart3,
    label: |_| word("menu-create-poll", "Create Poll"),
    enabled: |_| true,
    hint: None,
    checked: None,
    href: None,
    press: |c, arg, _| add_poll(c, arg),
    draw: Some(("poll", draw_poll)),
};

/// The dialog's menu row, which stands after the emoji one.
pub(super) const DIALOG_POLL: Tool = Tool {
    place: |c| (c.surface() == Surface::Dialog).then_some(Place::Menu),
    label: |_| word("create-poll", "Create Poll"),
    draw: None,
    ..POLL
};

fn typed_poll(composer: &Composer, key: &str, input: &HtmlInputElement) {
    let text = value(input);
    let number = key.split_once('-').and_then(|(_, n)| n.parse::<usize>().ok());
    composer.change(|post| {
        let poll = &mut post.poll;
        match key.split('-').next() {
            Some("question") => poll.question = text,
            Some("option") => {
                if let Some(option) = number.and_then(|n| poll.options.get_mut(n)) {
                    *option = text;
                }
            }
            Some("correct") => poll.correct = number,
            Some("why") => poll.explanation = text,
            Some("hours") => poll.hours = text.parse().unwrap_or(0),
            // A `change` follows the `input` of the same choice: the second must find nothing to do.
            Some("method") if poll.method() != text => poll.choose(&text),
            Some("multi") => poll.multi_select = input.checked(),
            _ => {}
        }
    });
}

fn draw_poll(composer: &Composer, slot: &Element) {
    wire(composer, slot, typed_poll);
    let dialog = composer.surface() == Surface::Dialog;
    composer.read(|post| {
        let poll = &post.poll;
        let shown = post.attachment == Attachment::Poll;
        let quiz = if poll.quiz { "q" } else { "" };
        let key = if shown { [&poll.options.len().to_string(), poll.method(), quiz].concat() } else { String::new() };
        redraw(slot, &key, || if dialog { dialog_poll(poll) } else { row_poll(poll) });
    });
}

fn option_rows(poll: &Poll, dialog: bool) -> String {
    let t = use_t("feed");
    let min = if poll.ranked { 3 } else { 2 };
    let mut html = String::from(r#"<div class="space-y-2">"#);
    for (at, option) in poll.options.iter().enumerate() {
        let (at_s, n) = (at.to_string(), (at + 1).to_string());
        html.push_str(r#"<div class="flex items-center gap-2">"#);
        if poll.quiz {
            let name = use_t("quiz-polls").count(
                "quiz-mark-correct",
                "Option {{count}} is the correct answer",
                "Option {{count}} is the correct answer",
                at + 1,
            );
            let on = if poll.correct == Some(at) { " checked" } else { "" };
            html.extend([r#"<input type="radio" name="cm-correct" data-slot="radio" data-k="correct-"#, &at_s]);
            html.extend(["\" aria-label=\"", &esc(&name), "\" class=\"", CHECK, " shrink-0\"", on, ">"]);
        }
        let hint = t.with("poll-option-placeholder", "Option {{index}}", &[("index", &n)]);
        let name = if dialog {
            t.with("field-poll-option", "Poll option {{index}}", &[("index", &n)])
        } else {
            t.count("poll-option-aria", "Poll option {{count}}", "Poll option {{count}}", at + 1)
        };
        html.push_str(&text_input(&["option-", &at_s].concat(), option, &name, &hint, "80", "flex-1"));
        if poll.options.len() > min {
            let act = ["poll:remove-", &at_s].concat();
            html.push_str(&if dialog {
                small_x(&act, t.s("remove-poll-option", "Remove option"))
            } else {
                let name = t.count("poll-remove-option", "Remove option {{count}}", "Remove option {{count}}", at + 1);
                let class = "p-2 rounded-full text-site-text-muted hover:text-site-danger hover:bg-site-danger/10 \
                    transition-colors";
                icon_button(&act, Icon::X, &name, class, "w-3.5 h-3.5")
            });
        }
        html.push_str("</div>");
    }
    html.push_str("</div>");
    if poll.options.len() < if poll.ranked { 6 } else { 4 } {
        let (words, more) = if dialog {
            (t.s("add-poll-option", "+ Add option"), "mt-2 text-site-accent")
        } else {
            (t.s("poll-add-option", "+ Add option"), "text-site-text")
        };
        html.extend([
            r#"<button type="button" data-slot="button" data-act="poll:add" data-k="poll:add" class=""#,
            BUTTON,
        ]);
        html.extend(["border-transparent hover:bg-site-bg-subtle ", XS, more, "\">", &esc(words), "</button>"]);
    }
    html
}

fn question(poll: &Poll, name: &str) -> String {
    let hint = word("poll-question-placeholder", "Ask a question…");
    text_input("question", &poll.question, name, hint, "200", "w-full mb-2")
}

/// The dialog's shorter editor (`ComposeModal.tsx`).
fn dialog_poll(poll: &Poll) -> String {
    let t = use_t("feed");
    let checked = if poll.multi_select { " checked" } else { "" };
    [
        r#"<div class="mt-2 border-s border-site-border ps-3 py-1"><div class="flex items-center justify-between mb-2"><span class="site-section-label">Poll</span>"#,
        &small_x("poll:close", t.s("remove-poll", "Remove poll")),
        "</div>",
        &question(poll, t.s("field-poll-question", "Poll question")),
        &option_rows(poll, true),
        r#"<label class="flex items-center gap-2 mt-3 cursor-pointer"><input type="checkbox" data-slot="checkbox" data-k="multi" class=""#,
        CHECK,
        "\"",
        checked,
        r#"><span class="text-xs text-site-text-muted">"#,
        &esc(t.s("allow-multiple-selections", "Allow multiple selections")),
        "</span></label></div>",
    ]
    .concat()
}

fn labelled_select(key: &str, label: &str, chosen: &str, options: &[(&str, &str)]) -> String {
    let mut html = [
        r#"<label class="mt-3 flex items-center gap-2"><span class="text-xs text-site-text-muted">"#,
        &esc(label),
        r#"</span><select data-slot="select" data-k=""#,
        key,
        r#"" class=""#,
        SELECT,
        "\">",
    ]
    .concat();
    for (value, words) in options {
        let on = if *value == chosen { " selected" } else { "" };
        html.extend(["<option value=\"", value, "\"", on, ">", &esc(words), "</option>"]);
    }
    html.push_str("</select></label>");
    html
}

fn row_poll(poll: &Poll) -> String {
    let (t, r, q) = (use_t("feed"), use_t("ranked-polls"), use_t("quiz-polls"));
    let method = poll.method();
    let blocked = method != "single";
    let (on, tone, thumb) = if poll.quiz {
        ("true", "bg-site-accent in-[.site-shell]:bg-site-text", "translate-x-6 rtl:-translate-x-6")
    } else {
        ("false", "bg-site-border", "translate-x-0")
    };
    let (off, pointer) = if blocked { (" disabled", "cursor-not-allowed opacity-50") } else { ("", "cursor-pointer") };
    let switch = [
        r#"<div class="mt-3 flex flex-wrap items-center gap-2"><span class="inline-flex shrink-0"><button type="button" role="switch" data-slot="switch" data-act="poll:quiz" data-k="poll:quiz" aria-labelledby="cm-quiz" aria-checked=""#,
        on,
        "\"",
        off,
        r#" class="relative block h-5 w-11 shrink-0 rounded-full transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] "#,
        tone,
        " ",
        pointer,
        r#""><span aria-hidden="true" class="absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none "#,
        thumb,
        r#""></span></button></span><span id="cm-quiz" class="text-xs text-site-text-muted">"#,
        &esc(q.s("quiz-switch-label", "Quiz")),
        "</span>",
    ]
    .concat();
    let mut html = [
        r#"<div class="mt-2 py-3"><div class="flex items-center justify-between mb-2"><span class="text-xs font-semibold text-site-text-muted">"#,
        &esc(t.s("poll-heading", "Poll")),
        "</span>",
        &icon_button(
            "poll:close",
            Icon::X,
            t.s("remove-poll", "Remove poll"),
            "p-2 rounded-full text-site-text-muted hover:text-site-text hover:bg-site-surface-hover transition-colors",
            "w-3.5 h-3.5",
        ),
        "</div>",
        &question(poll, t.s("poll-question-aria", "Poll question")),
        &option_rows(poll, false),
        &labelled_select(
            "method",
            r.s("poll-method-label", "Poll type"),
            method,
            &[
                ("single", r.s("poll-method-single", "Pick one")),
                ("multi", r.s("poll-method-multi", "Pick any")),
                ("ranked", r.s("poll-method-ranked", "Rank")),
            ],
        ),
    ]
    .concat();
    if poll.ranked {
        html.extend([r#"<p class="t-meta mt-1">"#, &esc(r.s("poll-ranked-hint", "Voters rank the options and the winner is counted when the poll ends. Needs 3 to 6 options and a length.")), "</p>"]);
    }
    html.push_str(&switch);
    if blocked {
        html.extend([
            r#"<span class="t-meta">"#,
            &esc(q.s("quiz-blocked-reason", "A quiz is pick one only. Switch the poll type to Pick one.")),
            "</span>",
        ]);
    }
    html.push_str("</div>");
    if poll.quiz {
        html.extend([
            r#"<div class="mt-2"><p class="t-meta">"#,
            &esc(q.s("quiz-editor-hint", "Mark the correct answer. Nobody sees it until they answer or the poll ends.")),
            r#"</p><label for="cm-why" class="t-label mt-2 block">"#,
            &esc(q.s("quiz-explanation-label", "Explanation")),
            "</label>",
            &text_input(
                "why",
                &poll.explanation,
                q.s("quiz-explanation-label", "Explanation"),
                q.s("quiz-explanation-placeholder", "Why it is right. Optional"),
                "280",
                "w-full",
            )
            .replacen("data-k", r#"id="cm-why" data-k"#, 1),
            "</div>",
        ]);
    }
    let hours = [
        ("0", t.s("poll-duration-no-limit", "No limit")),
        ("1", t.s("poll-duration-1h", "1 hour")),
        ("6", t.s("poll-duration-6h", "6 hours")),
        ("24", t.s("poll-duration-1d", "1 day")),
        ("72", t.s("poll-duration-3d", "3 days")),
        ("168", t.s("poll-duration-1w", "1 week")),
    ];
    let from = usize::from(poll.ranked);
    let chosen = poll.hours.to_string();
    html.push_str(&labelled_select("hours", t.s("poll-length-label", "Poll length"), &chosen, &hours[from..]));
    html.push_str("</div>");
    html
}

// ── Audience and replies ──

fn audiences() -> [(Audience, Icon, &'static str); 4] {
    [
        (Audience::Public, Icon::Globe, word("audience-everyone", "Everyone")),
        (Audience::Followers, Icon::Users, word("audience-followers", "Followers")),
        (Audience::Circle, Icon::Star, word("audience-circle", "Close friends")),
        (Audience::Private, Icon::Lock, word("audience-only-me", "Only me")),
    ]
}

fn replies() -> [(Replies, Icon, &'static str, &'static str); 3] {
    [
        (
            Replies::Everyone,
            Icon::Globe,
            word("reply-everyone", "Everyone can reply"),
            word("reply-everyone-short", "Everyone"),
        ),
        (
            Replies::Following,
            Icon::Users,
            word("reply-following", "Accounts you follow"),
            word("reply-following-short", "Following"),
        ),
        (
            Replies::Mentioned,
            Icon::AtSign,
            word("reply-mentioned", "Only accounts you mention"),
            word("reply-mentioned-short", "Mentioned"),
        ),
    ]
}

/// A short list over the page; choosing closes it (`OptionPicker`).
fn picker(heading: &str, rows: &[(Icon, &str, bool)], choose: impl Fn(usize) + 'static) {
    let chosen = rows.iter().find(|r| r.2).map_or(Icon::Globe, |r| r.0);
    let mut html = [
        r#"<div class="-m-2"><div class="mb-1 flex items-center justify-between px-3 pt-1"><h3 class="flex items-center gap-2 text-sm font-semibold text-site-text">"#,
        &markup(chosen, "h-4 w-4 text-site-text-muted"),
        &esc(heading),
        "</h3>",
        &icon_button("close", Icon::X, word("close", "Close"), button::GHOST_ICON_SM, ""),
        r#"</div><div role="listbox" class="py-1">"#,
    ]
    .concat();
    for (at, (icon, label, on)) in rows.iter().enumerate() {
        let (selected, tone) = if *on { ("true", "text-site-accent") } else { ("false", "text-site-text") };
        html.extend([r#"<button type="button" role="option" data-act="close" data-v=""#, &at.to_string()]);
        html.extend(["\" aria-selected=\"", selected, "\" class=\"flex items-center gap-2 w-full rounded-site-sm px-3 py-2 text-sm transition-colors hover:bg-site-surface-hover ", tone, "\">"]);
        html.extend([
            &markup(*icon, "w-4 h-4 text-site-text-muted"),
            r#"<span class="flex-1 text-left">"#,
            &esc(label),
            "</span>",
        ]);
        if *on {
            html.push_str(&markup(Icon::Check, "w-4 h-4"));
        }
        html.push_str("</button>");
    }
    html.push_str("</div></div>");
    let held = Rc::new(Cell::new(None::<Listener>));
    let drop_later = held.clone();
    let Some(panel) = overlay("max-w-xs", &html, move || {
        let held = drop_later.take();
        set_timeout(move || drop(held), Duration::ZERO);
    }) else {
        return;
    };
    if let Some(first) = dom::find::<HtmlElement>(&panel, "[aria-selected=true]") {
        let _ = first.focus();
    }
    held.set(Some(on(&panel, "click", move |event| {
        let option = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-v]").ok()?);
        if let Some(at) = option.and_then(|o| o.get_attribute("data-v")?.parse().ok()) {
            choose(at);
        }
    })));
}

pub(super) const AUDIENCE: Tool = Tool {
    id: "audience",
    group: 0,
    place: row_menu,
    icon: Icon::Globe,
    label: |_| word("menu-audience", "Visibility"),
    enabled: |_| true,
    hint: Some(|c| {
        let now = c.read(|p| p.audience);
        audiences().iter().find(|a| a.0 == now).map_or("", |a| a.2)
    }),
    checked: None,
    href: None,
    press: |c, _, _| {
        let now = c.read(|p| p.audience);
        let rows = audiences().map(|(v, icon, label)| (icon, label, v == now));
        let this = c.clone();
        picker(word("audience-group-label", "Who can see this post"), &rows, move |at| {
            if let Some(chosen) = audiences().get(at) {
                this.change(|post| post.audience = chosen.0);
            }
        });
    },
    draw: None,
};

pub(super) const REPLIES: Tool = Tool {
    id: "replies",
    icon: Icon::Globe,
    label: |_| word("menu-reply-control", "Replies"),
    hint: Some(|c| {
        let now = c.read(|p| p.replies);
        replies().iter().find(|r| r.0 == now).map_or("", |r| r.3)
    }),
    press: |c, _, _| {
        let now = c.read(|p| p.replies);
        let rows = replies().map(|(v, icon, label, _)| (icon, label, v == now));
        let this = c.clone();
        picker(word("reply-control-heading", "Who can reply?"), &rows, move |at| {
            if let Some(chosen) = replies().get(at) {
                this.change(|post| post.replies = chosen.0);
            }
        });
    },
    ..AUDIENCE
};

// ── Content warning, take, price: the chips ──

pub(super) const WARNING: Tool = Tool {
    id: "warning",
    group: 0,
    place: row_menu,
    icon: Icon::AlertTriangle,
    label: |_| word("menu-content-warning", "Content warning"),
    enabled: |_| true,
    hint: None,
    checked: Some(|c| c.read(|p| p.sensitive)),
    href: None,
    press: |c, arg, _| {
        c.change(|post| {
            post.sensitive = arg != "off" && !post.sensitive;
            if arg == "off" {
                post.warning.clear();
            }
        })
    },
    draw: Some(("chips", chips)),
};

pub(super) const TAKE: Tool = Tool {
    id: "take",
    icon: Icon::Scale,
    label: |_| use_t("f-feed-plus").s("take-menu", "Mark as a take"),
    checked: Some(|c| c.read(|p| p.take)),
    press: |c, _, _| c.change(|post| post.take = !post.take),
    draw: None,
    ..WARNING
};

pub(super) const PRICE: Tool = Tool {
    id: "price",
    group: 1,
    icon: Icon::Coins,
    label: |_| word("menu-set-unlock-price", "Set unlock price"),
    checked: None,
    press: |c, _, _| price(c),
    draw: None,
    ..WARNING
};

fn typed_chip(composer: &Composer, key: &str, input: &HtmlInputElement) {
    if key == "warning" {
        let reason = value(input).replace(['\r', '\n'], " ");
        composer.change(|post| post.warning = reason);
    }
}

fn pill(act: &str, inner: &str) -> String {
    [
        r#"<button type="button" data-slot="button" data-variant="default" data-size="xs" data-act=""#,
        act,
        r#"" data-k=""#,
        act,
        r#"" class=""#,
        BUTTON,
        "border-site-border bg-site-surface text-site-text hover:bg-site-bg-subtle ",
        XS,
        "rounded-full\">",
        inner,
        "</button>",
    ]
    .concat()
}

const CHIP_ROW: &str = r#"<div class="mt-2 flex flex-wrap items-center gap-2">"#;

fn warned(post: &Post) -> String {
    let reason = post.warning.trim();
    let t = use_t("content-warnings");
    if reason.is_empty() {
        word("mark-sensitive-short", "CW").to_owned()
    } else {
        t.with("pill-with-reason", "CW: {{reason}}", &[("reason", &reason)]).into_owned()
    }
}

fn chips(composer: &Composer, slot: &Element) {
    wire(composer, slot, typed_chip);
    composer.read(|post| {
        let price = post.price();
        let key = if price == 0 && !post.sensitive && !post.take {
            String::new()
        } else {
            [price.to_string().as_str(), if post.sensitive { "w" } else { "" }, if post.take { "t" } else { "" }].concat()
        };
        redraw(slot, &key, || {
            let mut html = String::new();
            if price > 0 {
                let n = price.to_string();
                let said = use_t("feed").count("unlock-price-pill", "Locked · {{price}} coin", "Locked · {{price}} coins", price as usize);
                let said = said.replace("{{price}}", &n);
                html.extend([CHIP_ROW, &pill("price", &[&markup(Icon::Lock, "h-3.5 w-3.5"), "<span>", &esc(&said), "</span>"].concat()), "</div>"]);
            }
            if post.sensitive {
                let t = use_t("content-warnings");
                let inner = [
                    &markup(Icon::AlertTriangle, "h-3.5 w-3.5"),
                    r#"<span data-warned class="max-w-[16rem] truncate"></span>"#,
                    &markup(Icon::X, "h-3 w-3"),
                ]
                .concat();
                let label = esc(t.s("reason-label", "What is it for?"));
                html.extend([CHIP_ROW, &pill("warning:off", &inner)]);
                html.extend([
                    r#"<label for="cm-warning" class="sr-only">"#,
                    &label,
                    r#"</label><input type="text" id="cm-warning" data-slot="input" data-k="warning" maxlength="100" placeholder=""#,
                    &esc(t.s("reason-placeholder", "What is it for? Optional")),
                    r#"" value=""#,
                    &esc(&post.warning),
                    r#"" class="flex h-10 rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted min-w-0 flex-1"></div>"#,
                ]);
            }
            if post.take {
                let t = use_t("f-feed-plus");
                let inner = [
                    &markup(Icon::Scale, "h-3.5 w-3.5"),
                    "<span>",
                    &esc(t.s("take-chip", "Take")),
                    "</span>",
                    &markup(Icon::X, "h-3 w-3"),
                    r#"<span class="sr-only">"#,
                    &esc(t.s("take-chip-remove", "Remove take")),
                    "</span>",
                ]
                .concat();
                html.extend([CHIP_ROW, &pill("take", &inner), "</div>"]);
            }
            html
        });
        if let Some(said) = dom::find::<Element>(slot, "[data-warned]") {
            said.set_text_content(Some(&warned(post)));
        }
    });
}

fn price(composer: &Composer) {
    let now = composer.read(|p| p.price.clone());
    let html = [
        r#"<div class="mb-3 flex items-center justify-between"><h3 class="flex items-center gap-2 text-sm font-semibold text-site-text">"#,
        &markup(Icon::Lock, "h-4 w-4 text-site-text-muted"),
        &esc(word("unlock-price-label", "Unlock price")),
        "</h3>",
        &icon_button("close", Icon::X, word("close", "Close"), button::GHOST_ICON_SM, ""),
        r#"</div><p class="mb-3 text-xs text-site-text-muted">"#,
        &esc(word("unlock-price-help", "Charge coins to unlock this post. Leave empty to keep it free.")),
        r#"</p><div class="flex items-center gap-2 py-2">"#,
        &markup(Icon::Coins, "h-4 w-4 text-site-text-muted"),
        r#"<input type="number" inputmode="numeric" min="0" data-slot="input" value=""#,
        &esc(&now),
        r#"" placeholder=""#,
        &esc(word("unlock-price-placeholder", "free")),
        r#"" aria-label=""#,
        &esc(word("unlock-price-aria", "Coins required to unlock this post")),
        r#"" class="flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm text-site-text placeholder:text-site-text-muted"></div><div class="mt-3 flex items-center justify-end gap-2"><button type="button" data-act="close" data-free class=""#,
        button::GHOST_SM,
        "\">",
        &esc(word("unlock-price-clear", "Make free")),
        r#"</button><button type="button" data-act="close" class=""#,
        button::DEFAULT_SM,
        "\">",
        &esc(word("done", "Done")),
        "</button></div>",
    ]
    .concat();
    let held = Rc::new(Cell::new(None::<[Listener; 3]>));
    let drop_later = held.clone();
    let Some(panel) = overlay("max-w-xs", &html, move || {
        let held = drop_later.take();
        set_timeout(move || drop(held), Duration::ZERO);
    }) else {
        return;
    };
    let Some(field) = dom::find::<HtmlInputElement>(&panel, "input") else { return };
    let _ = field.focus();
    let (this, typed) = (composer.clone(), field.clone());
    let input = on(&field, "input", move |_| {
        let price = typed.value();
        this.change(|post| post.price = price);
    });
    let done = dom::find::<HtmlElement>(&panel, "[data-act=close].relative, [data-act=close]:last-child");
    let enter = on(&field, "keydown", move |event| {
        if event.unchecked_ref::<web_sys::KeyboardEvent>().key() == "Enter"
            && let Some(done) = &done
        {
            event.prevent_default();
            done.click();
        }
    });
    let this = composer.clone();
    let free = on(&panel, "click", move |event| {
        let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        if target.is_some_and(|t| t.closest("[data-free]").ok().flatten().is_some()) {
            this.change(|post| post.price.clear());
        }
    });
    held.set(Some([input, enter, free]));
}

// ── Schedule ──

/// The open control's value is kept on the composer as `data-schedule`.
const AT: &str = "data-schedule";

pub(super) const SCHEDULE: Tool = Tool {
    id: "schedule",
    group: 2,
    icon: Icon::CalendarClock,
    label: |_| word("menu-schedule", "Schedule…"),
    enabled: Composer::can_submit,
    checked: None,
    press: |c, arg, _| match arg {
        "go" => {
            let at = c.root().get_attribute(AT).and_then(|v| instant(&v));
            if let Some(at) = at.filter(|&at| at > js_sys::Date::now()) {
                let at = js_sys::Date::new(&at.into()).to_iso_string();
                save_draft(c, Some(at.into()));
            }
        }
        "close" => {
            let _ = c.root().remove_attribute(AT);
            c.change(|_| {});
        }
        _ => {
            let _ = c.root().set_attribute(AT, "");
            c.change(|_| {});
        }
    },
    draw: Some(("schedule", schedule)),
    ..WARNING
};

/// A `datetime-local` value as a time, read in the reader's zone.
pub(super) fn instant(value: &str) -> Option<f64> {
    let at = js_sys::Date::new(&value.into()).get_time();
    (!value.is_empty() && at.is_finite()).then_some(at)
}

fn typed_at(composer: &Composer, key: &str, input: &HtmlInputElement) {
    if key == "at" {
        let _ = composer.root().set_attribute(AT, &input.value());
        composer.change(|_| {});
    }
}

fn zone() -> Option<String> {
    let format = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new());
    js_sys::Reflect::get(&format.resolved_options(), &"timeZone".into()).ok()?.as_string()
}

fn schedule(composer: &Composer, slot: &Element) {
    wire(composer, slot, typed_at);
    let value = composer.root().get_attribute(AT);
    let t = use_t("c-ui");
    redraw(slot, if value.is_some() { "open" } else { "" }, || {
        let now = js_sys::Date::new_0();
        let local = js_sys::Date::new(&(now.get_time() - now.get_timezone_offset() * 60_000.0).into());
        let min: String = String::from(local.to_iso_string()).chars().take(16).collect();
        let zoned = zone().map_or_else(String::new, |zone| {
            let said = t.with("schedule-timezone", "Times in {{zone}}", &[("zone", &zone)]);
            [r#"<span class="text-xs text-site-text-muted" title=""#, &esc(&zone), "\">", &esc(&said), "</span>"]
                .concat()
        });
        [
            r#"<div data-slot="schedule-control" class="surface-field flex flex-wrap items-center gap-2 px-3 py-2 mt-2">"#,
            &markup(Icon::CalendarClock, "size-4 shrink-0 text-site-text-muted"),
            r#"<label for="schedule-at" class="text-xs text-site-text-muted">"#,
            &esc(t.s("schedule-publish-at", "Publish at")),
            r#"</label><input id="schedule-at" type="datetime-local" data-k="at" min=""#,
            &min,
            r#"" class="rounded-site-sm surface-field px-2 py-1 text-xs text-site-text outline-none transition-colors focus:border-site-accent">"#,
            &zoned,
            r#"<button type="button" data-slot="button" data-act="schedule:go" data-k="schedule:go" class=""#,
            button::DEFAULT_SM,
            "\">",
            &esc(t.s("schedule-button", "Schedule")),
            "</button>",
            &small_x("schedule:close", t.s("cancel-scheduling", "Cancel scheduling")),
            r#"<p role="status" hidden class="basis-full text-xs text-site-danger">"#,
            &esc(t.s("schedule-past-error", "Pick a time in the future.")),
            "</p></div>",
        ]
        .concat()
    });
    let at = value.as_deref().and_then(instant);
    let past = at.is_some_and(|at| at <= js_sys::Date::now());
    if let Some(go) = dom::find::<Element>(slot, "[data-k=\"schedule:go\"]") {
        let off = !composer.can_submit() || composer.submitting() || at.is_none() || past;
        dom::set_attr(&go, "disabled", off.then_some(""));
    }
    if let Some(said) = dom::find::<Element>(slot, "[role=status]") {
        dom::set_attr(&said, "hidden", (!past).then_some(""));
    }
}
