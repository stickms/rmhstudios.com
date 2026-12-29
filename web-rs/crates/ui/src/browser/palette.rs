//! The command palette (`components/site/CommandPalette.tsx`): every page, game, app and action by typing, and people
//! and posts from the search. Ctrl or Cmd K, `/` and the globe's Search open it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{JsString, RegExp};
use leptos::prelude::*;
use serde_json::Value;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlInputElement, KeyboardEvent, ScrollIntoViewOptions};

use super::dom::{self, esc, find, set_attr};
use super::shell_data::{self, ShellData};
use super::{api, appearance, storage};
use crate::avatar::{DEFAULT_AVATAR, proxied};
use crate::calc::risk::is_risk_surface;
use crate::calc::search;
use crate::i18n::use_t;
use crate::icons::{Icon, markup};
use crate::islands::dialog::{Dialog, Look};
use crate::islands::{sign_out, toast};

const LOOK: Look = Look {
    scrim: "fixed inset-0 z-hub-overlay glass-scrim",
    bare: true,
    described: false,
    ..Look::new(
        "surface-overlay fixed left-1/2 top-[12dvh] z-palette w-[calc(100vw-2rem)] max-w-xl -translate-x-1/2 overflow-hidden",
    )
};
const ROW: &str = "surface-press flex w-full items-center gap-3 rounded-site-sm px-3 py-2 text-left text-sm";
const ACTIVE: [&str; 2] = ["bg-site-bg-subtle", "text-site-accent"];
const IDLE: &str = "text-site-text-muted";
const LEAD: &str = "h-4 w-4 shrink-0 text-site-text-muted";

/// The sections, in the order they are listed.
const ACTIONS: u8 = 0;
const PAGES: u8 = 1;
const PEOPLE: u8 = 2;
const POSTS: u8 = 3;
const GAMES: u8 = 4;
const APPS: u8 = 5;
const THEMES: u8 = 6;

#[derive(Clone)]
enum Run {
    Go(String),
    Away(String),
    Surprise,
    WhatsNew,
    Shortcuts,
    SignOut,
    Theme(String),
}

#[derive(Clone)]
struct Item {
    id: String,
    label: String,
    keywords: String,
    section: u8,
    /// What stands before the label.
    lead: String,
    sub: Option<String>,
    unread: bool,
    run: Run,
}

#[derive(Default)]
struct Palette {
    dialog: Option<Dialog>,
    data: Option<Rc<ShellData>>,
    handle: Option<String>,
    no_wallet: bool,
    remote: Vec<Item>,
    shown: Vec<Item>,
    active: usize,
    /// The newest search asked for; an older answer is dropped.
    asked: u32,
    timer: Option<TimeoutHandle>,
}

thread_local!(static STATE: RefCell<Palette> = RefCell::default());

pub fn toggle() {
    match STATE.with_borrow(|s| s.dialog.clone()) {
        Some(dialog) if dialog.is_open() => dialog.dismiss(),
        _ => open(),
    }
}

fn open() {
    let t = use_t("feed");
    let title = esc(t.s("palette-title", "Command palette"));
    let body = [
        r#"<h2 class="sr-only" data-dialog-title>"#,
        &title,
        r#"</h2><div class="flex items-center gap-3 border-b border-site-border px-4">"#,
        &markup(Icon::Search, LEAD),
        r#"<input data-autofocus role="combobox" aria-expanded="true" aria-controls="command-palette-list" aria-label=""#,
        &esc(t.s("palette-input-label", "Search pages, games, apps, and actions")),
        r#"" placeholder=""#,
        &esc(t.s("palette-placeholder", "Search pages, people, posts, games…")),
        r#"" class="w-full bg-transparent py-4 text-body-rem text-site-text placeholder:text-site-text-muted focus:outline-none"><kbd class="hidden shrink-0 rounded-[var(--site-radius-sm)] border border-site-border px-1.5 py-0.5 text-micro font-medium uppercase text-site-text-muted sm:block">esc</kbd></div><div id="command-palette-list" role="listbox" aria-label=""#,
        &title,
        r#"" class="max-h-[50dvh] overflow-y-auto p-2"></div>"#,
    ]
    .concat();
    let Some(dialog) = Dialog::open(LOOK, &body, || {}) else { return };
    STATE.with_borrow_mut(|s| {
        s.dialog = Some(dialog.clone());
        s.remote.clear();
        s.active = 0;
        s.asked += 1;
    });
    // The mark the dialog focused by.
    if let Some(input) = find::<Element>(dialog.content(), "input") {
        set_attr(&input, "data-autofocus", None);
    }
    dialog.on("input", |_, _| typed());
    dialog.on("keydown", |_, event| key(event.unchecked_into()));
    dialog.on("click", |_, event| {
        if let Some(at) = row_of(&event) {
            run(at);
        }
    });
    dialog.on("mousemove", |_, event| {
        if let Some(at) = row_of(&event) {
            activate(at);
        }
    });
    draw();
    ask_for_the_rest();
}

/// The catalogue, and what only a member has: their address, and whether the coin pages are theirs to see.
fn ask_for_the_rest() {
    leptos::task::spawn_local(async {
        if let Some(data) = shell_data::load().await {
            STATE.with_borrow_mut(|s| s.data = Some(data));
            draw();
        }
    });
    if super::member().is_none() {
        return;
    }
    leptos::task::spawn_local(async {
        if let Ok(me) = api::get::<Value>("/api/profile/me").await {
            STATE.with_borrow_mut(|s| s.handle = me["handle"].as_str().map(str::to_owned));
            draw();
        }
    });
    leptos::task::spawn_local(async {
        if let Ok(surfaces) = api::get::<Value>("/api/settings/play-limits/surfaces").await {
            STATE.with_borrow_mut(|s| s.no_wallet = surfaces["hidden"] == true);
            draw();
        }
    });
}

fn icon_named(name: &str) -> Icon {
    match name {
        "Home" => Icon::Home,
        "Inbox" => Icon::Inbox,
        "Bell" => Icon::Bell,
        "Bookmark" => Icon::Bookmark,
        "Library" => Icon::Library,
        "Users" => Icon::Users,
        "ShoppingBag" => Icon::ShoppingBag,
        "Gamepad2" => Icon::Gamepad2,
        "TrendingUp" => Icon::TrendingUp,
        "Wand2" => Icon::Wand2,
        "Trophy" => Icon::Trophy,
        "Wallet" => Icon::Wallet,
        "Puzzle" => Icon::Puzzle,
        "Newspaper" => Icon::Newspaper,
        "BookOpen" => Icon::BookOpen,
        "Map" => Icon::Map,
        "Gem" => Icon::Gem,
        "HelpCircle" => Icon::HelpCircle,
        "SlidersHorizontal" => Icon::SlidersHorizontal,
        "KeyRound" => Icon::KeyRound,
        "ShieldUser" => Icon::ShieldUser,
        "Palette" => Icon::Palette,
        "Timer" => Icon::Timer,
        "Coins" => Icon::Coins,
        "Calendar" => Icon::Calendar,
        "Radio" => Icon::Radio,
        "Store" => Icon::Store,
        "Car" => Icon::Car,
        "Shirt" => Icon::Shirt,
        "GraduationCap" => Icon::GraduationCap,
        "Rocket" => Icon::Rocket,
        "Terminal" => Icon::Terminal,
        "Smile" => Icon::Smile,
        "History" => Icon::History,
        "FileText" => Icon::FileText,
        "Sparkles" => Icon::Sparkles,
        "AppWindow" => Icon::AppWindow,
        _ => Icon::Compass,
    }
}

/// Every command there is, in the order an empty search lists them.
fn commands(s: &Palette) -> Vec<Item> {
    let t = use_t("feed");
    let member = super::member().is_some();
    let mut list = Vec::new();
    let mut add = |id: &str, section: u8, label: &str, keywords: &str, lead: String, run: Run| {
        list.push(Item {
            id: id.to_owned(),
            label: label.to_owned(),
            keywords: keywords.to_owned(),
            section,
            lead,
            sub: None,
            unread: false,
            run,
        });
    };
    let go = |href: &str| Run::Go(href.to_owned());
    let lead = |icon| markup(icon, LEAD);
    if member {
        add(
            "action-compose",
            ACTIONS,
            t.s("palette-new-post", "New post"),
            "compose write rmhark tweet share",
            lead(Icon::PenSquare),
            go("/share"),
        );
        add(
            "action-checkin",
            ACTIONS,
            t.s("palette-daily-checkin", "Daily check-in & streaks"),
            "streak coins claim daily reward",
            lead(Icon::Flame),
            go("/progress?tab=today"),
        );
    }
    add(
        "action-surprise",
        ACTIONS,
        use_t("f-discovery").s("surprise-label", "Surprise me"),
        "random surprise shuffle discover stumble game app book build post",
        lead(Icon::Shuffle),
        Run::Surprise,
    );
    add(
        "action-whats-new",
        ACTIONS,
        t.s("palette-whats-new", "What’s new"),
        "whats new release announcement changes updates",
        lead(Icon::Sparkles),
        Run::WhatsNew,
    );
    add(
        "action-shortcuts",
        ACTIONS,
        t.s("palette-shortcuts", "Keyboard shortcuts"),
        "keyboard shortcuts hotkeys keys help",
        lead(Icon::Keyboard),
        Run::Shortcuts,
    );
    if let Some(handle) = &s.handle {
        add(
            "action-profile",
            ACTIONS,
            t.s("palette-my-profile", "My profile"),
            "me account profile page",
            lead(Icon::User),
            go(&["/u/", handle].concat()),
        );
    }
    if member {
        add(
            "action-signout",
            ACTIONS,
            t.s("palette-sign-out", "Sign out"),
            "logout log out leave",
            lead(Icon::LogOut),
            Run::SignOut,
        );
    } else {
        add(
            "action-signin",
            ACTIONS,
            t.s("palette-sign-in", "Sign in"),
            "login log in register sign up account",
            lead(Icon::User),
            go("/login"),
        );
    }
    let Some(data) = &s.data else { return list };
    for page in &data.pages {
        if (page.member && !member) || (s.no_wallet && is_risk_surface(&page.href)) {
            continue;
        }
        let id = ["page-", &page.id].concat();
        add(&id, PAGES, &page.title, &page.keywords, lead(icon_named(&page.icon)), go(&page.href));
    }
    for game in &data.games {
        let id = ["game-", &game.id].concat();
        add(&id, GAMES, &game.title, &game.keywords, lead(Icon::Gamepad2), go(&game.href));
    }
    for app in &data.apps {
        let id = ["app-", &app.id].concat();
        let run = if app.href.starts_with('/') { go(&app.href) } else { Run::Away(app.href.clone()) };
        add(&id, APPS, &app.title, &app.keywords, lead(Icon::LayoutGrid), run);
    }
    for style in &data.styles {
        let id = ["theme-", &style.id].concat();
        let label = t.with("palette-theme", "Theme: {{name}}", &[("name", &style.label)]);
        let keywords = ["theme style appearance ", &style.group, " ", &style.label].concat();
        let glyph = [
            r#"<span class="w-4 shrink-0 text-center text-sm leading-none" aria-hidden="true">"#,
            &esc(&style.icon),
            "</span>",
        ]
        .concat();
        add(&id, THEMES, &label, &keywords, glyph, Run::Theme(style.id.clone()));
    }
    // What's new, unread until this release's notes have been seen.
    if storage::read(super::WHATS_NEW_SEEN).is_none()
        && let Some(item) = list.iter_mut().find(|item| matches!(item.run, Run::WhatsNew))
    {
        item.unread = true;
    }
    list
}

/// Lower-case, without accents: what the scoring reads.
fn fold(text: &str) -> String {
    let marks = RegExp::new(r"\p{Diacritic}", "gu");
    String::from(JsString::from(text).normalize("NFKD").replace_by_pattern(&marks, ""))
}

fn query() -> String {
    STATE
        .with_borrow(|s| s.dialog.clone())
        .and_then(|d| find::<HtmlInputElement>(d.content(), "input"))
        .map(|input| input.value())
        .unwrap_or_default()
}

/// The commands for what is typed, grouped by section and best first within it.
fn matching(s: &Palette, raw: &str) -> Vec<Item> {
    let commands = commands(s);
    let mut found: Vec<Item> = if raw.trim().is_empty() {
        commands.into_iter().filter(|c| c.section <= PAGES).collect()
    } else {
        let wanted = search::query(&fold(raw));
        let mut scored: Vec<(f64, Item)> = commands
            .into_iter()
            .map(|c| {
                let label = search::words(&fold(&c.label));
                let keywords = search::words(&fold(&c.keywords));
                (search::record(&wanted, &[(&label, 1.0), (&keywords, 0.6)]), c)
            })
            .filter(|(score, _)| !wanted.is_empty() && *score >= search::MATCH_FLOOR)
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        scored.into_iter().map(|(_, c)| c).chain(s.remote.iter().cloned()).collect()
    };
    // A stable sort: within a section the order above stands.
    found.sort_by_key(|c| c.section);
    found
}

fn row(item: &Item, at: usize, active: bool) -> String {
    let selected = if active { "true" } else { "false" };
    let tone = if active { ACTIVE.join(" ") } else { IDLE.to_owned() };
    let mut row = [
        r#"<button id=""#,
        &esc(&item.id),
        r#"" data-index=""#,
        &dom::number(at as f64),
        r#"" role="option" aria-selected=""#,
        selected,
        r#"" class=""#,
        ROW,
        " ",
        &tone,
        "\">",
        &item.lead,
        r#"<span class="min-w-0 flex-1 truncate">"#,
        &esc(&item.label),
    ]
    .concat();
    if let Some(sub) = &item.sub {
        row += &[r#"<span class="ml-1.5 text-xs text-site-text-muted">"#, &esc(sub), "</span>"].concat();
    }
    row += "</span>";
    if item.unread {
        row += r#"<span class="size-2 shrink-0 rounded-full bg-site-accent" aria-hidden="true"></span><span class="sr-only">"#;
        row += &esc(use_t("feed").s("palette-unread", "Unread"));
        row += "</span>";
    }
    if active {
        row += &enter();
    }
    row + "</button>"
}

fn enter() -> String {
    markup(Icon::CornerDownLeft, "h-3.5 w-3.5 shrink-0 text-site-text-muted")
}

fn heading(section: u8) -> &'static str {
    let t = use_t("feed");
    match section {
        ACTIONS => t.s("palette-section-actions", "Actions"),
        PAGES => t.s("palette-section-pages", "Pages"),
        PEOPLE => t.s("palette-section-people", "People"),
        POSTS => t.s("palette-section-posts", "Posts"),
        GAMES => t.s("palette-section-games", "Games"),
        APPS => t.s("palette-section-apps", "Apps"),
        _ => t.s("palette-section-themes", "Themes"),
    }
}

fn list() -> Option<Element> {
    STATE.with_borrow(|s| s.dialog.as_ref().and_then(|d| find(d.content(), "#command-palette-list")))
}

fn draw() {
    let raw = query();
    let Some(list) = list() else { return };
    let (shown, active) = STATE.with_borrow_mut(|s| {
        s.shown = matching(s, &raw);
        s.active = s.active.min(s.shown.len().saturating_sub(1));
        (s.shown.clone(), s.active)
    });
    let mut html = String::new();
    if shown.is_empty() {
        html = [
            r#"<p class="px-3 py-8 text-center text-sm text-site-text-muted">"#,
            &esc(use_t("feed").s("palette-no-results", "No results. Try a different search.")),
            "</p>",
        ]
        .concat();
    }
    let mut section = None;
    for (at, item) in shown.iter().enumerate() {
        if section != Some(item.section) {
            if section.is_some() {
                html += "</div>";
            }
            section = Some(item.section);
            html += r#"<div class="mb-1"><p class="px-3 pb-1 pt-2 text-xs font-semibold text-site-text-muted">"#;
            html += &esc(heading(item.section));
            html += "</p>";
        }
        html += &row(item, at, at == active);
    }
    if section.is_some() {
        html += "</div>";
    }
    list.set_inner_html(&html);
    named(&shown, active);
}

/// Tells a screen reader which option the arrows are on.
fn named(shown: &[Item], active: usize) {
    let Some(input) = STATE.with_borrow(|s| s.dialog.as_ref().and_then(|d| find::<Element>(d.content(), "input")))
    else {
        return;
    };
    set_attr(&input, "aria-activedescendant", shown.get(active).map(|item| item.id.as_str()));
}

fn activate(at: usize) {
    let Some(list) = list() else { return };
    let was = STATE.with_borrow(|s| s.active);
    if was == at {
        return;
    }
    STATE.with_borrow_mut(|s| s.active = at);
    for (index, on) in [(was, false), (at, true)] {
        let selector = [r#"[data-index=""#, &dom::number(index as f64), r#""]"#].concat();
        let Some(row) = find::<Element>(&list, &selector) else { continue };
        let classes = row.class_list();
        for class in ACTIVE {
            let _ = classes.toggle_with_force(class, on);
        }
        let _ = classes.toggle_with_force(IDLE, !on);
        set_attr(&row, "aria-selected", Some(if on { "true" } else { "false" }));
        if on {
            let _ = row.insert_adjacent_html("beforeend", &enter());
            let options = ScrollIntoViewOptions::new();
            options.set_block(web_sys::ScrollLogicalPosition::Nearest);
            row.scroll_into_view_with_scroll_into_view_options(&options);
        } else if let Some(mark) = find::<Element>(&row, ".lucide-corner-down-left") {
            mark.remove();
        }
    }
    STATE.with_borrow(|s| named(&s.shown, at));
}

fn row_of(event: &Event) -> Option<usize> {
    let target = event.target()?.dyn_into::<Element>().ok()?;
    target.closest("[data-index]").ok()??.get_attribute("data-index")?.parse().ok()
}

fn key(event: KeyboardEvent) {
    let from_field = event.target().is_some_and(|t| t.dyn_ref::<HtmlInputElement>().is_some());
    if !from_field || event.is_composing() {
        return;
    }
    let (at, count) = STATE.with_borrow(|s| (s.active, s.shown.len()));
    match event.key().as_str() {
        "ArrowDown" if count > 0 => activate((at + 1).min(count - 1)),
        "ArrowUp" => activate(at.saturating_sub(1)),
        "Enter" => run(at),
        _ => return,
    }
    event.prevent_default();
}

fn typed() {
    let raw = query();
    let asked = STATE.with_borrow_mut(|s| {
        s.active = 0;
        s.asked += 1;
        if let Some(timer) = s.timer.take() {
            timer.clear();
        }
        if raw.trim().chars().count() < 2 {
            s.remote.clear();
        }
        s.asked
    });
    draw();
    let q = raw.trim().to_owned();
    if q.chars().count() < 2 {
        return;
    }
    let timer = set_timeout_with_handle(move || search_for(q, asked), Duration::from_millis(200));
    STATE.with_borrow_mut(|s| s.timer = timer.ok());
}

fn search_for(q: String, asked: u32) {
    leptos::task::spawn_local(async move {
        let path = ["/api/search?q=", &String::from(js_sys::encode_uri_component(&q))].concat();
        let Ok(found) = api::get::<Value>(&path).await else { return };
        let current = STATE.with_borrow_mut(|s| {
            let current = s.asked == asked;
            if current {
                s.remote = people(&found);
                s.remote.extend(posts(&found));
            }
            current
        });
        if current {
            draw();
        }
    });
}

fn hits<'a>(found: &'a Value, kind: &str) -> impl Iterator<Item = &'a Value> {
    found[kind].as_array().into_iter().flatten().take(5)
}

fn face(src: Option<&str>) -> String {
    let src = match src {
        Some(src) if src.starts_with("http") => proxied(src, 160),
        Some(src) if !src.is_empty() => src.to_owned(),
        _ => DEFAULT_AVATAR.to_owned(),
    };
    [
        r#"<img data-slot="avatar" alt="" loading="lazy" decoding="async" width="20" height="20" class="shrink-0 size-5 rounded-full object-cover" src=""#,
        &esc(&src),
        "\">",
    ]
    .concat()
}

fn found(id: String, label: String, sub: Option<String>, section: u8, lead: String, href: String) -> Item {
    Item { id, label, keywords: String::new(), section, lead, sub, unread: false, run: Run::Go(href) }
}

fn people(answer: &Value) -> Vec<Item> {
    hits(answer, "people")
        .map(|u| {
            let text = |key: &str| u[key].as_str().filter(|v| !v.is_empty());
            let id = text("id").unwrap_or_default();
            let label = text("name")
                .or_else(|| text("handle"))
                .map_or_else(|| use_t("feed").s("palette-user", "User").to_owned(), str::to_owned);
            let sub = text("handle").map(|handle| ["@", handle].concat());
            let href = ["/u/", text("handle").unwrap_or(id)].concat();
            found(["person-", id].concat(), label, sub, PEOPLE, face(text("image")), href)
        })
        .collect()
}

fn posts(answer: &Value) -> Vec<Item> {
    hits(answer, "posts")
        .map(|p| {
            let id = p["id"].as_str().unwrap_or_default();
            let content = p["content"].as_str().unwrap_or_default();
            let mut label: String = content.chars().take(80).collect();
            if label.len() < content.len() {
                label.push('…');
            }
            let sub = p["user"]["name"].as_str().map(str::to_owned);
            let by = p["user"]["handle"].as_str().unwrap_or("_");
            let href = ["/u/", by, "/post/", id].concat();
            found(["post-", id].concat(), label, sub, POSTS, String::new(), href)
        })
        .collect()
}

fn run(at: usize) {
    let (run, data, dialog) =
        STATE.with_borrow(|s| (s.shown.get(at).map(|item| item.run.clone()), s.data.clone(), s.dialog.clone()));
    let (Some(run), Some(dialog)) = (run, dialog) else { return };
    dialog.close();
    match run {
        Run::Go(href) => super::go(&href),
        Run::Away(href) => {
            let _ = window().open_with_url_and_target_and_features(&href, "_blank", "noopener,noreferrer");
        }
        Run::Surprise => surprise(),
        Run::WhatsNew => tell("rmh:whats-new"),
        Run::Shortcuts => tell("rmh:shortcuts-help"),
        Run::SignOut => sign_out::begin(None),
        Run::Theme(id) => {
            if let Some(data) = data {
                appearance::choose(&data, &id);
            }
        }
    }
}

/// Asks the shell's overlays, which are on the page by now, to open one of theirs.
fn tell(name: &str) {
    // After the palette has gone, so the dialog that opens hands focus back to the right place.
    let name = name.to_owned();
    set_timeout(
        move || {
            if let Ok(event) = Event::new(&name) {
                let _ = window().dispatch_event(&event);
            }
        },
        Duration::from_millis(250),
    );
}

/// One place at random, not the one just shown (`components/discovery/useSurprise.ts`).
fn surprise() {
    const LAST: &str = "rmh:surprise-last";
    leptos::task::spawn_local(async {
        let session = window().session_storage().ok().flatten();
        let mut path = "/api/discovery/surprise".to_owned();
        if let Some(last) = session.as_ref().and_then(|s| s.get_item(LAST).ok().flatten()) {
            path += "?not=";
            path += &String::from(js_sys::encode_uri_component(&last));
        }
        match api::get::<Value>(&path).await {
            Ok(pick) if pick["href"].is_string() => {
                if let (Some(session), Some(id)) = (session, pick["id"].as_str()) {
                    let _ = session.set_item(LAST, id);
                }
                super::go(pick["href"].as_str().unwrap_or("/"));
            }
            _ => {
                let t = use_t("f-discovery");
                toast::error(t.s("surprise-failed", "Nothing to show right now. Try again."));
            }
        }
    });
}
