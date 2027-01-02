//! What islands share in the browser. Timers and window listeners are Leptos' own (`set_interval_with_handle`,
//! `window_event_listener`).

mod admin;
mod admin_blog;
mod admin_bots;
mod admin_email;
mod admin_lookup;
mod admin_more;
mod admin_ops;
mod admin_people;
mod admin_profiler;
mod admin_publish;
mod admin_queues;
pub mod ago;
mod ahead;
mod album;
mod altimeter;
pub mod api;
mod appearance;
mod arcade;
mod arena;
mod arrange;
pub mod avatar;
mod bedtime;
mod blog;
mod brand_capital;
mod brand_datacenter;
mod brand_deeplink;
mod brand_pmc;
mod brand_rmhtech;
mod build_issues;
mod builds;
pub mod call;
mod canvas;
mod cards;
mod casino;
mod communities;
mod community;
mod community_mod;
mod community_pages;
mod community_tabs;
mod community_tabs_events;
pub mod compose;
mod connections;
pub mod cookie;
mod create;
mod credits;
mod deadlock;
mod deck;
mod deck_masks;
mod deck_sound;
mod design;
mod desk;
mod desk_bulk;
mod desk_saves;
mod developer;
mod developer_explorer;
mod developer_webhooks;
pub mod device_data;
mod dh_rooms;
pub mod dom;
mod door;
mod door_after;
mod door_crop;
mod door_passkey;
mod door_setup;
mod drawer;
mod elections;
mod emoji;
pub mod emoji_table;
mod explore;
pub mod explore_modal;
mod feed_rows;
mod feedback;
mod feeds;
mod follows;
mod games;
mod games_store;
mod gifting;
mod glide;
mod globe;
pub mod grow_panel;
mod handbook;
mod help;
mod history;
mod home;
mod hunt;
pub mod inbox;
mod jams;
mod join;
mod keys_editor;
pub mod lazy;
mod ledger;
mod library;
mod library_admin;
mod library_reading;
mod library_upload;
mod lights_out;
mod marathon;
mod margin;
pub mod menu;
mod messages;
mod moderate_button;
pub mod motion;
mod notices;
mod office;
mod out;
mod outbox;
mod overlays;
mod packs;
mod palette;
mod persona;
mod pile_on;
mod poll;
mod post;
mod post_extras;
mod post_gif;
mod post_kinds;
mod post_links;
mod post_menu;
mod post_page;
mod post_polls;
mod post_unlock;
mod practice;
mod predictions;
mod privacy;
mod profile;
mod profile_crop;
mod profile_dialogs;
mod profile_edit;
mod profile_guestbook;
mod profile_settings;
mod profile_show;
mod profile_showcase;
mod profile_voice;
mod reader;
mod reading;
mod ref_code;
mod referral;
mod report;
mod requests_desk;
mod research;
mod review;
mod rings;
mod roadmap;
mod rum;
mod saves;
mod scrollbars;
mod scrolled;
mod scrolled_to;
mod security;
mod security_desk;
mod security_passkey;
mod select;
/// The list of a `Select`, for a page of another crate.
pub use select::{HEADING as SELECT_HEADING, wire_with as select_list};
mod series;
pub mod session;
mod settings;
mod settings_device;
mod shake;
mod share;
mod shell_data;
mod sign_out_row;
mod site_history;
pub mod socket;
mod spaces;
mod spotlight;
pub mod stay;
mod steam;
pub mod storage;
mod store;
mod story;
mod studio;
mod study;
mod surfaces;
mod sw;
mod swap_reveal;
pub mod tab_badge;
mod talk;
mod talk_group;
mod talk_sheets;
mod theme_studio;
mod time;
mod titles;
mod toolbox;
mod tools;
mod tournament;
mod translate;
mod viewer;

use std::cell::OnceCell;
use std::time::Duration;

use leptos::prelude::*;
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CustomEvent, Element, Event, EventTarget, MouseEvent, VisibilityState};

use crate::i18n::{Catalog, Locale};

/// Reads the page's language before any island asks for it.
pub fn start() {
    report::install();
    page_locale();
    // What stood in for the page while its answers were on their way.
    if let Ok(Some(waited)) = document().query_selector(".page-wait:has(+ *)") {
        // Empty at once, so that nothing starts in it; gone once no arrival it held back could still be running.
        waited.set_inner_html("");
        set_timeout(move || waited.remove(), Duration::from_secs(2));
    }
    leptos::mount::hydrate_islands();
}

/// The member the page is drawn for, named on the shell by the server. None for a signed-out reader.
pub fn member() -> Option<String> {
    document().query_selector(".site-shell[data-member]").ok().flatten()?.get_attribute("data-member")
}

/// Runs what a page does besides its islands, once they are all in place: each part finds the elements it works on, and
/// does nothing on a page without them.
pub fn attach() {
    ago::attach();
    avatar::attach();
    globe::attach();
    if let Some(member) = member() {
        session::keep(member);
        tab_badge::attach();
        when_idle(|| {
            fetch(async {
                lazy::appearance().await?.await;
                Ok(())
            });
        });
        // Anything on the page may ask for the composer, and links to it open it here.
        listen(&document(), "rmh:compose", false, |event| {
            let detail = event.unchecked_into::<CustomEvent>().detail();
            fetch(lazy::compose_dialog(detail));
        });
        listen(&document(), "click", false, |event| {
            let link =
                event.target().and_then(|at| at.dyn_into::<Element>().ok()?.closest("a[href$='/share']").ok()?);
            let click = event.unchecked_ref::<MouseEvent>();
            let elsewhere = click.ctrl_key() || click.meta_key() || click.shift_key() || click.alt_key();
            if link.is_some() && !elsewhere && !event.default_prevented() {
                event.prevent_default();
                fetch(lazy::compose_dialog(JsValue::NULL));
            }
        });
    }
    ahead::attach();
    altimeter::attach();
    margin_column();
    scrolled_to::attach();
    sign_out_row::attach();
    scrolled::attach();
    spotlight::attach();
    scrollbars::attach();
    swap_reveal::attach();
    // It measures a document, and the pages that take this one's place load none.
    if !field(&window(), "__rmhMoved").is_truthy() {
        fetch(lazy::rum());
    }
    sw::attach();
    bedtime::attach();
    shake::attach();
    cookie::attach();
    parts();
    // A call may ring on any page a member has open.
    if member().is_some() && dom::body().is_some_and(|b| b.has_attribute("data-hub")) {
        when_idle(|| fetch(lazy::calls()));
    }
    // For when nothing else is going on; a page is whole without them. Nothing opens over a way in: a dialog takes
    // the focus from a password half typed. React opens none on /arcade either, which is no page of the site shell,
    // and RMH Elections and Med Schools (web-rs/crates/med) are sites of their own, without them.
    if document()
        .query_selector(".el-root[data-el], .sd-stage, [data-arcade], #med-root")
        .is_ok_and(|found| found.is_none())
    {
        when_idle(|| fetch(lazy::overlays()));
    }
}

/// Gives a way in to `crates/client/door.js`, plain JavaScript, as `crates/client/pages.js` does.
fn door_lost() {
    if let Ok(plain) = field(&window(), "__rmhPlainDoor").dyn_into::<js_sys::Function>() {
        let _ = plain.call0(&JsValue::NULL);
    }
}

/// The right-hand column fills itself where the window is wide enough to show it.
fn margin_column() {
    let Ok(Some(wide)) = window().match_media(margin::WIDE) else { return };
    if wide.matches() {
        fetch(lazy::margin());
    } else {
        // More than one call finds the column already started.
        let changed = Closure::<dyn FnMut()>::new(|| {
            if motion::media(margin::WIDE) {
                fetch(lazy::margin());
            }
        });
        wide.set_onchange(Some(changed.into_js_value().unchecked_ref()));
    }
}

/// What only some pages need, on a page that has something for it to work on.
fn parts() {
    let page = document();
    let has = |selector: &str| page.query_selector(selector).is_ok_and(|found| found.is_some());
    if has("[data-album-viewer]") {
        fetch(lazy::album());
    }
    if has("[data-reader]") {
        fetch(lazy::reader());
    }
    if has("[data-desk]") {
        fetch(lazy::admin());
    }
    if has("[data-rf-tools]") {
        fetch(lazy::story());
    }
    if has("[data-release-draft], [data-grants], [data-uploader]") {
        fetch(lazy::admin_publish());
    }
    if has("[data-blog-editor]") {
        fetch(lazy::admin_blog());
    }
    if has("[data-mail-desk]") {
        fetch(lazy::admin_email());
    }
    if has(post::CARD) {
        fetch(lazy::posts());
    }
    if window().location().pathname().is_ok_and(|path| path.starts_with("/news/")) {
        fetch(lazy::reading());
    }
    if has("[data-dl]") {
        fetch(lazy::deadlock());
    }
    if has(".el-root[data-el]") {
        fetch(lazy::elections());
    }
    if has("[data-world-door], [data-copy-code]") {
        fetch(lazy::join());
    }
    if has("[data-gift]") {
        fetch(lazy::gifting());
    }
    if has("[data-packs]") {
        fetch(lazy::packs());
    }
    if has("[data-composer]") {
        fetch(lazy::composer_row());
    }
    if has("[data-slot=home-feed]") {
        fetch(lazy::home());
    }
    if has("[data-steam]") {
        fetch(lazy::steam());
    }
    if has("[data-hubpage]") {
        fetch(lazy::community_pages());
    }
    if has(".mq-page") {
        fetch(lazy::games());
    }
    if has(".tt-page") {
        fetch(lazy::titles());
    }
    if has(".gs") {
        fetch(lazy::games_store());
    }
    if has("[data-arcade]") {
        fetch(lazy::arcade());
    }
    if has("[data-community-page]") {
        fetch(lazy::community());
    }
    if has("[data-ctabs], .ct-reading") {
        fetch(lazy::community_tabs());
    }
    if has("[data-handbook]") {
        fetch(lazy::handbook());
    }
    if has("[data-communities], [data-library]") {
        fetch(lazy::communities());
    }
    if has("[data-reading]") {
        fetch(lazy::library_reading());
    }
    if has("[data-library][data-admin]") {
        fetch(lazy::library_admin());
    }
    // `?add` opens the dialog on arrival.
    let added =
        window().location().search().is_ok_and(|q| q.split(['?', '&']).any(|p| p.split('=').next() == Some("add")));
    if added && has("[data-library]") {
        fetch(lazy::library_upload());
    }
    if has("[data-explore], [data-tag-page]") {
        fetch(lazy::explore());
    }
    match page.query_selector("[data-dev]").ok().flatten().and_then(|at| at.get_attribute("data-dev")).as_deref() {
        Some("keys") => fetch(lazy::developer_keys()),
        Some("webhooks") => fetch(lazy::developer_webhooks()),
        Some("explorer") => fetch(lazy::developer_explorer()),
        _ => {}
    }
    if has("[data-toolbox]") {
        fetch(lazy::tools());
    }
    match page
        .query_selector("[data-tool-part]")
        .ok()
        .flatten()
        .and_then(|t| t.get_attribute("data-tool-part"))
        .as_deref()
    {
        Some("tool_money") => fetch(lazy::tool_money()),
        Some("tool_time") => fetch(lazy::tool_time()),
        Some("tool_chance") => fetch(lazy::tool_chance()),
        Some("tool_text") => fetch(lazy::tool_text()),
        Some("tool_dev") => fetch(lazy::tool_dev()),
        Some("tool_sums") => fetch(lazy::tool_sums()),
        Some("tool_words") => fetch(lazy::tool_words()),
        Some("tool_data") => fetch(lazy::tool_data()),
        Some("tool_colour") => fetch(lazy::tool_colour()),
        Some("tool_format") => fetch(lazy::tool_format()),
        Some("tool_secrets") => fetch(lazy::tool_secrets()),
        Some("tool_clock") => fetch(lazy::tool_clock()),
        Some("tool_inspect") => fetch(lazy::tool_inspect()),
        Some("tool_pictures") => fetch(lazy::tool_pictures()),
        Some("tool_bingo") => fetch(lazy::tool_bingo()),
        Some("tool_metadata") => fetch(lazy::tool_metadata()),
        Some("tool_ocr") => fetch(lazy::tool_ocr()),
        Some("tool_downloader") => fetch(lazy::tool_downloader()),
        Some("tool_pdf") => fetch(lazy::tool_pdf()),
        _ => {}
    }
    if has("[data-community-mod]") {
        fetch(lazy::community_mod());
    }
    if has(".credits[data-slot=credits]") {
        fetch(lazy::credits());
    }
    if has("form.sec-form") {
        fetch(lazy::security());
    }
    if has(".hv-stage") {
        fetch(lazy::drawer());
    }
    if window().location().pathname().as_deref() == Ok("/history") {
        fetch(lazy::history());
    }
    if has(".cr-page [data-gallery], .cr-slate, [data-audience], [data-earnings]") {
        fetch(lazy::create());
    }
    if has(".of-page :is([data-office], .mb-shelf, .ss-script, time[data-local])") {
        fetch(lazy::office());
    }
    if has(".ar-page") {
        fetch(lazy::arena());
    }
    if has(".tn-page[data-id]") {
        fetch(lazy::tournament());
    }
    if has("[data-ledger]") {
        fetch(lazy::ledger());
    }
    if has("[data-cards]") {
        fetch(lazy::cards());
    }
    if has(".lo-page") {
        fetch(lazy::lights_out());
    }
    if has(".cv-body") {
        fetch(lazy::canvas());
    }
    if has(".mr-page") {
        fetch(lazy::marathon());
    }
    if has("[data-hunt]") {
        fetch(lazy::hunt());
    }
    if has(".dep-page") {
        fetch(lazy::predictions());
    }
    match page
        .query_selector("[data-casino]")
        .ok()
        .flatten()
        .and_then(|game| game.get_attribute("data-casino"))
        .as_deref()
    {
        Some("plinko") => fetch(lazy::casino_plinko()),
        Some("blackjack") => fetch(lazy::casino_blackjack()),
        Some("holdem") => fetch(lazy::casino_holdem()),
        Some("baccarat") => fetch(lazy::casino_baccarat()),
        Some("roulette") => fetch(lazy::casino_roulette()),
        Some("watch") => fetch(lazy::casino_watch()),
        _ => {}
    }
    if has("[data-pass]") {
        fetch(lazy::profile());
    }
    if has("[data-door] .door-list") {
        fetch(lazy::follows());
    }
    if has("[data-time]") {
        fetch(lazy::time());
    }
    if has("[data-dh-join], [data-dh-enter], [data-dh-copy], [data-dh-pad]") {
        fetch(lazy::dh_rooms());
    }
    if has("[data-stage]") {
        fetch(async {
            let part = lazy::door().await;
            // Without this part the page is shut: the plain script works it instead.
            if part.is_err() {
                door_lost();
            }
            part
        });
    }
    if has("[data-study]") {
        fetch(lazy::study());
    }
    if has("[data-practice]") {
        fetch(lazy::practice());
    }
    if has("[data-deck-page], [data-deck-editor]") {
        fetch(lazy::deck());
    }
    if has("[data-review]") {
        fetch(lazy::review());
    }
    if has("[data-rings], [data-ring]") {
        fetch(lazy::rings());
    }
    if has("[data-series-index], [data-series]") {
        fetch(lazy::series());
    }
    if has("[data-saves]") {
        fetch(lazy::saves());
    }
    if has("[data-feeds]") {
        fetch(lazy::feeds());
    }
    if has("[data-connections]") {
        fetch(lazy::connections());
    }
    if has("[data-space]") {
        fetch(lazy::spaces());
    }
    if has(".store-body") {
        fetch(lazy::store());
    }
    if has("[data-rm-board]") {
        fetch(lazy::roadmap());
    }
    if has(".tape-page") {
        fetch(lazy::notices());
    }
    if has(".mail-requests") {
        fetch(lazy::requests_desk());
    }
    if has(".talk .talk-pane") {
        fetch(lazy::talk());
    }
    if has(".mail-page .mail-desk") || has(".mail-invite") {
        fetch(lazy::messages());
    }
    if has("[data-blog]") {
        fetch(lazy::blog());
    }
    if has("[data-post-page]") {
        fetch(lazy::post_page());
    }
    if has("[data-build], [data-issues]") {
        fetch(lazy::builds());
    }
    if has("[data-secure]") {
        fetch(lazy::security_desk());
    }
    if has("[data-desk]") {
        fetch(lazy::settings());
    }
    if has("[data-device]") {
        fetch(lazy::device());
    }
    if has("[data-share]") {
        fetch(lazy::share());
    }
    if has("[data-persona]") {
        fetch(lazy::persona());
    }
    if has("[data-profile-settings]") {
        fetch(lazy::profile_settings());
    }
    if has("[data-studio]") {
        fetch(lazy::theme_studio());
    }
    if has("[data-acts]") {
        fetch(lazy::desk());
    }
    if has("[data-keys]") {
        fetch(lazy::keys_editor());
    }
    if has("[data-arrange]") {
        fetch(lazy::arrange());
    }
    if has(".sh-page") {
        fetch(lazy::site_history());
    }
    if has("[data-desk] [data-more]") {
        fetch(lazy::admin_more());
    }
    if has(".hp-page") {
        fetch(lazy::help());
    }
    if has(".po-page") {
        fetch(lazy::pile_on());
    }
    if has(".tr-page") {
        fetch(lazy::translate());
    }
    if has("[data-desk] [data-dk-more]") {
        fetch(lazy::admin_ops());
    }
    if window().location().pathname().as_deref() == Ok("/out") {
        fetch(lazy::out());
    }
    if has(".rr[data-rr-page]") {
        fetch(lazy::research());
    }
    if has(".rmhc-root") {
        fetch(lazy::brand_capital());
    }
    if has(".rmhdc-root") {
        fetch(lazy::brand_datacenter());
    }
    if has(".rmhp-root") {
        fetch(lazy::brand_pmc());
    }
    if has(".dl-root") {
        fetch(lazy::brand_deeplink());
    }
    if has(".tmc-root") {
        fetch(lazy::brand_rmhtech());
    }
    if has(".spatial-design-page") {
        fetch(lazy::design());
    }
    if has("[data-ref-code]") {
        fetch(lazy::ref_code());
    }
}

/// The release notes' "seen" mark (`storageKeyFor(CURRENT_RELEASE)`, `lib/whats-new.ts`).
const WHATS_NEW_SEEN: &str = "rmh-whatsnew-seen-calls-and-packs-v1";

/// Opens or shuts the command palette.
pub fn palette() {
    fetch(lazy::palette());
}

/// Follows a command to `path`. New post is a dialog over the page for a member.
fn go(path: &str) {
    if path == "/share" && member().is_some() {
        return fetch(lazy::compose_dialog(JsValue::NULL));
    }
    stay::go(&localized(path));
}

/// `path` at this document's own language address, where it has one.
fn localized(path: &str) -> String {
    let code = page_locale().code;
    let here = window().location().pathname().unwrap_or_default();
    let prefixed =
        here.strip_prefix('/').and_then(|p| p.strip_prefix(code)).is_some_and(|p| p.is_empty() || p.starts_with('/'));
    if prefixed && crate::i18n::is_localized(path) { crate::i18n::with_locale(code, path) } else { path.to_owned() }
}

/// Fetches a part and starts it. One that cannot be fetched leaves the page as the server drew it.
pub fn fetch(part: impl Future<Output = lazy::Loaded<()>> + 'static) {
    begin(Box::pin(part));
}

/// Not generic, for a page has a hundred parts: each had this in the main file for itself, 28 KB together.
fn begin(part: lazy::Answer<lazy::Loaded<()>>) {
    leptos::task::spawn_local(async move {
        let _ = part.await;
    });
}

/// The language the page was drawn in, with the translations its islands use (`#rmh-words`, written by the server).
pub fn page_locale() -> Locale {
    thread_local!(static LOCALE: OnceCell<Locale> = const { OnceCell::new() });
    LOCALE.with(|locale| {
        *locale.get_or_init(|| {
            let read = || {
                let page = document();
                let code: &'static str = Box::leak(page.document_element()?.get_attribute("lang")?.into_boxed_str());
                let words = page.get_element_by_id("rmh-words")?.text_content()?;
                let catalog: &'static Catalog = Box::leak(Box::new(serde_json::from_str(&words).ok()?));
                Some(Locale::new(code, catalog))
            };
            read().unwrap_or(Locale::ENGLISH)
        })
    })
}

pub fn visible() -> bool {
    document().visibility_state() == VisibilityState::Visible
}

/// Fetches `~`'s part and opens Explore over the page.
pub fn explore_modal() {
    fetch(lazy::explore_modal());
}

/// Runs `then` when the browser has nothing better to do, for work that must not hold up the page.
pub fn when_idle(then: impl Fn() + 'static) {
    // Not in every Safari.
    if js_sys::Reflect::has(&window(), &"requestIdleCallback".into()).unwrap_or(false) {
        // A slow computer that paints all the time is never idle, and must have its shortcuts too.
        let soon = web_sys::IdleRequestOptions::new();
        soon.set_timeout(2000);
        let run = Closure::once_into_js(then);
        let _ = window().request_idle_callback_with_options(run.unchecked_ref(), &soon);
    } else {
        set_timeout(then, Duration::from_millis(200));
    }
}

/// Listens for as long as the page lasts. [`dom::on`] is for one that goes.
pub fn listen(target: &EventTarget, name: &str, capture: bool, heard: impl FnMut(Event) + 'static) {
    let heard = Closure::<dyn FnMut(Event)>::new(heard).into_js_value();
    let _ = target.add_event_listener_with_callback_and_bool(name, heard.unchecked_ref(), capture);
}

/// A property of an object web-sys has no type for, `undefined` when there is none.
pub fn field(object: &JsValue, name: &str) -> JsValue {
    js_sys::Reflect::get(object, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// The page that is being left is not kept for Back: what it shows is no longer so.
pub fn leave_behind() {
    if let Some(body) = dom::body() {
        let _ = body.set_attribute("data-no-keep", "");
    }
}

/// This address again, in place of this entry: nothing stale is left behind it.
pub fn replaced() {
    leave_behind();
    let href = window().location().href().unwrap_or_default();
    let go = field(&window(), "__rmhGo").dyn_into::<js_sys::Function>().ok();
    let options = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&options, &"replace".into(), &true.into());
    let moved = go.is_some_and(|go| go.call2(&JsValue::NULL, &href.as_str().into(), &options).is_ok());
    if !moved {
        let _ = window().location().replace(&href);
    }
}
