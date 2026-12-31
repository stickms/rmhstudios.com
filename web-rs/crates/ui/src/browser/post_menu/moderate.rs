//! `ModerateContentDialog` (`components/moderation/moderation-ui.tsx`): remove or edit a post or a reply, with a strike
//! and a timeout, or restore a removed post.

use std::rc::Rc;

use leptos::task::spawn_local;
use serde::Deserialize;
use serde_json::{Value, json};
use web_sys::{Element, HtmlTextAreaElement};

use super::edit::FIELD;
use super::{Post, api, dom, esc, find, set_attr, url};
use crate::browser::compose::popover::{self, Popover};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::islands::menu::{Align, Side};
use crate::islands::toast::{self, Kind, Toast};
use crate::ui::button::{DANGER, GHOST, PRIMARY, html};

const CHOICE: &str = "flex cursor-pointer items-center gap-2 rounded-site-sm border px-3 py-1.5 text-sm \
    transition-colors ";
const CHEVRON: super::more::Art = ("lucide lucide-chevron-down", r#"<path d="m6 9 6 6 6-6"></path>"#);
const SELECT: &str = "flex w-full cursor-pointer appearance-none items-center justify-between gap-2 transition-colors \
    duration-(--m1) ease-[ease] h-10 px-3 py-2 pe-9 disabled:cursor-not-allowed disabled:opacity-50 \
    [&>span:first-child]:min-w-0 [&>span:first-child]:truncate [&>span:first-child]:text-start rounded-site border \
    border-site-border bg-site-surface text-site-text text-base sm:text-sm aria-invalid:border-site-danger";

/// Which list a `Select` offers: each option's value and words.
fn options(name: &str) -> Vec<(&'static str, String)> {
    let t = use_t("c-moderation");
    let days = |n: u32, one, many, key| (t.count(key, one, many, n as usize)).replace("{{count}}", &n.to_string());
    match name {
        "strike" => [("30", 30), ("90", 90), ("365", 365)]
            .map(|(value, n)| {
                (value, days(n, "Expires after {{count}} day", "Expires after {{count}} days", "moderate-strike-days"))
            })
            .into_iter()
            .chain([("never", t.s("moderate-strike-never", "Never expires").to_owned())])
            .collect(),
        "feature" => [
            ("post", t.s("restriction-feature-post", "Posting")),
            ("comment", t.s("restriction-feature-comment", "Replying")),
            ("message", t.s("restriction-feature-message-chats", "Messages and chats")),
            ("community", t.s("restriction-feature-community", "Creating communities")),
            ("space", t.s("restriction-feature-space", "Hosting spaces")),
            ("vibe", t.s("restriction-feature-vibe", "Building vibes")),
            ("persona", t.s("restriction-feature-persona", "Creating personas")),
        ]
        .map(|(value, words)| (value, words.to_owned()))
        .to_vec(),
        _ => [("1", 1), ("3", 3), ("7", 7), ("30", 30), ("90", 90)]
            .map(|(value, n)| (value, days(n, "{{count}} day", "{{count}} days", "restriction-days")))
            .into_iter()
            .chain([("permanent", t.s("restriction-permanent", "Permanent").to_owned())])
            .collect(),
    }
}

fn select(name: &str, value: &str, label: &str) -> String {
    let words = options(name).into_iter().find(|(v, _)| *v == value).map(|(_, words)| words).unwrap_or_default();
    [
        r#"<span class="relative block" data-slot="select-control"><button type="button" role="combobox" aria-expanded="false" aria-haspopup="listbox" aria-autocomplete="none" data-state="closed" data-slot="select" data-act="select" data-name=""#,
        name,
        r#"" data-value=""#,
        value,
        r#"" aria-label=""#,
        &esc(label),
        r#"" class=""#,
        SELECT,
        r#""><span>"#,
        &esc(&words),
        "</span>",
        &super::more::art(CHEVRON, "pointer-events-none absolute end-3 top-1/2 h-4 w-4 -translate-y-1/2 text-site-text-muted"),
        "</button></span>",
    ]
    .concat()
}

/// The list under a `Select`'s trigger.
fn list(popover: &Popover, trigger: &Element) {
    let name = trigger.get_attribute("data-name").unwrap_or_default();
    let chosen = trigger.get_attribute("data-value").unwrap_or_default();
    let mut rows = r#"<div class="min-h-0 overflow-y-auto overscroll-contain p-0.5">"#.to_owned();
    for (value, words) in options(&name) {
        let on = value == chosen;
        let tick = on.then(|| {
            [r#"<span class="absolute end-2.5 flex items-center">"#, &markup(Icon::Check, "h-3.5 w-3.5"), "</span>"]
                .concat()
        });
        rows += &[
            r#"<div role="option" data-menu-item data-slot="select-item" tabindex="-1" aria-selected=""#,
            if on { "true" } else { "false" },
            r#"" data-value=""#,
            value,
            r#"" class="relative flex w-full min-h-9 pointer-coarse:min-h-11 cursor-pointer select-none items-center gap-2.5 py-2 ps-4 pe-9 outline-none rounded-none text-sm text-site-text hover:bg-site-bg-subtle focus:bg-site-bg-subtle"#,
            if on { " font-semibold" } else { "" },
            r#""><span>"#,
            &esc(&words),
            "</span>",
            &tick.unwrap_or_default(),
            "</div>",
        ]
        .concat();
    }
    rows += "</div>";
    let spec = popover::Menu {
        role: "listbox",
        label: &trigger.get_attribute("aria-label").unwrap_or_default(),
        class: "py-1.5 flex max-h-[22rem] flex-col overflow-hidden",
        side: Side::Bottom,
        align: Align::Start,
        focus: true,
    };
    let Some(panel) = popover.open(trigger, &spec, &rows) else { return };
    let (popover, trigger) = (popover.clone(), trigger.clone());
    let pick = Rc::new(move |event: web_sys::Event| {
        use wasm_bindgen::JsCast;
        let at = event.target().and_then(|t| t.dyn_into::<Element>().ok());
        let Some(option) = at.and_then(|at| at.closest("[role='option']").ok().flatten()) else { return };
        event.prevent_default();
        let value = option.get_attribute("data-value").unwrap_or_default();
        set_attr(&trigger, "data-value", Some(&value));
        if let Some(shown) = find::<Element>(&trigger, "span") {
            shown.set_text_content(option.text_content().as_deref());
        }
        popover.close();
    });
    let click = pick.clone();
    crate::browser::listen(&panel, "click", false, move |event| click(event));
    crate::browser::listen(&panel, "keydown", false, move |event| {
        use wasm_bindgen::JsCast;
        let key = event.dyn_ref::<web_sys::KeyboardEvent>().map(web_sys::KeyboardEvent::key);
        if matches!(key.as_deref(), Some("Enter" | " ")) {
            pick(event);
        }
    });
}

fn switch(name: &str, label: &str, inner: &str) -> String {
    [
        r#"<div class="space-y-2 py-3"><div class="flex items-center justify-between gap-3"><span id="mod-"#,
        name,
        r#"" class="t-body text-site-text">"#,
        &esc(label),
        r#"</span><span class="inline-flex shrink-0"><button type="button" role="switch" aria-checked="false" data-slot="switch" data-act="switch" aria-labelledby="mod-"#,
        name,
        r#"" class="relative block h-5 w-11 shrink-0 rounded-full bg-site-border transition-[background-color] duration-(--m1) ease-[ease] after:absolute after:inset-x-0 after:-inset-y-3 after:content-[''] cursor-pointer"><span aria-hidden="true" class="absolute top-0.5 start-0.5 block size-4 rounded-full bg-site-bg shadow-sm transition-[translate] duration-(--m2) ease-[ease] in-[.site-shell]:shadow-none motion-reduce:transition-none translate-x-0"></span></button></span></div>"#,
        inner,
        "</div>",
    ]
    .concat()
}

fn flip(button: &Element) {
    let on = button.get_attribute("aria-checked").as_deref() != Some("true");
    set_attr(button, "aria-checked", Some(if on { "true" } else { "false" }));
    let classes = button.class_list();
    let _ = classes.toggle_with_force("bg-site-border", !on);
    let _ = classes.toggle_with_force("bg-site-accent", on);
    let _ = classes.toggle_with_force("in-[.site-shell]:bg-site-text", on);
    if let Some(knob) = find::<Element>(button, "span") {
        let classes = knob.class_list();
        let _ = classes.toggle_with_force("translate-x-0", !on);
        let _ = classes.toggle_with_force("translate-x-6", on);
        let _ = classes.toggle_with_force("rtl:-translate-x-6", on);
    }
    if let Some(chosen) = button.closest(".py-3").ok().flatten().and_then(|row| row.last_element_child())
        && chosen.has_attribute("data-when-on")
    {
        set_attr(&chosen, "hidden", (!on).then_some(""));
    }
}

fn action(content: &Element) -> String {
    if content.has_attribute("data-restore") {
        return "restore".to_owned();
    }
    find::<web_sys::HtmlInputElement>(content, "input[name='mod-action']:checked")
        .map(|input| input.value())
        .unwrap_or_default()
}

/// What follows the chosen action: its radio's frame, the text field and the button's look.
fn draw(content: &Element) {
    let t = use_t("c-moderation");
    let edit = action(content) == "edit";
    for label in dom::all::<Element>(content, "fieldset label") {
        let on = find::<web_sys::HtmlInputElement>(&label, "input").is_some_and(|input| input.checked());
        let look = if on {
            "border-site-text bg-site-bg-subtle text-site-text"
        } else {
            "border-site-border text-site-text-muted hover:bg-site-surface-hover"
        };
        set_attr(&label, "class", Some(&[CHOICE, look].concat()));
    }
    if let Some(field) = find::<Element>(content, "[data-text]") {
        set_attr(&field, "hidden", (!edit).then_some(""));
    }
    let Some(send) = find::<Element>(content, "[data-act='send']") else { return };
    let (variant, class, words) = if content.has_attribute("data-restore") {
        ("primary", PRIMARY, t.s("moderate-action-restore", "Restore"))
    } else if edit {
        ("primary", PRIMARY, t.s("moderate-action-edit", "Edit"))
    } else {
        ("danger", DANGER, t.s("moderate-action-remove", "Remove"))
    };
    set_attr(&send, "data-variant", Some(variant));
    set_attr(&send, "class", Some(class));
    let why = find::<HtmlTextAreaElement>(content, "#mod-reason").map(|area| area.value()).unwrap_or_default();
    let busy = content.has_attribute("data-busy");
    let words = if busy { t.s("moderate-submitting", "Saving…") } else { words };
    if let Some(label) = find::<Element>(&send, "[data-slot='button-label']") {
        label.set_text_content(Some(words));
    }
    set_attr(&send, "disabled", (busy || why.trim().is_empty()).then_some(""));
}

fn area(id: &str, rows: &str, max: &str, more: &str, holder: &str, text: &str) -> String {
    [
        r#"<textarea id=""#,
        id,
        r#"" data-slot="textarea" dir="auto" rows=""#,
        rows,
        r#"" maxlength=""#,
        max,
        r#"" class=""#,
        FIELD,
        " leading-relaxed min-h-0 px-3 py-2",
        more,
        r#"" placeholder=""#,
        &esc(holder),
        "\">\n",
        &esc(text),
        "</textarea>",
    ]
    .concat()
}

/// The fields an edit offers (`EDITABLE_FIELDS`, `lib/moderation/content.ts`).
fn fields(kind: &str, text: &str) -> String {
    let t = use_t("c-moderation");
    let field = |id: &str, label: &str, rows: &str, max: &str, text: &str| {
        [
            r#"<label for=""#,
            id,
            r#"" class="t-label block">"#,
            &esc(label),
            "</label>",
            &area(id, rows, max, "", "", text),
        ]
        .concat()
    };
    if kind == "space" {
        return field("mod-text", t.s("moderate-field-title", "Title"), "1", "120", text);
    }
    if kind == "persona" {
        let (name, tagline) = text.split_once('\n').unwrap_or((text, ""));
        return [
            field("mod-text", t.s("moderate-field-name", "Name"), "1", "40", name),
            field("mod-desc", t.s("moderate-field-tagline", "Tagline"), "1", "120", tagline),
        ]
        .concat();
    }
    if kind == "community" {
        let (name, about) = text.split_once('\n').unwrap_or((text, ""));
        return [
            field("mod-text", t.s("moderate-field-name", "Name"), "1", "60", name),
            field("mod-desc", t.s("moderate-field-description", "Description"), "3", "500", about),
        ]
        .concat();
    }
    let max = if kind == "comment" { "2000" } else { "5000" };
    field("mod-text", t.s("moderate-field-content", "Text"), "4", max, text)
}

/// What is being moderated.
pub struct Subject {
    /// `rmhark`, `comment`, `space`, or `community` and `persona`, whose words are the name and then, on the next lines,
    /// the description or the tagline.
    pub kind: &'static str,
    pub id: String,
    /// Already removed by moderation: restoring is all there is to do.
    pub removed: bool,
}

/// Told the action the server accepted.
pub type Done = Box<dyn Fn(&str)>;

/// The words the edit starts from, then the dialog.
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
        let history = api::get::<History>(&url(&post, "/history")).await.ok();
        let text = history.and_then(|mut history| history.versions.pop()).map(|now| now.content);
        let subject = Subject { kind: "rmhark", id: post.id.clone(), removed: false };
        show(subject, &text.unwrap_or_default(), Box::new(|_| {}));
    });
}

pub fn show(subject: Subject, text: &str, done: Done) {
    let t = use_t("c-moderation");
    let choice = |value: &str, words: &str, checked: &str| {
        [
            r#"<label><input type="radio" data-slot="radio" name="mod-action" class="size-4 shrink-0 cursor-pointer disabled:cursor-not-allowed disabled:opacity-50 pointer-coarse:size-5" value=""#,
            value,
            "\"",
            checked,
            ">",
            &esc(words),
            "</label>",
        ]
        .concat()
    };
    let strike = [
        r#"<div data-when-on hidden>"#,
        &select("strike", "90", t.s("moderate-strike-expiry", "Strike expires")),
        "</div>",
    ]
    .concat();
    let timeout = [
        r#"<div data-when-on hidden class="grid gap-2 sm:grid-cols-2">"#,
        &select(
            "feature",
            // `DEFAULT_FEATURE`.
            match subject.kind {
                "rmhark" => "post",
                other => other,
            },
            t.s("moderate-timeout-feature", "Feature"),
        ),
        &select("duration", "7", t.s("moderate-timeout-duration", "Duration")),
        "</div>",
    ]
    .concat();
    let remove = if subject.removed {
        html("primary", "default", PRIMARY, "send", t.s("moderate-action-restore", "Restore"))
    } else {
        html("danger", "default", DANGER, "send", t.s("moderate-action-remove", "Remove"))
    };
    let kind = subject.kind;
    let actions = [
        r#"<fieldset class="flex flex-wrap gap-2"><legend class="t-label mb-1.5">"#,
        &esc(t.s("moderate-action-legend", "Action")),
        "</legend>",
        &choice("remove", t.s("moderate-action-remove", "Remove"), " checked"),
        &choice("edit", t.s("moderate-action-edit", "Edit"), ""),
        r#"</fieldset><div data-text hidden class="space-y-1.5">"#,
        &fields(kind, text),
        "</div>",
    ]
    .concat();
    let penalties = [
        r#"<div class="divide-y divide-site-border border-y border-site-border">"#,
        &switch("strike", t.s("moderate-strike-toggle", "Add a strike"), &strike),
        &switch("timeout", t.s("moderate-timeout-toggle", "Time out the owner from a feature"), &timeout),
        "</div>",
    ]
    .concat();
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        r#""><h2 data-dialog-title class="t-heading">"#,
        &esc(t.s("moderate-title", "Moderate")),
        r#"</h2><p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("moderate-description", "The owner is notified with the reason you give.")),
        r#"</p></div><div class="space-y-4">"#,
        &if subject.removed { String::new() } else { actions },
        r#"<div class="space-y-1.5"><label for="mod-reason" class="t-label block">"#,
        &esc(t.s("moderate-reason-label", "Reason (sent to the owner)")),
        "</label>",
        &area(
            "mod-reason",
            "3",
            "500",
            " resize-none",
            t.s("moderate-reason-placeholder", "For example: harassment of another member"),
            "",
        ),
        "</div>",
        &if subject.removed { String::new() } else { penalties },
        r#"</div><div class=""#,
        dialog::FOOTER,
        "\">",
        &html("ghost", "default", GHOST, "cancel", t.s("cancel", "Cancel")),
        &remove,
        "</div>",
    ]
    .concat();
    let popover = Popover::default();
    let shut = popover.clone();
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_LG), &body, move || shut.close()) else { return };
    if subject.removed {
        set_attr(dialog.content(), "data-restore", Some(""));
    }
    draw(dialog.content());
    dialog.on("input", |content, _| draw(content));
    dialog.on("change", |content, _| draw(content));
    let (open, id, done) = (dialog.clone(), subject.id, Rc::new(done));
    dialog.on("click", move |content, event| {
        use wasm_bindgen::JsCast;
        let Some(at) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
        let Some(button) = at.closest("[data-act]").ok().flatten() else { return };
        match button.get_attribute("data-act").as_deref() {
            Some("cancel") => open.close(),
            Some("switch") => flip(&button),
            Some("select") => {
                if popover.is_open() {
                    popover.close();
                } else {
                    list(&popover, &button);
                }
            }
            Some("send") => send(&open, content, kind, &id, done.clone()),
            _ => {}
        }
    });
}

fn send(open: &Dialog, content: &Element, kind: &str, id: &str, then: Rc<Done>) {
    let value = |name: &str| {
        find::<Element>(content, &["[data-name='", name, "']"].concat())
            .and_then(|select| select.get_attribute("data-value"))
            .unwrap_or_default()
    };
    let on = |name: &str| {
        find::<Element>(content, &["[aria-labelledby='mod-", name, "']"].concat())
            .is_some_and(|switch| switch.get_attribute("aria-checked").as_deref() == Some("true"))
    };
    let written = |id: &str| find::<HtmlTextAreaElement>(content, id).map(|area| area.value()).unwrap_or_default();
    let chosen = action(content);
    let why = written("#mod-reason").trim().to_owned();
    if why.is_empty() || content.has_attribute("data-busy") {
        return;
    }
    let mut body = json!({ "entityType": kind, "entityId": id, "action": chosen, "reason": why });
    if chosen == "edit" {
        body["fields"] = match kind {
            "community" => json!({ "name": written("#mod-text"), "description": written("#mod-desc") }),
            "persona" => json!({ "name": written("#mod-text"), "tagline": written("#mod-desc") }),
            "space" => json!({ "title": written("#mod-text") }),
            _ => json!({ "content": written("#mod-text") }),
        };
    }
    if on("strike") {
        let days = value("strike").parse::<u32>().ok();
        body["strike"] = days.map_or_else(|| json!({}), |days| json!({ "expiresDays": days }));
    }
    if on("timeout") {
        let days = value("duration").parse::<u32>().ok().map_or(Value::Null, Into::into);
        body["restrict"] = json!({ "feature": value("feature"), "durationDays": days });
    }
    set_attr(content, "data-busy", Some(""));
    draw(content);
    let open = open.clone();
    spawn_local(async move {
        #[derive(Deserialize, Default)]
        #[serde(default, rename_all = "camelCase")]
        struct Strike {
            auto_banned: bool,
        }
        #[derive(Deserialize, Default)]
        #[serde(default)]
        struct Answered {
            strike: Option<Strike>,
        }
        let t = use_t("c-moderation");
        match api::send::<Answered>("POST", "/api/admin/moderation/content", &body).await {
            Ok(done) => {
                toast::success(if chosen == "restore" {
                    t.s("moderate-toast-restored", "Restored. The owner has been notified.")
                } else if chosen == "edit" {
                    t.s("moderate-toast-edited", "Saved. The owner has been notified.")
                } else {
                    t.s("moderate-toast-removed", "Removed. The owner has been notified.")
                });
                if done.strike.is_some_and(|strike| strike.auto_banned) {
                    let words = "That strike reached the limit: the account is suspended for 7 days.";
                    Toast::new(Kind::Info, t.s("moderate-toast-autobanned", words)).show();
                }
                open.close();
                then(&chosen);
            }
            Err(error) => {
                let failed = t.s("moderate-toast-error", "That did not go through. Try again.");
                toast::error(super::more::refusal(&error).unwrap_or_else(|| failed.to_owned()));
                set_attr(open.content(), "data-busy", None);
                draw(open.content());
            }
        }
    });
}
