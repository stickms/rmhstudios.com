//! What only the author has beside "Edit": `components/feed/InsightsModal.tsx` and `EditAltTextDialog.tsx`.

use std::cell::Cell;
use std::rc::Rc;

use leptos::prelude::document;
use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::json;
use web_sys::{Element, HtmlTextAreaElement};

use super::edit::{FIELD, stored, units};
use super::{Post, api, dom, esc, find, refreshed, set_attr, url};
use crate::calc::gif::gif_source;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::toast;
use crate::ui::button::{DEFAULT, PRIMARY, html};

/// `RadialLoader`, as `Spinner` draws it.
pub fn spinner() -> String {
    [
        r#"<span class="inline-block shrink-0 align-middle animate-spin motion-reduce:animate-none rounded-full border-2 border-current border-t-transparent opacity-80 text-site-accent" style="width:24px;height:24px" role="status" aria-label=""#,
        &esc(use_t("c-ui").s("loading", "Loading…")),
        r#""></span>"#,
    ]
    .concat()
}

#[derive(Deserialize)]
struct Day {
    date: String,
    count: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Insights {
    created_at: String,
    views: u32,
    likes: u32,
    comments: u32,
    reposts: u32,
    bookmarks: u32,
    engagement_rate: f64,
    is_paid: bool,
    unlock_price: Option<u32>,
    unlocks: u32,
    coins_earned: u32,
    like_trend: Vec<Day>,
}

fn lang() -> String {
    document().document_element().and_then(|page| page.get_attribute("lang")).unwrap_or_default()
}

fn number(n: u32) -> String {
    js_sys::Number::from(n).to_locale_string(&lang()).into()
}

fn stat(icon: Icon, value: &str, label: &str) -> String {
    [
        r#"<div class="py-4">"#,
        &markup(icon, "h-4 w-4 text-site-text-muted"),
        r#"<p class="mt-1 text-lg font-semibold text-site-text">"#,
        &esc(value),
        r#"</p><p class="text-xs text-site-text-muted">"#,
        &esc(label),
        "</p></div>",
    ]
    .concat()
}

fn drawn(data: &Insights) -> String {
    let t = use_t("feed");
    let mut out = r#"<div class="arrive"><div class="grid grid-cols-2 gap-2 sm:grid-cols-3">"#.to_owned();
    for (icon, value, label) in [
        (Icon::Eye, data.views, t.s("impressions", "Impressions")),
        (Icon::Heart, data.likes, t.s("likes", "Likes")),
        (Icon::MessageCircle, data.comments, t.s("comments", "Comments")),
        (Icon::Repeat, data.reposts, t.s("reposts", "Reposts")),
        (Icon::Bookmark, data.bookmarks, t.s("bookmarks", "Bookmarks")),
    ] {
        out += &stat(icon, &number(value), label);
    }
    let rate = String::from(js_sys::Number::from(data.engagement_rate * 100.0).to_fixed(1).unwrap_or_default());
    out += &stat(Icon::TrendingUp, &(rate + "%"), t.s("engagement-rate", "Engagement rate"));
    out += "</div>";
    if data.is_paid {
        let count = number(data.unlocks);
        let unlocks = t
            .count("unlocks-count", "{{count}} unlock", "{{count}} unlocks", data.unlocks as usize)
            .replace("{{count}}", &count);
        let price = data.unlock_price.map(number).unwrap_or_default();
        out += &[
            r#"<div class="mt-3 flex items-center justify-between py-4"><div class="flex items-center gap-2">"#,
            &super::more::art(super::more::LOCK_OPEN, "h-4 w-4 text-site-accent"),
            r#"<div><p class="text-sm font-semibold text-site-text">"#,
            &esc(&unlocks),
            r#"</p><p class="text-xs text-site-text-muted">"#,
            &esc(&t.with("unlock-price-each", "at {{price}} each", &[("price", &price)])),
            r#"</p></div></div><span class="inline-flex items-center gap-1 text-sm font-semibold text-site-text">"#,
            &super::more::coin("h-4 w-4"),
            " ",
            &number(data.coins_earned),
            "</span></div>",
        ]
        .concat();
    }
    let max = data.like_trend.iter().map(|day| day.count).max().unwrap_or(0).max(1);
    let narrow = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&narrow, &"weekday".into(), &"narrow".into());
    out += &[
        r#"<div class="mt-4"><p class="mb-2 site-section-label">"#,
        &esc(t.s("likes-last-7-days", "Likes · last 7 days")),
        r#"</p><div class="flex h-24 items-end gap-1.5">"#,
    ]
    .concat();
    for day in &data.like_trend {
        let height = (f64::from(day.count) / f64::from(max)).to_string();
        let least = if day.count > 0 { "4px" } else { "0" };
        let title = t
            .count("bar-likes-count", "{{count}} like", "{{count}} likes", day.count as usize)
            .replace("{{count}}", &day.count.to_string());
        let letter = js_sys::Date::new(&day.date.as_str().into()).to_locale_date_string(&lang(), &narrow);
        out += &[
            r#"<div class="flex flex-1 flex-col items-center gap-1"><div class="flex w-full flex-1 items-end"><div class="w-full origin-bottom rounded-t bg-site-accent/70 transition-transform duration-site-slow" style="height:100%;transform:scaleY("#,
            &height,
            ");min-height:",
            least,
            r#"" title=""#,
            &esc(&title),
            r#""></div></div><span class="text-tiny text-site-text-muted">"#,
            &esc(&String::from(letter)),
            "</span></div>",
        ]
        .concat();
    }
    let when = js_sys::Date::new(&data.created_at.as_str().into());
    let when = String::from(when.to_locale_string(&lang(), &js_sys::Object::new()));
    out += &[
        r#"</div></div><p class="mt-4 text-center text-xs text-site-text-muted">"#,
        &esc(&t.with("posted-date", "Posted {{date}}", &[("date", &when)])),
        "</p></div>",
    ]
    .concat();
    out
}

pub fn insights(post: &Post) {
    let t = use_t("feed");
    let body = [
        r#"<div class="flex shrink-0 items-center justify-between border-b border-site-border px-5 py-4"><h2 data-dialog-title class="t-heading flex items-center gap-2 text-lg font-semibold text-site-text">"#,
        &markup(Icon::TrendingUp, "h-5 w-5 text-site-accent"),
        &esc(t.s("post-insights", "Post insights")),
        r#"</h2></div><div data-body class="flex-1 overflow-y-auto p-5"><div class="flex justify-center py-12">"#,
        &spinner(),
        "</div></div>",
    ]
    .concat();
    let look = Look { described: false, ..Look::new(dialog::LIST_MD) };
    let Some(dialog) = Dialog::open(look, &body, || {}) else { return };
    let from = url(post, "/insights");
    spawn_local(async move {
        let answer = api::get::<Insights>(&from).await;
        let Some(body) = find::<Element>(dialog.content(), "[data-body]") else { return };
        body.set_inner_html(&match answer {
            Ok(data) => drawn(&data),
            Err(_) => [
                r#"<p class="arrive py-12 text-center text-sm text-site-text-muted">"#,
                &esc(use_t("feed").s("could-not-load-insights", "Could not load insights.")),
                "</p>",
            ]
            .concat(),
        });
    });
}

fn counted(used: usize) -> String {
    use_t("alt-text-editing").with("char-count", "{{used}} / {{max}}", &[("used", &used), ("max", &1000)]).into_owned()
}

pub fn describe(post: &Post) {
    let t = use_t("alt-text-editing");
    let held = stored(post);
    let total = held.pictures.len();
    let mut fields = String::new();
    for (at, (src, alt)) in held.pictures.iter().enumerate() {
        let n = at + 1;
        let id = ["alt-", &n.to_string()].concat();
        let none = alt
            .trim()
            .is_empty()
            .then(|| [r#"<span class="t-meta">"#, &esc(t.s("no-description", "No description")), "</span>"].concat());
        fields += &[
            r#"<div class="flex flex-col gap-2"><div class="relative"><img src=""#,
            &esc(src),
            r#"" alt=""#,
            &esc(alt),
            r#"" class="max-h-40 w-full rounded-site border border-site-border bg-site-bg-subtle object-contain"></div>"#,
            &none.unwrap_or_default(),
            r#"<label for=""#,
            &id,
            r#"" class="t-label">"#,
            &esc(&t.with("field-label", "Description of image {{n}} of {{total}}", &[("n", &n), ("total", &total)])),
            r#"</label><textarea id=""#,
            &id,
            r#"" data-alt data-slot="textarea" dir="auto" rows="3" maxlength="1000" class=""#,
            FIELD,
            r#" leading-relaxed min-h-28 px-3 py-2.5" placeholder=""#,
            &esc(t.s("placeholder", "A golden retriever running on a beach at sunset")),
            "\">\n",
            &esc(alt),
            r#"</textarea><p class="t-meta" aria-live="off">"#,
            &esc(&counted(units(alt))),
            "</p></div>",
        ]
        .concat();
    }
    if let Some(src) = gif_source(&held.gif) {
        let d = use_t("gif-descriptions");
        let alt = if held.alt.is_empty() { d.s("gif-fallback-alt", "GIF") } else { &held.alt };
        fields += &[
            r#"<div class="flex flex-col gap-2"><div class="block rounded-site overflow-hidden"><img src=""#,
            &esc(&src),
            r#"" alt=""#,
            &esc(alt),
            r#"" loading="lazy" class="w-full max-h-72 object-contain"></div><div><label class="t-label" for="alt-gif">"#,
            &esc(d.s("describe-label", "Describe this GIF")),
            r#"</label><input id="alt-gif" data-slot="input" data-gif-alt-input="" maxlength="1000" class=""#,
            FIELD,
            r#" h-10 px-3 mt-1" placeholder=""#,
            &esc(d.s("describe-placeholder", "What happens in the GIF")),
            r#"" value=""#,
            &esc(&held.alt),
            r#""><p class="t-meta mt-1" aria-live="off">"#,
            &esc(&counted(units(&held.alt))),
            "</p></div></div>",
        ]
        .concat();
    }
    let save = html("primary", "default", PRIMARY, "save", t.s("save", "Save")).replacen(
        "<button",
        r#"<button disabled="""#,
        1,
    );
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("title", "Image descriptions")),
        r#"</h2><p data-dialog-description class="t-body text-sm text-site-text-muted">"#,
        &esc(t.s("help", "A description lets people who use screen readers understand the image. Say what's in it.")),
        r#"</p></div><div class="flex flex-col gap-5">"#,
        &fields,
        r#"</div><p role="alert" class="t-body text-site-danger" hidden></p><div class=""#,
        dialog::FOOTER,
        "\">",
        &html("default", "default", DEFAULT, "cancel", t.s("cancel", "Cancel")),
        &save,
        "</div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look { fullscreen: true, ..Look::new(dialog::SHEET_LG) }, &body, || {}) else {
        return;
    };
    let root = dialog.content().clone();
    if let Some(first) = find::<Element>(&root, "textarea, input") {
        dom::focus(&first);
    }
    let saving = Rc::new(Cell::new(false));
    let saved: Vec<String> = held.pictures.iter().map(|(_, alt)| alt.trim().to_owned()).collect();
    let gif_saved = held.alt.trim().to_owned();
    let has_gif = !held.gif.is_empty();
    // What differs from the saved descriptions.
    let changes = Rc::new(move |content: &Element| {
        let alts: Vec<String> = dom::all::<HtmlTextAreaElement>(content, "[data-alt]")
            .iter()
            .map(|area| area.value().trim().to_owned())
            .collect();
        let gif = find::<web_sys::HtmlInputElement>(content, "#alt-gif").map(|input| input.value().trim().to_owned());
        let alts = if alts == saved { Vec::new() } else { alts };
        let gif = gif.filter(|gif| has_gif && *gif != gif_saved);
        (alts, gif)
    });
    let (changed, busy) = (changes.clone(), saving.clone());
    dialog.on("input", move |content, event| {
        use wasm_bindgen::JsCast;
        let Some(field) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let used =
            units(&js_sys::Reflect::get(&field, &"value".into()).ok().and_then(|v| v.as_string()).unwrap_or_default());
        if let Some(shown) = field.next_element_sibling() {
            shown.set_text_content(Some(&counted(used)));
        }
        let (alts, gif) = changed(content);
        if let Some(save) = find::<Element>(content, "[data-act='save']") {
            set_attr(&save, "disabled", (busy.get() || (alts.is_empty() && gif.is_none())).then_some(""));
        }
    });
    let (open, post) = (dialog.clone(), post.clone());
    dialog.on("click", move |content, event| match dom::act(&event).as_deref() {
        Some("cancel") => open.close(),
        Some("save") if !saving.replace(true) => {
            let (alts, gif) = changes(content);
            let mut body = json!({ "alts": alts });
            if let Some(gif) = gif {
                body["gifAlt"] = if gif.is_empty() { serde_json::Value::Null } else { gif.into() };
            }
            let buttons = dom::all::<Element>(content, "[data-act='save'], [data-act='cancel']");
            buttons.iter().for_each(|button| set_attr(button, "disabled", Some("")));
            let alert = find::<Element>(content, "[role='alert']");
            if let Some(alert) = &alert {
                set_attr(alert, "hidden", Some(""));
            }
            let (open, post, saving) = (open.clone(), post.clone(), saving.clone());
            spawn_local(async move {
                let t = use_t("alt-text-editing");
                match api::send::<serde::de::IgnoredAny>("PUT", &url(&post, "/alt-text"), &body).await {
                    Ok(_) => {
                        toast::success(t.s("saved", "Descriptions saved"));
                        open.close();
                        refreshed(&post).await;
                    }
                    Err(error) => {
                        saving.set(false);
                        buttons.iter().for_each(|button| set_attr(button, "disabled", None));
                        if let Some(alert) = &alert {
                            let failed = t.s("save-failed", "Could not save the descriptions. Try again.");
                            alert.set_text_content(Some(
                                &super::more::refusal(&error).unwrap_or_else(|| failed.to_owned()),
                            ));
                            set_attr(alert, "hidden", None);
                        }
                    }
                }
            });
        }
        _ => {}
    });
}
