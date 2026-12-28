//! Asking the reader something (`components/ui/{confirm,prompt}-dialog.tsx`, `copy-fallback.tsx`).
//! `confirm(..).await`, `prompt(..).await` and `copy_fallback(..)`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Function, Promise};
use leptos::prelude::*;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Element, HtmlInputElement};

use super::dialog::{self, Dialog, Look};
use crate::browser::dom::{self, esc};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::ui::button::{DANGER, DEFAULT, PRIMARY, html};

#[derive(Default)]
pub struct Confirm {
    /// A short question.
    pub title: String,
    /// What happens if they agree.
    pub description: Option<String>,
    pub confirm_label: Option<String>,
    pub cancel_label: Option<String>,
    /// A red confirm button and a warning triangle.
    pub danger: bool,
}

const INPUT: &str = "flex h-10 w-full rounded-site border border-site-border bg-site-surface px-3 text-base sm:text-sm \
    text-site-text transition-[border-color] duration-(--m1) ease-[ease] placeholder:text-site-text-muted \
    aria-invalid:border-site-danger disabled:cursor-not-allowed disabled:opacity-50";

const UNDESCRIBED: Look = Look { described: false, ..Look::new(dialog::SM) };

/// Waits for the dialog `open` makes to give its answer.
async fn answer(open: impl FnOnce(Function)) -> JsValue {
    let mut open = Some(open);
    let promise = Promise::new(&mut |resolve, _| {
        if let Some(open) = open.take() {
            open(resolve);
        }
    });
    JsFuture::from(promise).await.unwrap_or(JsValue::NULL)
}

fn settle(resolve: &Function, value: &JsValue) {
    let _ = resolve.call1(&JsValue::NULL, value);
}

fn title(classes: &str, inner: &str) -> String {
    [r#"<h2 data-dialog-title class=""#, classes, r#"">"#, inner, "</h2>"].concat()
}

fn footer(first: String, second: String) -> String {
    [r#"<div class=""#, dialog::FOOTER, "\">", &first, &second, "</div>"].concat()
}

/// Whether they agreed. Escape, a press outside and the close button say no.
pub async fn confirm(options: Confirm) -> bool {
    let t = use_t("c-ui");
    let icon = options.danger.then(|| markup(Icon::AlertTriangle, "h-5 w-5 shrink-0 text-site-danger"));
    let heading = [icon.unwrap_or_default(), esc(&options.title)].concat();
    let description = options.description.map(|text| {
        [r#"<p data-dialog-description class="text-sm text-site-text-muted">"#, &esc(&text), "</p>"].concat()
    });
    let cancel = options.cancel_label.unwrap_or_else(|| t.s("cancel", "Cancel").into());
    let agree = options.confirm_label.unwrap_or_else(|| t.s("confirm", "Confirm").into());
    let (variant, class) = if options.danger { ("danger", DANGER) } else { ("default", DEFAULT) };
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        "\">",
        &title("t-heading flex items-center gap-2", &heading),
        &description.unwrap_or_default(),
        "</div>",
        &footer(html("default", "default", DEFAULT, "no", &cancel), html(variant, "default", class, "yes", &agree)),
    ]
    .concat();
    answer(move |resolve| {
        let look = Look::new(dialog::SM);
        let no = resolve.clone();
        let Some(dialog) = Dialog::open(look, &body, move || settle(&no, &false.into())) else {
            return settle(&resolve, &false.into());
        };
        let open = dialog.clone();
        dialog.on("click", move |_, event| {
            let yes = match dom::act(&event).as_deref() {
                Some("yes") => true,
                Some("no") => false,
                _ => return,
            };
            open.close();
            settle(&resolve, &yes.into());
        });
    })
    .await
    .is_truthy()
}

/// What to do with work that exists only on this device (`components/settings/UnsentWorkDialog.tsx`): whether to delete
/// it, or None to stay signed in. `lines` say what there is. Keep takes the focus, as the safe answer.
pub async fn unsent_work(lines: Vec<String>) -> Option<bool> {
    let t = use_t("device-data");
    let rows: String = lines
        .iter()
        .map(|line| [r#"<li class="border-b border-site-border py-2">"#, &esc(line), "</li>"].concat())
        .collect();
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        "\">",
        &title("t-heading", &esc(t.s("unsent-title", "Some of your work exists only on this device"))),
        r#"<p data-dialog-description class="text-sm text-site-text-muted">"#,
        &esc(t.s("unsent-intro", "Keep it, or delete it from this device. Deleting cannot be undone.")),
        r#"</p></div><ul class="t-body border-t border-site-border">"#,
        &rows,
        r#"</ul><div class="flex flex-col-reverse gap-3 sm:items-center sm:gap-4 sm:flex-col-reverse sm:justify-start">"#,
        &html("default", "default", DEFAULT, "cancel", t.s("unsent-cancel", "Cancel")),
        &html("danger", "default", DANGER, "delete", t.s("unsent-delete", "Sign out and delete them")),
        &html("default", "default", DEFAULT, "keep", t.s("unsent-keep", "Sign out and keep them")),
        "</div>",
    ]
    .concat();
    let answer = answer(move |resolve| {
        let cancelled = resolve.clone();
        let Some(dialog) = Dialog::open(Look::new(dialog::SM), &body, move || settle(&cancelled, &JsValue::NULL))
        else {
            return settle(&resolve, &JsValue::NULL);
        };
        if let Some(keep) = dom::find(dialog.content(), "[data-act=keep]") {
            dom::focus(&keep);
        }
        let open = dialog.clone();
        dialog.on("click", move |_, event| {
            let choice = match dom::act(&event).as_deref() {
                Some("delete") => true.into(),
                Some("keep") => false.into(),
                Some("cancel") => JsValue::NULL,
                _ => return,
            };
            open.close();
            settle(&resolve, &choice);
        });
    })
    .await;
    answer.as_bool()
}

pub type Validate = Box<dyn Fn(&str) -> Option<String>>;

#[derive(Default)]
pub struct Prompt {
    /// The question.
    pub title: String,
    /// The field's visible label; without one the title names it.
    pub label: Option<String>,
    /// What the field opens with, selected.
    pub initial_value: String,
    pub confirm_label: Option<String>,
    pub cancel_label: Option<String>,
    /// An already translated reason not to accept the text.
    pub validate: Option<Validate>,
}

thread_local!(static ASKING: RefCell<Option<Dialog>> = const { RefCell::new(None) });

/// What they typed, or `None` if they cancelled. A second prompt cancels the first.
pub async fn prompt(options: Prompt) -> Option<String> {
    if let Some(open) = ASKING.take() {
        open.dismiss();
    }
    let t = use_t("c-ui");
    let name = esc(&options.title);
    let label = options.label.map(|label| {
        [
            r#"<label data-slot="label" class="text-sm font-medium leading-snug tracking-[-0.01em] text-site-text peer-disabled:cursor-not-allowed peer-disabled:opacity-70" for="prompt-input">"#,
            &esc(&label),
            "</label>",
        ]
        .concat()
    });
    let named = if label.is_some() { String::new() } else { [r#" aria-label=""#, &name, "\""].concat() };
    let cancel = options.cancel_label.unwrap_or_else(|| t.s("cancel", "Cancel").into());
    let agree = options.confirm_label.unwrap_or_else(|| t.s("confirm", "Confirm").into());
    let body = [
        r#"<form class="grid gap-5 sm:gap-6"><div class=""#,
        dialog::HEADER,
        "\">",
        &title("t-heading", &name),
        r#"</div><div class="grid gap-2">"#,
        &label.unwrap_or_default(),
        r#"<input data-slot="input" data-autofocus id="prompt-input" class=""#,
        INPUT,
        r#"" autocomplete="off""#,
        &named,
        r#" value=""#,
        &esc(&options.initial_value),
        r#""></div>"#,
        &footer(
            html("default", "default", DEFAULT, "no", &cancel).replacen("<button", r#"<button type="button""#, 1),
            html("primary", "default", PRIMARY, "yes", &agree).replacen("<button", r#"<button type="submit""#, 1),
        ),
        "</form>",
    ]
    .concat();
    let validate = options.validate;
    let answer = answer(move |resolve| {
        let no = resolve.clone();
        let cancelled = move || settle(&no, &JsValue::NULL);
        let Some(dialog) = Dialog::open(UNDESCRIBED, "", cancelled) else {
            return settle(&resolve, &JsValue::NULL);
        };
        // Listen first: filling moves focus into the field, which selects its text.
        dialog.on("focusin", |_, event| {
            if let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
                input.select();
            }
        });
        dialog.fill(&body);
        if let Some(input) = dom::find(dialog.content(), "input") {
            dom::focus(&input);
        }
        dialog.on("input", |content, _| show_error(content, None));
        let open = dialog.clone();
        dialog.on("click", move |_, event| {
            if dom::act(&event).as_deref() == Some("no") {
                open.dismiss();
            }
        });
        let open = dialog.clone();
        dialog.on("submit", move |content, event| {
            event.prevent_default();
            let value = dom::find::<HtmlInputElement>(content, "input").map(|input| input.value());
            let value = value.unwrap_or_default();
            match validate.as_ref().and_then(|validate| validate(&value)) {
                Some(error) => show_error(content, Some(&error)),
                None => {
                    open.close();
                    settle(&resolve, &value.into());
                }
            }
        });
        ASKING.set(Some(dialog));
    })
    .await;
    answer.as_string()
}

fn show_error(content: &Element, error: Option<&str>) {
    let Some(input) = dom::find::<HtmlInputElement>(content, "input") else { return };
    if let Some(old) = dom::find::<Element>(content, "#prompt-error") {
        old.remove();
    }
    let Some(error) = error else {
        let _ = input.remove_attribute("aria-invalid");
        let _ = input.remove_attribute("aria-describedby");
        return;
    };
    let _ = input.set_attribute("aria-invalid", "true");
    let _ = input.set_attribute("aria-describedby", "prompt-error");
    let text = [r#"<p id="prompt-error" role="alert" class="t-meta text-site-danger">"#, &esc(error), "</p>"].concat();
    let _ = input.insert_adjacent_html("afterend", &text);
}

/// The text in a read-only field with a Copy button, for when the clipboard refused it.
pub fn copy_fallback(heading: &str, text: &str) {
    let t = use_t("c-ui");
    let name = esc(heading);
    let body = [
        r#"<div class=""#,
        dialog::HEADER,
        "\">",
        &title("t-heading", &name),
        r#"</div><input data-slot="input" data-autofocus readonly class=""#,
        INPUT,
        r#"" value=""#,
        &esc(text),
        r#"" aria-label=""#,
        &name,
        r#""><p role="status" aria-live="polite" class="t-meta min-h-4 text-site-text-muted"></p>"#,
        &footer(
            html("default", "default", DEFAULT, "dismiss", t.s("close", "Close")),
            html("primary", "default", PRIMARY, "copy", t.s("copy", "Copy")),
        ),
    ]
    .concat();
    let Some(dialog) = Dialog::open(UNDESCRIBED, "", || {}) else { return };
    dialog.on("focusin", |_, event| {
        if let Some(input) = event.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) {
            input.select();
        }
    });
    dialog.fill(&body);
    if let Some(input) = dom::find(dialog.content(), "input") {
        dom::focus(&input);
    }
    let text = text.to_owned();
    let copied = t.s("copied", "Copied");
    let reset = Rc::new(RefCell::new(None::<TimeoutHandle>));
    dialog.on("click", move |content, event| {
        if dom::act(&event).as_deref() != Some("copy") {
            return;
        }
        let (text, status, reset) = (text.clone(), dom::find::<Element>(content, "[role=status]"), reset.clone());
        leptos::task::spawn_local(async move {
            if !write_clipboard(&text).await {
                return;
            }
            let Some(status) = status else { return };
            status.set_text_content(Some(copied));
            if let Some(timer) = reset.take() {
                timer.clear();
            }
            let clear = move || status.set_text_content(None);
            reset.replace(set_timeout_with_handle(clear, Duration::from_secs(2)).ok());
        });
    });
}

/// `useClipboard`: the clipboard, else the old `execCommand` in the same gesture.
async fn write_clipboard(text: &str) -> bool {
    let clipboard = window().navigator().clipboard();
    if !clipboard.is_undefined() && JsFuture::from(clipboard.write_text(text)).await.is_ok() {
        return true;
    }
    let Some(area) = dom::append(r#"<textarea readonly style="position: fixed; opacity: 0;"></textarea>"#) else {
        return false;
    };
    let area: web_sys::HtmlTextAreaElement = area.unchecked_into();
    area.set_value(text);
    area.select();
    let page: web_sys::HtmlDocument = document().unchecked_into();
    let done = page.exec_command("copy").unwrap_or(false);
    area.remove();
    done
}
