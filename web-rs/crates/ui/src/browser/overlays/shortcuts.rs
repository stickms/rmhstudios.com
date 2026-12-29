//! The sidebar shell's keyboard shortcuts and their `?` sheet (`components/site/KeyboardShortcuts.tsx`). The composer
//! is not here yet: its key goes to the page it stands in for.

use std::cell::{Cell, RefCell};

use leptos::prelude::*;
use serde_json::{Value, json};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use crate::browser::dom::esc;
use crate::browser::{api, storage};
use crate::calc::feed_nav;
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
        NO_WALLET.set(crate::browser::surfaces::hidden().await);
    });
}

fn target_of(id: &str) -> Option<&'static str> {
    Some(match id {
        "site.explore" | "site.go.explore" => "/explore",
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

/// The post keys are off in a dialog or a menu, and while one is open anywhere (`feedKeysOff`).
fn overlaid(target: Option<&Element>) -> bool {
    const INSIDE: &str =
        r#"[role="dialog"], [role="alertdialog"], [role="menu"], [role="listbox"], [aria-modal="true"]"#;
    const OPEN: &str = r#"[role="dialog"]:not([hidden]), [role="alertdialog"]:not([hidden]), [role="menu"]:not([hidden]), [aria-modal="true"]"#;
    target.is_some_and(|t| t.closest(INSIDE).ok().flatten().is_some())
        || document().query_selector(OPEN).ok().flatten().is_some()
}

/// Moves between posts, or presses a button of the one that has focus (`components/feed/feed-nav.tsx`). Saving waits
/// for a card that has the control.
fn feed(id: &str) -> bool {
    let Ok(Some(main)) = document().query_selector("main") else { return false };
    let posts: Vec<HtmlElement> = crate::browser::dom::all(&main, "[data-feed-post]");
    let current = document()
        .active_element()
        .and_then(|a| a.closest("[data-feed-post]").ok().flatten())
        .and_then(|post| posts.iter().position(|p| p.is_same_node(Some(&post))));
    let step = match id {
        "feed.nav.next" => Some(feed_nav::next(current, posts.len())),
        "feed.nav.prev" => Some(feed_nav::previous(current, posts.len())),
        _ => None,
    };
    if let Some(step) = step {
        let Some(mut to) = step else { return false };
        if current.is_none() {
            let edges = posts.iter().map(|p| {
                let rect = p.get_bounding_client_rect();
                (rect.top(), rect.bottom())
            });
            let height = window().inner_height().ok().and_then(|h| h.as_f64()).unwrap_or_default();
            to = feed_nav::first_in_view(edges, height);
        }
        focus_post(&posts[to]);
        return true;
    }
    let Some(post) = current.map(|at| &posts[at]) else { return false };
    if id == "feed.nav.leave" {
        let _ = post.blur();
        return true;
    }
    if id == "feed.nav.open" {
        let Some(to) = post.get_attribute("data-open") else { return false };
        crate::browser::stay::go(&to);
        return true;
    }
    let button = match id {
        "feed.nav.like" => r#"button[data-act="like"]"#,
        "feed.nav.reply" => r#"button[data-act="reply"]"#,
        "feed.nav.repost" => r#"button[data-act="repost"]"#,
        "feed.nav.reveal" => "[data-slot='cw-wrap'] button[aria-controls]",
        _ => return false,
    };
    let Ok(Some(button)) = post.query_selector(button) else { return false };
    button.unchecked_into::<HtmlElement>().click();
    true
}

/// Nothing animates: the key was the whole of the gesture.
fn focus_post(post: &HtmlElement) {
    let quiet = web_sys::FocusOptions::new();
    quiet.set_prevent_scroll(true);
    let _ = post.focus_with_options(&quiet);
    let near = web_sys::ScrollIntoViewOptions::new();
    near.set_block(web_sys::ScrollLogicalPosition::Nearest);
    near.set_behavior(web_sys::ScrollBehavior::Instant);
    post.scroll_into_view_with_scroll_into_view_options(&near);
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
                // In a field only the palette's chord answers.
                live(id)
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
        // A post key with no post to act on is left alone.
        if id.starts_with("feed.") {
            if !typing && !overlaid(target.as_ref()) && feed(id) {
                event.prevent_default();
            }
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
    if id == "site.palette" || id == "site.search" {
        if let Some(sheet) = SHEET_OPEN.take() {
            sheet.close();
        }
        crate::browser::palette();
        return;
    }
    // `~`: Explore over the page being read, but on Explore itself.
    if id == "site.explore" && !crate::browser::explore_modal::on_explore() {
        if let Some(sheet) = SHEET_OPEN.take() {
            sheet.close();
        }
        crate::browser::explore_modal();
        return;
    }
    if id == "site.compose" && !MEMBER.get() {
        return;
    }
    let Some(to) = target_of(id) else { return };
    if let Some(sheet) = SHEET_OPEN.take() {
        sheet.close();
    }
    crate::browser::go(to);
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
