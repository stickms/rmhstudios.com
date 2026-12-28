//! The first visit's choice of language (`components/site/LanguageFirstRunModal.tsx`), after the cookie notice.

use std::cell::Cell;

use leptos::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{Event, HtmlDocument};

use super::{LANG_KEY, LANG_PICKED, seen};
use crate::browser::dom::{self, esc};
use crate::browser::{cookie, page_locale, storage};
use crate::i18n::{URL_LOCALES, is_localized, use_t, with_locale};
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::{DEFAULT_SM, html};

/// `LOCALES` and `LOCALE_LABELS` of `lib/i18n/config.ts`.
const LOCALES: [(&str, &str); 9] = [
    ("en", "English"),
    ("zh", "中文"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
    ("es", "Español"),
    ("fr", "Français"),
    ("pt", "Português"),
    ("ru", "Русский"),
    ("ja", "日本語"),
];

const OPTION: &str = "flex items-center justify-between gap-1 rounded-site-sm px-3 py-2 text-left text-sm transition-colors focus:outline-none focus-visible:ring-2 focus-visible:ring-site-accent/40 ";

pub fn start() {
    if cookie::answered() {
        open();
    }
}

pub fn open() {
    thread_local!(static SHOWN: Cell<bool> = const { Cell::new(false) });
    if seen(LANG_KEY) || SHOWN.replace(true) {
        return;
    }
    let t = use_t("nav");
    let here = page_locale().code;
    let mut label = here;
    let mut options = String::new();
    for (code, name) in LOCALES {
        let active = code == here;
        if active {
            label = name;
        }
        options += &[
            r#"<button type="button" role="option" data-act=""#,
            code,
            r#"" aria-selected=""#,
            if active { "true" } else { "false" },
            r#"" class=""#,
            OPTION,
            if active {
                "bg-site-bg-subtle text-site-text"
            } else {
                "text-site-text-muted hover:bg-site-surface-hover hover:text-site-text"
            },
            r#""><span class="min-w-0 flex-1 truncate">"#,
            name,
            "</span>",
            &if active { markup(Icon::Check, "h-4 w-4 shrink-0 text-site-accent") } else { String::new() },
            "</button>",
        ]
        .concat();
    }
    let body = [
        r#"<div class="mb-4 flex justify-center"><div class="rounded-site border border-site-accent/30 bg-site-bg-subtle p-4">"#,
        &markup(Icon::Globe, "h-7 w-7 text-site-accent"),
        r#"</div></div><h2 data-dialog-title class="t-heading text-center text-xl font-semibold text-site-text">"#,
        &esc(t.s("lang-firstrun-title", "Choose your language")),
        r#"</h2><p class="mx-auto mt-2 max-w-sm text-center text-sm text-site-text-muted">"#,
        &esc(&t.count(
            "lang-firstrun-body",
            "RMH Studios is available in {{count}} language. You can change this any time in Settings.",
            "RMH Studios is available in {{count}} languages. You can change this any time in Settings.",
            LOCALES.len(),
        )),
        r#"</p><div role="listbox" aria-label=""#,
        &esc(t.s("language", "Language")),
        r#"" class="mt-5 grid max-h-64 grid-cols-2 gap-1 overflow-y-auto overscroll-contain p-1.5 [mask-image:linear-gradient(to_bottom,#000_calc(100%-2rem),transparent)] sm:grid-cols-3">"#,
        &options,
        r#"</div><div class="mt-6 flex justify-center">"#,
        &html(
            "default",
            "sm",
            DEFAULT_SM,
            "keep",
            &t.with("lang-firstrun-continue", "Continue in {{lang}}", &[("lang", &label)]),
        ),
        "</div>",
    ]
    .concat();
    let Some(dialog) = Dialog::open(Look::new(dialog::MD), &body, || finish(None)) else { return };
    let open = dialog.clone();
    dialog.on("click", move |_, event: Event| {
        let Some(act) = dom::act(&event) else { return };
        let chosen = LOCALES.iter().map(|(code, _)| *code).find(|code| *code == act);
        if chosen.is_some() || act == "keep" {
            open.close();
            finish(chosen.or(Some(here)));
        }
    });
}

fn finish(chosen: Option<&str>) {
    storage::write(LANG_KEY, "1");
    if let Some(code) = chosen {
        switch(code);
    }
    // The welcome dialog takes the stage now.
    if let Ok(event) = Event::new(LANG_PICKED) {
        let _ = window().dispatch_event(&event);
    }
}

/// `components/i18n/switch-locale.ts`. Here a change of language is always a new document.
fn switch(code: &str) {
    let location = window().location();
    let path = location.pathname().unwrap_or_default();
    let (prefixed, page) = URL_LOCALES
        .into_iter()
        .find_map(|c| {
            let rest = path.strip_prefix('/')?.strip_prefix(c)?;
            (rest.is_empty() || rest.starts_with('/')).then_some((true, if rest.is_empty() { "/" } else { rest }))
        })
        .unwrap_or((false, &path));
    // At a page with one address, choosing the language it is already in saves nothing.
    if code == page_locale().code && !prefixed {
        return;
    }
    let cookie = ["rmh-lang=", code, "; path=/; max-age=31536000; samesite=lax"].concat();
    let _ = document().unchecked_into::<HtmlDocument>().set_cookie(&cookie);
    let next =
        if is_localized(page) && URL_LOCALES.contains(&code) { with_locale(code, page) } else { page.to_owned() };
    if next == path {
        // Saved in the cookie, which decides the language of a page with one address.
        let _ = location.reload();
    } else {
        let rest = location.search().unwrap_or_default() + &location.hash().unwrap_or_default();
        let _ = location.assign(&(next + &rest));
    }
}
