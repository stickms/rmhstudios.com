//! The sidebar shell's keyboard shortcuts and their `?` sheet (`components/site/KeyboardShortcuts.tsx`). The command
//! palette, the composer and Explore's modal are not here yet: their keys go to the pages they stand in for.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use super::localized;
use crate::browser::dom::esc;
use crate::browser::{api, storage};
use crate::i18n::use_t;
use crate::islands::dialog::{Dialog, Look};
use crate::ui::keys::{self, Press};

const KEY: &str = "rmh:keyboard-prefs";
const HELP: &str = "rmh:shortcuts-help";
/// `SEQUENCE_TIMEOUT_MS`.
const TIMEOUT: f64 = 1500.0;

const SHEET: Look = Look {
    scrim: "fixed inset-0 z-hub-overlay glass-scrim",
    bare: true,
    described: false,
    ..Look::new(
        "surface-overlay fixed left-1/2 top-1/2 z-palette max-h-[80dvh] w-[calc(100vw-2rem)] max-w-md -translate-x-1/2 -translate-y-1/2 overflow-y-auto p-4",
    )
};

/// The shortcuts still in play after the keys typed so far, how many, and when the last landed.
type Pending = (Vec<(&'static str, Vec<String>)>, usize, f64);

thread_local! {
    static BOUND: RefCell<Vec<(&'static str, Vec<String>)>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static SHEET_OPEN: RefCell<Option<Dialog>> = const { RefCell::new(None) };
    static MEMBER: Cell<bool> = const { Cell::new(false) };
    /// A self-excluded member is offered no way to the coin pages (W8).
    static NO_WALLET: Cell<bool> = const { Cell::new(false) };
}

pub fn start(member: bool) {
    MEMBER.set(member);
    BOUND.set(keys::bindings(&storage::read_json(KEY).unwrap_or_default()));
    // For as long as the page.
    let _ = window_event_listener_untyped("keydown", |event| pressed(event.unchecked_into()));
    let _ = window_event_listener_untyped(HELP, |_| open());
    if !member {
        return;
    }
    leptos::task::spawn_local(async {
        // The account's choice wins over this browser's copy.
        if let Ok(prefs) = api::get::<Value>("/api/preferences/keyboard").await {
            BOUND.set(keys::bindings(&prefs));
            let kept = json!({ "singleKeys": prefs.get("singleKeys"), "overrides": prefs.get("overrides") });
            storage::write_json(KEY, &kept);
        }
    });
    leptos::task::spawn_local(async {
        if let Ok(surfaces) = api::get::<Value>("/api/settings/play-limits/surfaces").await {
            NO_WALLET.set(surfaces["hidden"] == true);
        }
    });
}

fn target_of(id: &str) -> Option<&'static str> {
    Some(match id {
        "site.palette" | "site.search" | "site.explore" | "site.go.explore" => "/explore",
        "site.compose" => "/share",
        "site.go.home" => "/",
        "site.go.notifications" => "/messages?tab=notifications",
        "site.go.messages" => "/messages",
        "site.go.bookmarks" => "/saves",
        "site.go.library" => "/library",
        "site.go.communities" => "/communities",
        "site.go.wallet" => "/predictions",
        "site.go.progress" => "/progress",
        "site.go.daily" => "/daily",
        "site.go.settings" => "/settings",
        _ => return None,
    })
}

/// Whether this shortcut does anything here.
fn live(id: &str) -> bool {
    !(id == "site.go.wallet" && NO_WALLET.get())
}

fn typing(target: Option<&Element>) -> bool {
    let Some(element) = target.and_then(|t| t.dyn_ref::<HtmlElement>()) else { return false };
    element.is_content_editable()
        || matches!(element.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
        || element.closest("[role=\"textbox\"], [role=\"searchbox\"], [role=\"combobox\"]").ok().flatten().is_some()
}

/// `exploreOpenAllowed`: `~` belongs to a widget that is open.
fn in_layer(target: Option<&Element>) -> bool {
    const LAYER: &str = "[role=\"dialog\"], [role=\"alertdialog\"], [role=\"menu\"], [role=\"listbox\"], [role=\"combobox\"], [aria-modal=\"true\"], [popover]";
    target.is_some_and(|t| t.closest(LAYER).ok().flatten().is_some())
        || document().query_selector("[aria-modal=\"true\"], dialog[open]").ok().flatten().is_some()
        || document().query_selector("[popover]:popover-open").ok().flatten().is_some()
}

fn pressed(event: KeyboardEvent) {
    // An IME composition is typing, and a modifier on its own must not break a sequence.
    let key = event.key();
    if event.is_composing()
        || event.key_code() == 229
        || ["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock"].contains(&key.as_str())
    {
        return;
    }
    let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    let code = event.code();
    let press = Press {
        key: &key,
        code: &code,
        ctrl_or_meta: event.meta_key() || event.ctrl_key(),
        alt: event.alt_key(),
        shift: event.shift_key(),
    };
    let typing = typing(target.as_ref());
    let now = event.time_stamp();
    let held = PENDING.take().filter(|(_, _, at)| !typing && now - at < TIMEOUT);
    let fits = |list: &[(&'static str, Vec<String>)], step: usize| -> Vec<(&'static str, Vec<String>)> {
        list.iter()
            .filter(|(id, keys)| {
                // Post keys need posts, which no page here has yet; in a field only the palette's chord answers.
                live(id)
                    && !id.starts_with("feed.")
                    && (!typing || (*id == "site.palette" && press.ctrl_or_meta))
                    && keys.get(step).is_some_and(|k| keys::matches(k, &press))
            })
            .cloned()
            .collect()
    };
    let mut step = held.as_ref().map_or(0, |(_, step, _)| *step);
    let mut hits = held.as_ref().map_or_else(Vec::new, |(list, step, _)| fits(list, *step));
    // Mid-sequence the next key continues it; a key that fits nothing starts afresh.
    if hits.is_empty() {
        step = 0;
        hits = BOUND.with_borrow(|bound| fits(bound, 0));
    }
    if hits.is_empty() {
        return;
    }
    if let Some((id, _)) = hits.iter().find(|(_, keys)| keys.len() == step + 1) {
        if *id == "site.explore" && (event.repeat() || event.alt_key() || in_layer(target.as_ref())) {
            return;
        }
        event.prevent_default();
        run(id);
        return;
    }
    event.prevent_default();
    PENDING.set(Some((hits, step + 1, now)));
}

fn run(id: &str) {
    if id == "site.help" {
        match SHEET_OPEN.take() {
            Some(sheet) if sheet.is_open() => sheet.dismiss(),
            _ => open(),
        }
        return;
    }
    if id == "site.compose" && !MEMBER.get() {
        return;
    }
    let Some(to) = target_of(id) else { return };
    if let Some(sheet) = SHEET_OPEN.take() {
        sheet.close();
    }
    let _ = window().location().assign(&localized(to));
}

fn open() {
    if SHEET_OPEN.with_borrow(|s| s.as_ref().is_some_and(Dialog::is_open)) {
        return;
    }
    let t = use_t("feed");
    let nav = use_t("feed-keyboard");
    let mac = window().navigator().platform().is_ok_and(|p| ["Mac", "iPhone", "iPad"].iter().any(|m| p.contains(m)));
    let labels = [
        ("site.palette", t.s("kbd-palette", "Command palette")),
        ("site.search", t.s("kbd-search", "Search")),
        ("site.compose", t.s("kbd-compose", "New post")),
        ("site.help", t.s("kbd-help", "Show this overlay")),
        ("site.explore", t.s("explore-shortcut", "Open or close Explore")),
        // No catalog has React's keys for these (`lib/shortcuts/registry.ts`), so it shows the English too.
        ("site.go.home", "Home"),
        ("site.go.explore", "Explore & search"),
        ("site.go.notifications", "Notifications"),
        ("site.go.messages", "Messages"),
        ("site.go.bookmarks", "Saved"),
        ("site.go.library", "Library"),
        ("site.go.communities", "Communities"),
        ("site.go.wallet", "Wallet"),
        ("site.go.progress", "Progress"),
        ("site.go.daily", "Daily puzzles"),
        ("site.go.settings", "Settings"),
        ("feed.nav.next", nav.s("kbd-next", "Next post")),
        ("feed.nav.prev", nav.s("kbd-prev", "Previous post")),
        ("feed.nav.open", nav.s("kbd-open", "Open post")),
        ("feed.nav.like", nav.s("kbd-like", "Like or unlike")),
        ("feed.nav.reply", nav.s("kbd-reply", "Reply")),
        ("feed.nav.repost", nav.s("kbd-repost", "Repost menu")),
        ("feed.nav.save", nav.s("kbd-save", "Save or unsave")),
        ("feed.nav.reveal", nav.s("kbd-reveal", "Show or hide a content warning")),
        ("feed.nav.leave", nav.s("kbd-leave", "Leave post navigation")),
    ];
    let rows = |group: fn(&str) -> bool| -> String {
        BOUND.with_borrow(|bound| {
            bound
                .iter()
                .filter(|(id, _)| group(id) && live(id) && (*id != "site.compose" || MEMBER.get()))
                .map(|(id, keys)| {
                    let label = labels.iter().find(|l| l.0 == *id).map_or(*id, |l| l.1);
                    let mut row = [
                        r#"<li class="flex items-center justify-between gap-4 py-1.5"><span class="text-sm text-site-text-muted">"#,
                        &esc(label),
                        r#"</span><span class="flex items-center gap-1">"#,
                    ]
                    .concat();
                    for cap in keys.iter().flat_map(|step| keys::caps(step, mac)) {
                        row += r#"<kbd class="inline-flex min-w-6 items-center justify-center rounded-site-sm border border-site-border bg-site-bg-subtle px-1.5 py-0.5 text-caption font-medium text-site-text-muted">"#;
                        row += &esc(&cap);
                        row += "</kbd>";
                    }
                    row + "</span></li>"
                })
                .collect()
        })
    };
    let section = |title: &str, margin: &str, list: &str| {
        [
            r#"<h3 class="site-section-label "#,
            margin,
            "\">",
            &esc(title),
            r#"</h3><ul class="mt-1 divide-y divide-site-border/50">"#,
            list,
            "</ul>",
        ]
        .concat()
    };
    let mut body = [
        r#"<h2 data-dialog-title class="text-base font-semibold text-site-text">"#,
        &esc(t.s("kbd-title", "Keyboard shortcuts")),
        "</h2>",
    ]
    .concat();
    let general = rows(|id| !id.starts_with("site.go.") && !id.starts_with("feed."));
    body += &section(t.s("kbd-section-general", "General"), "mt-3", &general);
    let posts = rows(|id| id.starts_with("feed."));
    if !posts.is_empty() {
        body += &section(nav.s("kbd-section-posts", "Posts"), "mt-4", &posts);
        body += r#"<p class="t-meta mt-2">"#;
        body += &esc(nav.s("kbd-hint", "Press j and k to move between posts"));
        body += "</p>";
    }
    let go = rows(|id| id.starts_with("site.go."));
    if !go.is_empty() {
        body += &section(t.s("kbd-section-goto", "Go to"), "mt-4", &go);
    }
    body += r#"<button type="button" data-act="dismiss" class="mt-4 w-full rounded-site border border-site-border px-3 py-2 text-sm font-medium text-site-text-muted transition-colors hover:bg-site-surface-hover hover:text-site-text">"#;
    body += &esc(t.s("kbd-close", "Close"));
    body += "</button>";
    SHEET_OPEN.set(Dialog::open(SHEET, &body, || {}));
}
