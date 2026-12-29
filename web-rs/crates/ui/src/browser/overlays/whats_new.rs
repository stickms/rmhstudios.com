//! The release notes dialog (`components/feed/WhatsNewModal.tsx`, `lib/whats-new.ts`): once per release and browser.
//! The command palette opens it again.

use std::cell::Cell;
use std::time::Duration;

use leptos::prelude::*;

use super::{ANNOUNCING, LANG_KEY, WELCOME_KEY, WHATS_NEW, announcement, localized, seen};
use crate::browser::dom::esc;
use crate::browser::{WHATS_NEW_SEEN as KEY, cookie, storage};
use crate::i18n::use_t;
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::{PRIMARY, html};

const VERSION: &str = "26 / 02";

pub fn start(member: bool) {
    check(member);
}

/// Runs when the page is idle, when the cookie notice is answered and when the announcement closes.
pub fn check(member: bool) {
    thread_local! {
        static SHOWN: Cell<bool> = const { Cell::new(false) };
        static TIMER: Cell<Option<TimeoutHandle>> = const { Cell::new(None) };
    }
    if let Some(timer) = TIMER.take() {
        timer.clear();
    }
    let may = !ANNOUNCING.get()
        && !SHOWN.get()
        && cookie::answered()
        && seen(LANG_KEY)
        && !seen(KEY)
        && (!member || seen(WELCOME_KEY));
    if !may {
        return;
    }
    let show = move || {
        if ANNOUNCING.get() {
            return;
        }
        SHOWN.set(true);
        WHATS_NEW.set(true);
        storage::write(KEY, "1");
        open();
    };
    TIMER.set(set_timeout_with_handle(show, Duration::from_millis(700)).ok());
}

/// Asked for, whether or not it has been seen.
pub fn reopen() {
    storage::write(KEY, "1");
    WHATS_NEW.set(true);
    open();
}

fn open() {
    let t = use_t("feed");
    let changes = [
        (
            t.s("whatsnew-voice-calls-title", "Call each other"),
            t.s(
                "whatsnew-voice-calls-copy",
                "Voice calls, straight from a conversation or someone’s profile. Audio goes directly between the two of you — it never passes through us.",
            ),
        ),
        (
            t.s("whatsnew-upload-privacy-title", "Photos travel lighter"),
            t.s(
                "whatsnew-upload-privacy-copy",
                "Every image you upload is now losslessly re-compressed, and the location your camera quietly attached is stripped before anyone else can read it.",
            ),
        ),
        (
            t.s("whatsnew-translations-title", "In your language"),
            t.s(
                "whatsnew-translations-copy",
                "Thirteen parts of the site — tournaments, wagers, saves, lists, awards and more — were only ever showing English. They speak all sixteen languages now.",
            ),
        ),
    ];
    let rows: String = changes
        .iter()
        .map(|(title, copy)| {
            [
                r#"<li class="border-b border-site-border px-5 py-4 sm:px-6"><h3 class="t-heading">"#,
                &esc(title),
                r#"</h3><p class="t-body mt-1 text-site-text-muted">"#,
                &esc(copy),
                "</p></li>",
            ]
            .concat()
        })
        .collect();
    let body = [
        r#"<div class="px-5 pt-6 sm:px-6"><p class="t-meta pe-10">"#,
        &esc(t.s("whats-new", "What’s new")),
        " · ",
        VERSION,
        r#"</p><h2 data-dialog-title class="t-heading t-title mt-2">"#,
        &esc(t.s("whatsnew-title-calls", "Now you can talk.")),
        r#"</h2><p data-dialog-description class="text-sm t-body mt-2 text-site-text-muted">"#,
        &esc(t.s(
            "whatsnew-subtitle-calls",
            "Voice calls between any two people, lighter and more private uploads, and thirteen more corners of the site in your own language.",
        )),
        r#"</p></div><ol class="mt-5 border-t border-site-border">"#,
        &rows,
        r#"</ol><div class="flex flex-col gap-3 px-5 py-4 sm:flex-row sm:items-center sm:px-6"><a href=""#,
        &esc(&localized("/site-history")),
        r##"#changes" class="text-sm text-site-accent hover:underline">"##,
        &esc(use_t("f-devplatform").s("changelog-link", "Full changelog")),
        "</a>",
        &html("primary", "default", &[PRIMARY, " w-full sm:ml-auto sm:w-auto"].concat(), "dismiss", t.s("whatsnew-dismiss", "Got it")),
        "</div>",
    ]
    .concat();
    let closed = || {
        WHATS_NEW.set(false);
        announcement::check();
    };
    if Dialog::open(Look::new(dialog::XL_FLUSH), &body, closed).is_none() {
        WHATS_NEW.set(false);
    }
}
