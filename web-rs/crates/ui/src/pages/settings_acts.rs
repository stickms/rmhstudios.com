//! What the settings pages that list things share: the list the browser can draw again, its rows and its controls. What
//! the controls do is in `browser/desk.rs`, which reads the `data-` attributes written here.

use leptos::prelude::*;
use serde_json::Value;

use crate::i18n::use_t;
use crate::link::localized;
use crate::ui::history::{switch_class, thumb_class};

/// The list of one page. `part` draws what is inside it again.
pub(super) fn acts(part: &'static str, body: impl IntoView + 'static) -> impl IntoView {
    let t = use_t("feed");
    let failed = t.with("settings-save-failed", "Not saved, so it was put back. {{reason}}", &[("reason", &"%s")]);
    view! {
        <div
            class="desk-acts"
            data-acts=""
            data-part=part
            tabindex="-1"
            data-saved=t.s("settings-saved", "Saved")
            data-failed=failed
            data-lost=t.s("settings-no-answer", "The server did not answer.")
            data-undo-word=use_t("blocked-muted").s("undo", "Undo")
        >
            {body}
        </div>
    }
}

/// A page only a member has anything on.
pub(super) fn signed_out(words: &'static str, back: &'static str) -> impl IntoView {
    let t = use_t("feed");
    let to = ["/login?callbackURL=", &back.replace('/', "%2F")].concat();
    view! {
        <p class="desk-signin">
            <span>{words}</span>
            " "
            <a href=localized(&to)>{t.s("settings-sign-in", "Sign in")}</a>
        </p>
    }
}

/// The list could not be asked for.
pub(super) fn unread(words: &'static str) -> impl IntoView {
    view! { <p class="desk-empty" role="alert">{words}</p> }
}

pub(super) fn empty(title: &'static str, words: Option<&'static str>) -> impl IntoView {
    view! {
        <div class="desk-none">
            <p><b>{title}</b></p>
            {words.map(|words| view! { <p>{words}</p> })}
        </div>
    }
}

/// A switch of a row. `save` is the call, `field` what its state is sent as.
pub(super) struct Toggle {
    pub save: String,
    pub field: &'static str,
    /// What is sent with it, a JSON object.
    pub body: Option<Value>,
    pub on: bool,
    /// What the two states are sent as, when they are words.
    pub as_words: Option<(&'static str, &'static str)>,
    /// The id of what names it, or the name itself.
    pub labelled: Option<String>,
    pub label: Option<String>,
    pub described: Option<String>,
    pub key: String,
}

impl Toggle {
    pub fn new(key: impl Into<String>, save: impl Into<String>, field: &'static str, on: bool) -> Self {
        let (save, key) = (save.into(), key.into());
        Self { save, field, body: None, on, as_words: None, labelled: None, label: None, described: None, key }
    }

    pub fn view(self) -> impl IntoView {
        let t = use_t("feed");
        let (word_on, word_off) = (t.s("settings-switch-on", "On"), t.s("settings-switch-off", "Off"));
        view! {
            <span class="desk-switch">
                <span class="desk-state" aria-hidden="true" data-on=word_on data-off=word_off>
                    {if self.on { word_on } else { word_off }}
                </span>
                <button
                    type="button"
                    role="switch"
                    aria-checked=if self.on { "true" } else { "false" }
                    aria-labelledby=self.labelled
                    aria-label=self.label
                    aria-describedby=self.described
                    data-save=self.save
                    data-field=self.field
                    data-on=self.as_words.map(|(on, _)| on)
                    data-off=self.as_words.map(|(_, off)| off)
                    data-body=self.body.map(|body| body.to_string())
                    data-key=self.key
                    data-slot="switch"
                    class=switch_class(self.on)
                >
                    <span aria-hidden="true" class=thumb_class(self.on)></span>
                </button>
            </span>
        }
    }
}

/// A button that does one thing, asked about first when it cannot be taken back.
#[derive(Default)]
pub(super) struct Act {
    pub at: String,
    pub body: Option<Value>,
    pub label: &'static str,
    /// Its name read out, where the word alone does not say what of.
    pub aria: Option<String>,
    pub key: String,
    /// The question, what follows from yes, and the word that says it.
    pub ask: Option<(String, Option<String>, &'static str)>,
    pub done: Option<String>,
    /// What to say when the server gave no words.
    pub fail: Option<&'static str>,
    /// The call that takes it back, its body, and what to say when that fails.
    pub undo: Option<(&'static str, Value, &'static str)>,
    pub class: &'static str,
    pub disabled: bool,
}

impl Act {
    pub fn view(self) -> impl IntoView {
        let (title, told, ok) = match self.ask {
            Some((title, told, ok)) => (Some(title), told, Some(ok)),
            None => (None, None, None),
        };
        let (undo, undo_body, undo_fail) = match self.undo {
            Some((at, body, fail)) => (Some(at), Some(body.to_string()), Some(fail)),
            None => (None, None, None),
        };
        view! {
            <button
                type="button"
                class=if self.class.is_empty() { crate::ui::button::DEFAULT_SM } else { self.class }
                data-do=self.at
                data-body=self.body.map(|body| body.to_string())
                aria-label=self.aria
                data-key=self.key
                data-ask=title
                data-ask-body=told
                data-ask-ok=ok
                data-done=self.done
                data-fail=self.fail
                data-undo=undo
                data-undo-body=undo_body
                data-undo-fail=undo_fail
                disabled=self.disabled
            >
                {self.label}
            </button>
        }
    }
}

/// The next of a list, from the part that draws it.
pub(super) fn more(path: String, label: &'static str) -> impl IntoView {
    view! { <button type="button" class=crate::ui::button::DEFAULT_SM data-more=path data-key="more">{label}</button> }
}

/// A sentence the browser finishes: its gaps are written `%{name}`, so that the page holds none unfilled.
pub(super) fn gaps(words: &str) -> String {
    words.replace("{{", "%{").replace("}}", "}")
}

pub(super) fn encoded(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(char::from(byte)),
            _ => {
                const HEX: &[u8; 16] = b"0123456789ABCDEF";
                out.push('%');
                out.push(char::from(HEX[usize::from(byte >> 4)]));
                out.push(char::from(HEX[usize::from(byte & 15)]));
            }
        }
    }
    out
}
