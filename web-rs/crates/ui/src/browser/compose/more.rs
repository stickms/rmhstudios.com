//! The row composer's later options: a runnable code snippet, auto-delete, a series and a time capsule
//! (`components/code-embed/CodeEmbedCompose.tsx`, `components/posts-plus/{PostsPlusCompose,PostsPlusPanels}.tsx`), and
//! posting a long draft as a thread (`components/feed/ThreadPostPanel.tsx`).

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement, HtmlTextAreaElement};

use super::extras::instant;
use super::tools::{Tool, row_menu};
use super::{Composer, Surface, posted, set_html};
use crate::browser::api::{self, ApiError};
use crate::browser::dom::{self, esc};
use crate::calc::compose::Post;
use crate::calc::thread;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button;

/// The server's words for what it refused on purpose, else `fallback`.
pub(super) fn why(error: ApiError, fallback: &str) -> String {
    match error.message {
        Some(said) if (400..500).contains(&error.status) && !said.is_empty() => said,
        _ => fallback.to_owned(),
    }
}

/// A button's label as React wraps it, so that its gap and its spinner sit the same.
fn label(text: &str) -> String {
    [r#"<span data-slot="button-label" class="contents">"#, &esc(text), "</span>"].concat()
}

fn button_html(classes: &str, attrs: &str, inner: &str) -> String {
    [r#"<button data-slot="button" class=""#, classes, "\" ", attrs, ">", inner, "</button>"].concat()
}

fn head(title: &str, hint: &str) -> String {
    [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(title),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(hint),
        "</p></div>",
    ]
    .concat()
}

// ── Menu rows and chips ──

/// These rows are plain buttons in React, not the menu's own items.
pub const OWN_ROWS: [&str; 4] = ["code", "expiry", "series", "capsule"];

fn chosen(post: &Post, id: &str) -> bool {
    post.fields.contains_key(match id {
        "code" => "codeEmbed",
        "expiry" => "ttl",
        "series" => "seriesId",
        _ => return false,
    })
}

pub fn row(composer: &Composer, tool: &Tool) -> String {
    let on = composer.read(|p| chosen(p, tool.id));
    let pressed = match tool.id {
        "expiry" | "series" if on => r#" aria-pressed="true""#,
        "expiry" | "series" => r#" aria-pressed="false""#,
        _ => "",
    };
    let tone = if on { "w-4 h-4 text-site-accent" } else { "w-4 h-4 text-site-text-muted" };
    let check = if on { markup(Icon::Check, "w-4 h-4 text-site-accent") } else { String::new() };
    [
        r#"<button type="button" data-act=""#,
        tool.id,
        "\"",
        pressed,
        r#" class="flex items-center gap-2 w-full px-3 py-2 text-sm text-site-text hover:bg-site-surface-hover transition-colors">"#,
        &markup(tool.icon, tone),
        r#"<span class="flex-1 text-left">"#,
        &esc((tool.label)(composer)),
        "</span>",
        &check,
        "</button>",
    ]
    .concat()
}

pub const CODE: Tool = Tool {
    id: "code",
    group: 0,
    place: row_menu,
    icon: Icon::Code2,
    label: |_| use_t("f-creative").s("embed-menu", "Runnable code snippet"),
    enabled: |_| true,
    hint: None,
    checked: None,
    href: None,
    press: |c, arg, _| match arg {
        "off" => c.change(|post| {
            post.fields.remove("codeEmbed");
            post.carries = false;
        }),
        _ => code(c),
    },
    draw: Some(("extra", chips)),
};

pub const EXPIRY: Tool = Tool {
    id: "expiry",
    icon: Icon::Hourglass,
    label: |_| use_t("f-posts-plus").s("menu-expiry", "Auto-delete after\u{2026}"),
    press: |c, arg, _| match arg {
        "off" => c.change(|post| {
            post.fields.remove("ttl");
        }),
        _ => expiry(c),
    },
    draw: None,
    ..CODE
};

pub const SERIES: Tool = Tool {
    id: "series",
    icon: Icon::BookOpen,
    label: |_| use_t("f-posts-plus").s("menu-series", "Add to a series\u{2026}"),
    press: |c, arg, _| match arg {
        "off" => c.change(|post| set_series(post, None)),
        _ => series(c),
    },
    draw: None,
    ..CODE
};

pub const CAPSULE: Tool = Tool {
    id: "capsule",
    icon: Icon::Package,
    label: |_| use_t("f-posts-plus").s("menu-capsule", "Seal as a time capsule\u{2026}"),
    press: |c, _, _| capsule(c),
    draw: Some(("thread", thread_offer)),
    ..CODE
};

const TTLS: [&str; 3] = ["1h", "24h", "7d"];

fn ttl_label(ttl: &str) -> &'static str {
    let t = use_t("f-posts-plus");
    match ttl {
        "1h" => t.s("ttl-1h", "1 hour"),
        "24h" => t.s("ttl-24h", "24 hours"),
        _ => t.s("ttl-7d", "7 days"),
    }
}

fn chip(act: &str, icon: Icon, text: &str, remove: &str) -> String {
    button_html(
        &[button::DEFAULT_SM, " rounded-full h-7 px-3 text-xs gap-1 pointer-coarse:h-11"].concat(),
        &["type=\"button\" data-variant=\"default\" data-size=\"xs\" data-act=\"", act, "\""].concat(),
        &[
            &markup(icon, "h-3.5 w-3.5 shrink-0"),
            r#"<span class="truncate">"#,
            &esc(text),
            "</span>",
            &markup(Icon::X, "h-3 w-3 shrink-0"),
            r#"<span class="sr-only">"#,
            &esc(remove),
            "</span>",
        ]
        .concat(),
    )
}

fn chips(composer: &Composer, slot: &Element) {
    let html = composer.read(|post| {
        let mut html = String::new();
        let row =
            |chips: String| [r#"<div class="mt-2 flex flex-wrap items-center gap-2">"#, &chips, "</div>"].concat();
        if post.fields.contains_key("codeEmbed") {
            let t = use_t("f-creative");
            html.push_str(&row(chip(
                "code:off",
                Icon::Code2,
                t.s("embed-chip", "Code snippet"),
                t.s("embed-chip-remove", "Remove snippet"),
            )));
        }
        let ttl = post.fields.get("ttl").and_then(Value::as_str);
        let in_series = post.fields.contains_key("seriesId");
        if ttl.is_some() || in_series {
            let t = use_t("f-posts-plus");
            let mut both = String::new();
            if let Some(ttl) = ttl {
                let text = t.with("chip-expiry", "Deletes in {{after}}", &[("after", &ttl_label(ttl))]);
                both.push_str(&chip(
                    "expiry:off",
                    Icon::Hourglass,
                    &text,
                    t.s("chip-expiry-remove", "Remove auto-delete"),
                ));
            }
            if in_series {
                let text = t.with("chip-series", "Series: {{title}}", &[("title", &post.series)]);
                both.push_str(&chip(
                    "series:off",
                    Icon::BookOpen,
                    &text,
                    t.s("chip-series-remove", "Remove from series"),
                ));
            }
            html.push_str(&row(both));
        }
        html
    });
    set_html(slot, &html);
}

// ── Code snippet ──

const AREA: &str = "flex min-h-28 w-full rounded-site border border-site-border bg-site-surface px-3 py-2.5 sm:text-sm \
    leading-relaxed text-site-text transition-[border-color] duration-(--m1) ease-[ease] \
    placeholder:text-site-text-muted surface-field mt-1 h-24 font-mono text-xs";

const FIELD_MAX: &str = "10000";
const TOTAL_MAX: usize = 24_000;

fn code(composer: &Composer) {
    let t = use_t("f-creative");
    let held = composer.read(|p| p.fields.get("codeEmbed").cloned()).unwrap_or_default();
    let mut fields = String::new();
    for (key, name) in
        [("html", t.s("embed-html", "HTML")), ("css", t.s("embed-css", "CSS")), ("js", t.s("embed-js", "JavaScript"))]
    {
        fields.extend([r#"<label class="block text-xs font-medium text-site-text-muted">"#, &esc(name)]);
        fields.extend([
            r#"<textarea data-slot="textarea" data-k=""#,
            key,
            r#"" spellcheck="false" maxlength=""#,
            FIELD_MAX,
        ]);
        fields.extend([
            "\" class=\"",
            AREA,
            "\">\n",
            &esc(held[key].as_str().unwrap_or_default()),
            "</textarea></label>",
        ]);
    }
    let html = [
        head(
            t.s("embed-title", "Runnable code snippet"),
            t.s(
                "embed-hint",
                "Readers press Run to see it. It runs in a sandbox with no network access and never runs by itself.",
            ),
        ),
        [r#"<div class="space-y-3">"#, &fields, r#"<p data-size></p></div><div class=""#, dialog::FOOTER, "\">"]
            .concat(),
        button_html(
            button::GHOST,
            r#"type="button" data-variant="ghost" data-act="dismiss""#,
            &label(t.s("embed-cancel", "Cancel")),
        ),
        button_html(
            button::DEFAULT,
            r#"type="button" data-variant="default" data-attach"#,
            &label(t.s("embed-attach", "Attach")),
        ),
        "</div>".into(),
    ]
    .concat();
    let Some(panel) = Dialog::open(Look::new(dialog::XL), &html, || {}) else { return };
    let read = |content: &Element| -> (Value, usize) {
        let mut embed = json!({});
        let mut total = 0;
        for area in dom::all::<HtmlTextAreaElement>(content, "textarea") {
            let value = area.value();
            total += value.encode_utf16().count();
            if let Some(key) = area.get_attribute("data-k") {
                embed[key] = value.into();
            }
        }
        (embed, total)
    };
    let count = move |content: &Element| {
        let (_, total) = read(content);
        let valid = total > 0 && total <= TOTAL_MAX;
        if let Some(line) = dom::find::<Element>(content, "[data-size]") {
            let tone = if valid || total == 0 { "text-xs text-site-text-muted" } else { "text-xs text-site-danger" };
            line.set_class_name(tone);
            let said = use_t("f-creative").count(
                "embed-size",
                "{{used}} of {{max}} character",
                "{{used}} of {{max}} characters",
                TOTAL_MAX,
            );
            line.set_text_content(Some(
                &said.replace("{{used}}", &total.to_string()).replace("{{max}}", &TOTAL_MAX.to_string()),
            ));
        }
        if let Some(attach) = dom::find::<Element>(content, "[data-attach]") {
            dom::set_attr(&attach, "disabled", (!valid).then_some(""));
        }
    };
    count(panel.content());
    panel.on("input", move |content, _| count(content));
    let (this, done) = (composer.clone(), panel.clone());
    panel.on("click", move |content, event| {
        let pressed = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("[data-attach]").ok()?);
        if pressed.is_some() {
            let (embed, _) = read(content);
            this.change(|post| {
                post.fields.insert("codeEmbed".into(), embed);
                post.carries = true;
            });
            done.close();
        }
    });
}

// ── Auto-delete and series ──

/// One row of a list to choose from.
fn option(value: &str, on: bool, inner: &str) -> String {
    let (selected, tone) = if on { ("true", "text-site-accent") } else { ("false", "text-site-text") };
    let check = if on { markup(Icon::Check, "h-4 w-4") } else { String::new() };
    [
        r#"<button type="button" role="option" data-v=""#,
        &esc(value),
        r#"" aria-selected=""#,
        selected,
        r#"" class="flex w-full items-center gap-2 rounded-site-sm px-3 py-2 text-sm transition-colors hover:bg-site-surface-hover "#,
        tone,
        "\">",
        inner,
        &check,
        "</button>",
    ]
    .concat()
}

fn name_of(event: &web_sys::Event) -> Option<String> {
    event.target()?.dyn_into::<Element>().ok()?.closest("[data-v]").ok()??.get_attribute("data-v")
}

fn plain(text: &str) -> String {
    [r#"<span class="flex-1 text-left">"#, &esc(text), "</span>"].concat()
}

fn expiry(composer: &Composer) {
    let t = use_t("f-posts-plus");
    let now = composer.read(|p| p.fields.get("ttl").and_then(Value::as_str).map(str::to_owned));
    let title = t.s("ttl-title", "Auto-delete this post");
    let mut rows = option("", now.is_none(), &plain(t.s("ttl-never", "Keep it")));
    for ttl in TTLS {
        rows.push_str(&option(ttl, now.as_deref() == Some(ttl), &plain(ttl_label(ttl))));
    }
    let html = [
        head(title, t.s("ttl-hint", "The post disappears after the time you pick. It lands in your recycle bin, where you can bring it back.")),
        [r#"<div role="listbox" aria-label=""#, &esc(title), "\">", &rows, "</div>"].concat(),
    ]
    .concat();
    let Some(panel) = Dialog::open(Look::new(dialog::SM), &html, || {}) else { return };
    let (this, done) = (composer.clone(), panel.clone());
    panel.on("click", move |_, event| {
        let Some(ttl) = name_of(&event) else { return };
        this.change(|post| {
            if ttl.is_empty() {
                post.fields.remove("ttl");
            } else {
                post.fields.insert("ttl".into(), ttl.into());
            }
        });
        done.close();
    });
}

fn set_series(post: &mut Post, chosen: Option<(String, String)>) {
    match chosen {
        Some((id, title)) => {
            post.fields.insert("seriesId".into(), id.into());
            post.series = title;
        }
        None => {
            post.fields.remove("seriesId");
            post.series.clear();
        }
    }
}

const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted";

fn series(composer: &Composer) {
    let t = use_t("f-posts-plus");
    let title = t.s("series-title", "Add to a series");
    let placeholder = esc(t.s("series-new-placeholder", "Name a new series"));
    let html = [
        head(
            title,
            t.s(
                "series-hint",
                "This post becomes the next part of the series. Only public posts can be part of a series.",
            ),
        ),
        [
            r#"<div data-list><div class="flex justify-center py-4">"#,
            &markup(Icon::LoaderCircle, "size-5 animate-spin"),
            "</div></div>",
        ]
        .concat(),
        [
            r#"<form class="flex gap-2"><input data-slot="input" maxlength="80" placeholder=""#,
            &placeholder,
            r#"" aria-label=""#,
            &placeholder,
            r#"" class=""#,
            INPUT,
            "\">",
        ]
        .concat(),
        button_html(
            button::DEFAULT,
            r#"type="submit" data-variant="default" disabled"#,
            &[markup(Icon::Plus, ""), label(t.s("series-create", "Create"))].concat(),
        ),
        "</form>".into(),
    ]
    .concat();
    let Some(panel) = Dialog::open(Look::new(dialog::SM), &html, || {}) else { return };
    let now = composer.read(|p| p.fields.get("seriesId").and_then(Value::as_str).map(str::to_owned));
    let content = panel.content().clone();
    leptos::task::spawn_local(async move {
        let answer = api::get::<Value>("/api/series").await.unwrap_or_default();
        let t = use_t("f-posts-plus");
        let mut rows = option("", now.is_none(), &plain(t.s("series-none", "No series")));
        for one in answer["mine"].as_array().into_iter().flatten() {
            let id = one["id"].as_str().unwrap_or_default();
            let count = one["postCount"].as_u64().unwrap_or(0);
            let parts = t
                .count("series-parts", "{{n}} part", "{{n}} parts", count as usize)
                .replace("{{n}}", &count.to_string());
            let inner = [
                r#"<span class="min-w-0 flex-1 truncate text-left">"#,
                &esc(one["title"].as_str().unwrap_or_default()),
                r#"</span><span class="text-xs text-site-text-muted">"#,
                &esc(&parts),
                "</span>",
            ]
            .concat();
            rows.push_str(&option(id, now.as_deref() == Some(id), &inner));
        }
        if let Some(list) = dom::find::<Element>(&content, "[data-list]") {
            let title = esc(t.s("series-title", "Add to a series"));
            list.set_inner_html(
                &[r#"<div role="listbox" aria-label=""#, &title, r#"" class="arrive">"#, &rows, "</div>"].concat(),
            );
        }
    });
    let (this, done) = (composer.clone(), panel.clone());
    panel.on("click", move |content, event| {
        let Some(id) = name_of(&event) else { return };
        let title = dom::find::<Element>(content, &["[data-v=\"", &id, "\"] span"].concat())
            .and_then(|span| span.text_content())
            .unwrap_or_default();
        this.change(|post| set_series(post, (!id.is_empty()).then_some((id, title))));
        done.close();
    });
    panel.on("input", |content, _| {
        let name = dom::find::<HtmlInputElement>(content, "form input").map(|i| i.value()).unwrap_or_default();
        if let Some(create) = dom::find::<Element>(content, "form button") {
            dom::set_attr(&create, "disabled", (name.trim().encode_utf16().count() < 2).then_some(""));
        }
    });
    let (this, done) = (composer.clone(), panel.clone());
    panel.on("submit", move |content, event| {
        event.prevent_default();
        let name = dom::find::<HtmlInputElement>(content, "form input").map(|i| i.value()).unwrap_or_default();
        let name = name.trim().to_owned();
        let Some(create) = dom::find::<Element>(content, "form button") else { return };
        if name.encode_utf16().count() < 2 || create.has_attribute("disabled") {
            return;
        }
        let _ = create.set_attribute("disabled", "");
        let (this, done) = (this.clone(), done.clone());
        leptos::task::spawn_local(async move {
            match api::send::<Value>("POST", "/api/series", &json!({ "title": name })).await {
                Ok(made) => {
                    let id = made["id"].as_str().unwrap_or_default().to_owned();
                    this.change(|post| set_series(post, Some((id, name))));
                    done.close();
                }
                Err(error) => {
                    let _ = create.remove_attribute("disabled");
                    toast::error(why(
                        error,
                        use_t("f-posts-plus").s("series-create-failed", "Could not create the series"),
                    ));
                }
            }
        });
    });
}

// ── Time capsule ──

const DAY_MS: f64 = 86_400_000.0;

/// `ms` from now as a `datetime-local` field holds it.
fn local_in(ms: f64) -> String {
    let at = js_sys::Date::now() + ms;
    let offset = js_sys::Date::new(&at.into()).get_timezone_offset();
    let text = String::from(js_sys::Date::new(&(at - offset * 60_000.0).into()).to_iso_string());
    text.get(..16).unwrap_or_default().to_owned()
}

/// `capsuleDateError`: at least a day, at most ten years.
fn capsule_error(at: Option<f64>) -> Option<&'static str> {
    let Some(at) = at else { return Some("Invalid date") };
    let ms = at - js_sys::Date::now();
    if ms < DAY_MS - 60_000.0 {
        Some("A time capsule must stay sealed for at least a day")
    } else if ms > 3652.0 * DAY_MS {
        Some("A time capsule can be sealed for at most ten years")
    } else {
        None
    }
}

fn capsule(composer: &Composer) {
    let t = use_t("f-posts-plus");
    let sendable = composer.can_submit();
    let quick: String = [
        (7.0, t.s("capsule-1w", "In a week")),
        (30.0, t.s("capsule-1m", "In a month")),
        (182.0, t.s("capsule-6m", "In 6 months")),
        (365.0, t.s("capsule-1y", "In a year")),
    ]
    .iter()
    .map(|(days, name)| {
        let attrs =
            [r#"type="button" data-variant="default" data-size="sm" data-days=""#, &days.to_string(), "\""].concat();
        button_html(button::DEFAULT_SM, &attrs, &label(name))
    })
    .collect();
    let empty = if sendable {
        String::new()
    } else {
        [
            r#"<p class="text-sm text-site-text-muted">"#,
            &esc(t.s("capsule-empty", "Write something first - there is nothing to seal yet.")),
            "</p>",
        ]
        .concat()
    };
    let seal = if sendable {
        "type=\"button\" data-variant=\"default\" data-seal"
    } else {
        "type=\"button\" data-variant=\"default\" data-seal disabled"
    };
    let html = [
        head(
            t.s("capsule-title", "Seal as a time capsule"),
            t.s("capsule-hint", "Only you can see it until the date you pick, then it posts itself. A capsule stays sealed for at least a day and cannot be edited, but you can cancel it from Drafts."),
        ),
        [r#"<div class="flex flex-wrap gap-2">"#, &quick, "</div>"].concat(),
        [r#"<label class="block text-sm text-site-text-muted"><span class="mb-1 block">"#, &esc(t.s("capsule-open-on", "Opens on")), "</span>"].concat(),
        [r#"<input data-slot="input" type="datetime-local" min=""#, &local_in(DAY_MS + 300_000.0), r#"" value=""#, &local_in(7.0 * DAY_MS), r#"" class=""#, INPUT, "\"></label>"].concat(),
        empty,
        r#"<p role="alert" class="text-sm text-site-danger" hidden></p><div class="flex justify-end gap-2">"#.into(),
        button_html(button::GHOST, r#"type="button" data-variant="ghost" data-act="dismiss""#, &label(t.s("cancel", "Cancel"))),
        button_html(button::DEFAULT, seal, &label(t.s("capsule-seal", "Seal capsule"))),
        "</div>".into(),
    ]
    .concat();
    let Some(panel) = Dialog::open(Look::new(dialog::SM), &html, || {}) else { return };
    let say = |content: &Element, said: &str| {
        if let Some(line) = dom::find::<Element>(content, "[role=alert]") {
            line.set_text_content(Some(said));
            dom::set_attr(&line, "hidden", said.is_empty().then_some(""));
        }
    };
    panel.on("input", move |content, _| {
        say(content, "");
        let held = dom::find::<HtmlInputElement>(content, "input").map(|i| i.value()).unwrap_or_default();
        if let Some(seal) = dom::find::<Element>(content, "[data-seal]") {
            dom::set_attr(&seal, "disabled", (!sendable || held.is_empty()).then_some(""));
        }
    });
    let busy = Rc::new(Cell::new(false));
    let (this, done) = (composer.clone(), panel.clone());
    panel.on("click", move |content, event| {
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()?.closest("button").ok()?) else {
            return;
        };
        let Some(field) = dom::find::<HtmlInputElement>(content, "input") else { return };
        if let Some(days) = at.get_attribute("data-days").and_then(|d| d.parse::<f64>().ok()) {
            field.set_value(&local_in(days * DAY_MS));
            return;
        }
        if !at.has_attribute("data-seal") || busy.get() {
            return;
        }
        let open_at = instant(&field.value());
        if let Some(problem) = capsule_error(open_at) {
            return say(content, problem);
        }
        let Some(open_at) = open_at else { return };
        busy.set(true);
        say(content, "");
        let date = js_sys::Date::new(&open_at.into());
        let mut body = this.body(false);
        if body.get("content").is_none() {
            body["content"] = "".into();
        }
        body["scheduledAt"] = String::from(date.to_iso_string()).into();
        body["capsule"] = true.into();
        let (this, done, busy, content) = (this.clone(), done.clone(), busy.clone(), content.clone());
        leptos::task::spawn_local(async move {
            let answer = api::send::<Value>("POST", "/api/scheduled", &body).await;
            busy.set(false);
            match answer {
                Ok(_) => {
                    let lang = document().document_element().and_then(|p| p.get_attribute("lang")).unwrap_or_default();
                    let format =
                        js_sys::Intl::DateTimeFormat::new(&js_sys::Array::of1(&lang.into()), &js_sys::Object::new())
                            .format();
                    let day = format
                        .call1(&wasm_bindgen::JsValue::NULL, &date)
                        .ok()
                        .and_then(|d| d.as_string())
                        .unwrap_or_default();
                    toast::success(use_t("f-posts-plus").with(
                        "capsule-sealed",
                        "Sealed. It opens on {{date}}.",
                        &[("date", &day)],
                    ));
                    this.reset(true);
                    done.close();
                }
                Err(error) => {
                    say(&content, &why(error, use_t("f-posts-plus").s("capsule-failed", "Could not seal the capsule")))
                }
            }
        });
    });
}

// ── Post as a thread ──

const MOST_POSTS: usize = 25;

fn thread_offer(composer: &Composer, slot: &Element) {
    if composer.surface() != Surface::Row {
        return;
    }
    let (over, content, blocked) = composer.read(|p| (p.remaining() < 0, p.content.clone(), p.thread_blocked_by()));
    // A thread is public, and has no community (`rmharks.thread.server.ts`).
    if !over || composer.in_community() {
        return set_html(slot, "");
    }
    let t = use_t("f-feed-plus");
    let posts = thread::split(&content);
    let count = posts.len();
    let busy = slot.has_attribute("data-busy");
    let can = (2..=MOST_POSTS).contains(&count) && blocked.is_none() && !busy;
    let mut html = [
        r#"<section class="mt-2 py-3" aria-label=""#,
        &esc(t.s("thread-panel-label", "Post as thread")),
        r#""><div class="flex items-start gap-2">"#,
        &markup(Icon::MessagesSquare, "mt-0.5 h-4 w-4 shrink-0 text-site-accent"),
        r#"<p class="min-w-0 flex-1 text-sm text-site-text-muted">"#,
        &esc(t.s("thread-offer", "This is longer than one post. Post it as a thread and it is split at natural breaks. Put --- on its own line to choose where a post ends.")),
        "</p></div>",
    ]
    .concat();
    if count >= 2 {
        html.push_str(r#"<ol class="mt-2 max-h-56 space-y-2 overflow-y-auto pr-1" aria-live="polite">"#);
        for post in &posts {
            html.extend([r#"<li class="surface-field rounded-site-sm px-3 py-2 text-sm text-site-text whitespace-pre-wrap break-words">"#, &esc(post), "</li>"]);
        }
        html.push_str("</ol>");
    }
    let mut note = |tone: &str, said: &str| html.extend(["<p class=\"mt-2 text-xs ", tone, "\">", &esc(said), "</p>"]);
    if count > MOST_POSTS {
        let said = t.count(
            "thread-too-long",
            "A thread can have at most {{max}} post. Shorten the draft.",
            "A thread can have at most {{max}} posts. Shorten the draft.",
            MOST_POSTS,
        );
        note("text-site-danger", &said.replace("{{max}}", &MOST_POSTS.to_string()));
    }
    match blocked {
        Some("attachments") => note("text-site-warning", t.s("thread-blocked-attachments", "Threads are text-only. Remove the image, GIF or poll to post as a thread.")),
        Some(_) => note("text-site-warning", t.s("thread-blocked-options", "Threads are public posts. Set visibility to Everyone and remove the content warning, reply limit and unlock price to post as a thread.")),
        None => {}
    }
    let said = t.with("thread-post-button", "Post as thread ({{n}} posts)", &[("n", &count)]);
    let inner = if busy { [markup(Icon::LoaderCircle, "animate-spin"), label(&said)].concat() } else { label(&said) };
    let attrs = if can {
        "type=\"button\" data-variant=\"default\" data-size=\"sm\" data-act=\"thread\""
    } else {
        "type=\"button\" data-variant=\"default\" data-size=\"sm\" data-act=\"thread\" disabled"
    };
    html.extend([
        r#"<div class="mt-3 flex justify-end">"#,
        &button_html(button::DEFAULT_SM, attrs, &inner),
        "</div></section>",
    ]);
    set_html(slot, &html);
}

pub const THREAD: Tool = Tool { id: "thread", place: |_| None, press: |c, _, _| post_thread(c), draw: None, ..CODE };

fn post_thread(composer: &Composer) {
    let Some(slot) = composer.slot("thread") else { return };
    let segments = composer.read(|p| thread::split(&p.content));
    if slot.has_attribute("data-busy") || composer.in_community() {
        return;
    }
    let _ = slot.set_attribute("data-busy", "");
    composer.change(|_| {});
    let composer = composer.clone();
    leptos::task::spawn_local(async move {
        let answer = api::send::<Value>("POST", "/api/rmharks/thread", &json!({ "segments": segments })).await;
        let _ = slot.remove_attribute("data-busy");
        let t = use_t("f-feed-plus");
        match answer {
            Ok(item) => {
                toast::success(t.s("thread-posted", "Thread posted"));
                composer.reset(true);
                posted(&item);
            }
            Err(error) => {
                composer.change(|_| {});
                toast::error(why(error, t.s("thread-failed", "Could not post the thread")));
            }
        }
    });
}
