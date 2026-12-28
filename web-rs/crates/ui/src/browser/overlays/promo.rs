//! The free month of Max, offered now and then to an eligible member (`components/feed/FreeMonthModal.tsx`).

use std::cell::Cell;

use serde_json::{Value, json};

use super::{ANNOUNCING, WELCOME_KEY, seen};
use crate::browser::dom::{self, esc};
use crate::browser::{api, storage};
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{self, Dialog, Look};
use crate::ui::button::{DEFAULT, GHOST_SM};

const SNOOZE: &str = "rmh-freemonth-snooze";
/// Not the key What's new writes now; React reads this one, so this does too.
const WHATS_NEW_KEY: &str = "rmh-whatsnew-seen-v2";
const DAY: f64 = 24.0 * 60.0 * 60.0 * 1000.0;

fn snooze(days: f64) {
    storage::write(SNOOZE, &dom::number(js_sys::Date::now() + days * DAY));
}

pub fn start(member: bool) {
    let until = storage::read(SNOOZE).map_or(0.0, |v| dom::parsed(&v));
    if !member || !seen(WELCOME_KEY) || !seen(WHATS_NEW_KEY) || js_sys::Date::now() < until {
        return;
    }
    leptos::task::spawn_local(async {
        let offer = api::get::<Value>("/api/promo/free-month").await;
        let eligible = offer.is_ok_and(|o| o["eligible"] == true);
        // Never over the announcement; it is offered next visit.
        if eligible && !ANNOUNCING.get() {
            open();
        }
    });
}

fn icon_box(icon: Icon, class: &str) -> String {
    [
        r#"<div class="mb-4 flex justify-center"><div class="rounded-site border border-site-accent/30 bg-site-bg-subtle p-4">"#,
        &markup(icon, class),
        "</div></div>",
    ]
    .concat()
}

const TEXT: &str = r#"<p class="mx-auto mt-2 max-w-xs text-sm text-site-text-muted">"#;

fn open() {
    let t = use_t("feed");
    let spinner = markup(Icon::Loader2, "");
    let body = [
        &icon_box(Icon::Gift, "h-7 w-7 text-site-accent"),
        r#"<h2 data-dialog-title class="t-heading inline-flex items-center gap-2 text-xl font-semibold text-site-text">"#,
        &markup(Icon::Sparkles, "h-5 w-5 text-site-accent"),
        " ",
        &esc(t.s("offer-title", "A month of Max, on us")),
        "</h2>",
        TEXT,
        &esc(t.s(
            "offer-body",
            "Try RMH Max free for one month — no payment, no card. Unlock the developer API, the profile badge, and more.",
        )),
        r#"</p><div class="mt-6 flex flex-col gap-2"><button data-slot="button" data-variant="default" data-size="default" data-act="claim" class=""#,
        DEFAULT,
        r#" w-full"><span data-slot="button-content" class="inline-grid min-w-0 items-center justify-items-center gap-[inherit]"><span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit]">"#,
        &markup(Icon::Gift, "h-4 w-4"),
        &esc(t.s("claim-free-month", "Claim free month")),
        r#"</span><span class="col-start-1 row-start-1 inline-flex items-center justify-center gap-[inherit] invisible" aria-hidden="true">"#,
        &spinner,
        r#"</span></span></button><button data-slot="button" data-variant="ghost" data-size="sm" data-act="dismiss" class=""#,
        GHOST_SM,
        r#" w-full text-site-text-muted"><span data-slot="button-label" class="contents">"#,
        &esc(t.s("maybe-later", "Maybe later")),
        "</span></button></div>",
    ]
    .concat();
    let claimed = std::rc::Rc::new(Cell::new(false));
    let kept = claimed.clone();
    let dismissed = move || {
        if !kept.get() {
            snooze(4.0);
        }
    };
    let Some(dialog) = Dialog::open(Look::new(dialog::SM_CENTER), &body, dismissed) else { return };
    let open = dialog.clone();
    dialog.on("click", move |content, event| {
        if dom::act(&event).as_deref() != Some("claim") {
            return;
        }
        let Some(button) = dom::find(content, "[data-act=claim]") else { return };
        busy(&button);
        let (open, claimed) = (open.clone(), claimed.clone());
        leptos::task::spawn_local(async move {
            if api::send::<Value>("POST", "/api/promo/free-month", &json!({})).await.is_err() {
                snooze(4.0);
                open.close();
                return;
            }
            // Never offered again, and closing it now must not undo that.
            claimed.set(true);
            snooze(365.0);
            done(&open);
        });
    });
}

fn busy(button: &web_sys::Element) {
    for (name, value) in [("data-loading", ""), ("disabled", ""), ("aria-busy", "true")] {
        let _ = button.set_attribute(name, value);
    }
    let layers = button.first_element_child().map(|c| c.children());
    let Some(layers) = layers else { return };
    if let (Some(label), Some(spinner)) = (layers.item(0), layers.item(1)) {
        let _ = label.class_list().add_1("opacity-0");
        let _ = spinner.class_list().remove_1("invisible");
        if let Some(icon) = spinner.first_element_child() {
            let _ = icon.class_list().add_1("animate-spin");
        }
    }
}

fn done(dialog: &Dialog) {
    let t = use_t("feed");
    let body = [
        &icon_box(Icon::Check, "h-7 w-7 text-site-success"),
        r#"<h2 data-dialog-title class="t-heading text-xl font-semibold text-site-text">"#,
        &esc(t.s("claimed-title", "You’re on Max! 🎉")),
        "</h2>",
        TEXT,
        &esc(t.s("claimed-body", "Your free month of Max is active. Enjoy the perks — including the developer API.")),
        r#"</p><button data-slot="button" data-variant="default" data-size="default" data-act="dismiss" class=""#,
        DEFAULT,
        r#" mt-6 w-full"><span data-slot="button-label" class="contents">"#,
        &esc(t.s("lets-go", "Let’s go")),
        "</span></button>",
    ]
    .concat();
    dialog.fill(&body);
}
