//! Internet Explorer (`IEApp.tsx`). It draws its own `about:` pages, frames pages of this site alone, sandboxed, and
//! never loads anyone else's: those open in a real tab, when asked. `javascript:`, `data:` and all other schemes are
//! refused.

use kit::{Html, T};
use maud::html;
use serde::{Deserialize, Serialize};

use super::field::{self, Frame, glyph};
use crate::engine::apps::AppId;
use crate::engine::date;
use crate::engine::os::{Params, params};
use crate::engine::schedule::{self, PlanEntry};
use crate::engine::state::{Entry as Title, State};
use crate::ui::app::{App, At, Ctx};
use crate::ui::dom;
use crate::ui::icons::icon;
use crate::ui::sfx::Sfx;

const HOME_URL: &str = "about:home";

const FAVORITES: [(&str, &str); 5] =
    [("RMH Studios", "/"), ("Blog", "/blog"), ("News", "/news"), ("Games", "/games"), ("Library", "/library")];

const BACK: &str = "m12 19-7-7 7-7M19 12H5";
const FORWARD: &str = "M5 12h14m-7-7 7 7-7 7";
const SEARCH: &str = "m21 21-4.3-4.3M19 11a8 8 0 1 1-16 0 8 8 0 0 1 16 0";
const HOUSE: &str = "M15 21v-8a1 1 0 0 0-1-1h-4a1 1 0 0 0-1 1v8M3 10a2 2 0 0 1 .7-1.5l7-6a2 2 0 0 1 2.6 0l7 6A2 2 0 0 1 21 10v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z";
const AGAIN: &str = "M21 12a9 9 0 1 1-9-9c2.5 0 4.9 1 6.7 2.7L21 8M21 3v5h-5";
const CROSS: &str = "M18 6 6 18M6 6l12 12";
const STAR: &str = "M12 2l3.1 6.3 6.9 1-5 4.9 1.2 6.8-6.2-3.2L5.8 21 7 14.2 2 9.3l6.9-1z";

#[derive(Clone, Debug, PartialEq)]
pub enum Page {
    Home,
    Blank,
    Sandbox,
    /// A page of this site, by its path: all that ever reaches the frame.
    Site(String),
    External,
    /// Dunesday itself.
    Inside,
    Invalid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub page: Page,
    pub url: String,
}

/// `^[a-z][a-z0-9+.-]*:`.
fn has_scheme(text: &str) -> bool {
    text.split_once(':').is_some_and(|(s, _)| {
        s.starts_with(|c: char| c.is_ascii_alphabetic())
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+.-".contains(&b))
    })
}

/// `^[^\s/]+\.[a-z]{2,}(/|$)`.
fn looks_like_host(text: &str) -> bool {
    let host = text.split('/').next().unwrap_or_default();
    !host.contains(char::is_whitespace)
        && host.rsplit_once('.').is_some_and(|(before, last)| {
            !before.is_empty() && last.len() >= 2 && last.bytes().all(|b| b.is_ascii_alphabetic())
        })
}

/// What was typed into the address bar.
pub fn classify(raw: &str, origin: &str) -> Target {
    let input = raw.trim();
    let own = |page, url: &str| Target { page, url: url.to_owned() };
    let lower = input.to_ascii_lowercase();
    match lower.as_str() {
        "" | "about:" | "about:home" | "about:start" => return own(Page::Home, HOME_URL),
        "about:blank" => return own(Page::Blank, "about:blank"),
        "about:sandbox" => return own(Page::Sandbox, "about:sandbox"),
        _ => {}
    }
    let invalid = || own(Page::Invalid, input);
    let parsed = if input.starts_with('/') {
        field::url(input, Some(origin))
    } else if has_scheme(input) {
        field::url(input, None)
    } else if looks_like_host(input) {
        field::url(&["https://", input].concat(), None)
    } else {
        None
    };
    let Some(url) = parsed.filter(|u| u.protocol == "http:" || u.protocol == "https:") else { return invalid() };
    let host = url.hostname.to_ascii_lowercase();
    let ours = url.origin == origin || host == "rmhstudios.com" || host.ends_with(".rmhstudios.com");
    if !ours {
        return own(Page::External, &url.href);
    }
    let name = url.pathname.to_ascii_lowercase();
    if name.strip_prefix("/dunesday").is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?', '#'])) {
        return own(Page::Inside, &url.href);
    }
    // A path that begins `//` would name another host to the frame.
    if url.pathname.starts_with("//") {
        return invalid();
    }
    let path = [url.pathname, url.search, url.hash].concat();
    let whole = [origin, &path].concat();
    Target { page: Page::Site(path), url: whole }
}

#[derive(Serialize, Deserialize)]
pub enum Msg {
    Go(String),
    Step(i64),
    Typed(String),
    Submit,
    Refresh,
    /// A look at the frame, for the look that was begun by this navigation.
    Look(u32),
    Query(String),
    Find,
    Properties(String),
    Player,
    Planner,
    Outside(String),
}

pub struct Ie {
    history: Vec<Target>,
    cursor: usize,
    address: String,
    loading: bool,
    title: String,
    reloads: u32,
    /// What the home page searches for.
    query: String,
    looking: u32,
}

fn results<'a>(all: &'a [Title], query: &str) -> Vec<&'a Title> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    all.iter()
        .filter(|x| x.title.to_lowercase().contains(&query) || x.hook.to_lowercase().contains(&query))
        .take(8)
        .collect()
}

/// A night's entry in words (`useEntryLabel`).
fn label(t: T, state: &State, entry: &PlanEntry) -> String {
    let title = state.title(&entry.title_id).map_or_else(|| entry.title_id.clone(), |x| x.title);
    match (entry.episodes, entry.part) {
        (Some([a, b]), _) if a == b => t.with("entry-ep", "{{title}} · Ep {{a}}", &[("title", &title), ("a", &a)]),
        (Some([a, b]), _) => {
            t.with("entry-eps", "{{title}} · Ep {{a}}–{{b}}", &[("title", &title), ("a", &a), ("b", &b)])
        }
        (None, Some([a, b])) => {
            t.with("entry-part", "{{title}} · Part {{a}} of {{b}}", &[("title", &title), ("a", &a), ("b", &b)])
        }
        (None, None) => return title,
    }
    .into_owned()
}

impl Ie {
    fn page(&self) -> &Target {
        &self.history[self.cursor]
    }

    /// Looks at the frame for as long as it shows a page of the site.
    fn look(&mut self, ctx: &mut Ctx<Msg>) {
        self.looking += 1;
        if matches!(self.page().page, Page::Site(_)) {
            ctx.tick(250.0, Msg::Look(self.looking));
        }
    }

    fn show(&mut self) {
        let page = &self.history[self.cursor];
        self.address.clone_from(&page.url);
        self.loading = matches!(page.page, Page::Site(_));
    }

    fn go(&mut self, raw: &str, ctx: &mut Ctx<Msg>) {
        self.history.truncate(self.cursor + 1);
        self.history.push(classify(raw, &field::origin()));
        self.cursor += 1;
        self.title.clear();
        self.show();
        ctx.sfx(Sfx::Tick);
        self.look(ctx);
    }

    /// The frame's own links are followed into the address bar and the history.
    fn loaded(&mut self, path: String, title: String, ctx: &mut Ctx<Msg>) {
        self.loading = false;
        self.title = title;
        let Page::Site(shown) = &self.page().page else { return };
        if *shown == path {
            return;
        }
        let next = classify(&path, &field::origin());
        if next.page == Page::Inside {
            // A link inside the frame led back to Dunesday: that is not shown within itself.
            return self.go(&path, ctx);
        }
        self.history.truncate(self.cursor + 1);
        self.address.clone_from(&next.url);
        self.history.push(next);
        self.cursor += 1;
        self.look(ctx);
    }

    fn display(&self, t: T) -> String {
        let page = self.page();
        match page.page {
            Page::Home => t.s("ie-home-title", "Dunesday Home"),
            Page::Sandbox => t.s("ie-sandbox-title", "About the sandbox"),
            Page::Blank => "about:blank",
            Page::Site(_) if !self.title.is_empty() => &self.title,
            Page::Site(_) => &page.url,
            Page::External => t.s("ie-external-title", "Leaving the sandbox"),
            Page::Inside | Page::Invalid => t.s("ie-cannot-display", "Internet Explorer cannot display the webpage"),
        }
        .to_owned()
    }

    fn retitle(&self, ctx: &mut Ctx<Msg>) {
        let t = ctx.desk.words();
        let page = self.display(t);
        let title = t.with("ie-window-title", "{{page}} - Windows Internet Explorer", &[("page", &page)]);
        ctx.title(title.into_owned());
    }

    fn home(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let book = &at.desk.book;
        let state = &book.state;
        let all = state.all_titles();
        let found = results(&all, &self.query);
        let next = book.plan.days.iter().find(|d| d.date >= book.today && !d.entries.is_empty());
        let placeholder = t.s("ie-search-ph", "Search the watch list");
        let today = dom::date_text(at.desk.now, &[("weekday", "long"), ("month", "long"), ("day", "numeric")]);
        let left = schedule::minutes(book.remaining_minutes);
        html! {
            div class="ds-ie-home" data-key="home" {
                header class="ds-ie-home-hero" {
                    h1 { (t.s("ie-home-heading", "Dunesday Home")) }
                    p { (today) }
                    form class="ds-ie-home-search" role="search" data-submit=(at.act(Msg::Find)) {
                        input type="search" value=(self.query) data-input=(at.act(Msg::Query("$value".into())))
                            placeholder=(placeholder) aria-label=(placeholder);
                        button type="submit" class="ds-btn7" aria-label=(t.s("ie-search", "Search")) { (glyph(SEARCH, 16)) }
                    }
                    @if !found.is_empty() {
                        ul class="ds-ie-results" {
                            @for x in &found {
                                li data-key=(x.id) {
                                    button type="button" data-do=(at.act(Msg::Properties(x.id.clone()))) {
                                        (icon(if state.is_watched(x) { "film-watched" } else if x.kind == "series" { "series" } else { "film" }, 20))
                                        span {
                                            strong { (x.title) }
                                            small {
                                                (x.released.get(..4).unwrap_or(x.released)) " · " (schedule::minutes(x.minutes))
                                                @if !state.is_included(x) { " · " (t.s("status-excluded", "Not in plan")) }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                div class="ds-ie-home-grid" {
                    section class="ds-ie-card" {
                        h2 { (t.s("ie-tonight", "Up next")) }
                        @if let Some(day) = next {
                            p class="ds-ie-muted" {
                                (dom::date_text(
                                    (date::parse(&day.date) as f64 + 0.5) * 86_400_000.0,
                                    &[("weekday", "long"), ("month", "short"), ("day", "numeric")],
                                ))
                            }
                            ul { @for entry in &day.entries { li { (label(t, state, entry)) } } }
                        } @else {
                            p { (t.s("ie-nothing-next", "Nothing scheduled — you’re all caught up.")) }
                        }
                        button type="button" class="ds-btn7" data-do=(at.act(Msg::Player)) {
                            (t.s("ie-open-player", "Open tonight in Media Player"))
                        }
                    }
                    section class="ds-ie-card" {
                        h2 { (t.s("ie-progress", "Your marathon")) }
                        p class="ds-ie-big" { (kit::js::short(book.pct)) "%" }
                        p class="ds-ie-muted" { (t.with("ie-left", "{{time}} left to watch", &[("time", &left)])) }
                        button type="button" class="ds-btn7" data-do=(at.act(Msg::Planner)) {
                            (t.s("ie-open-planner", "Open the planner"))
                        }
                    }
                    section class="ds-ie-card" {
                        h2 { (t.s("ie-around", "Around RMH Studios")) }
                        ul class="ds-ie-links" {
                            @for (name, url) in FAVORITES {
                                li { button type="button" data-do=(at.act(Msg::Go(url.to_owned()))) { (name) } }
                            }
                        }
                    }
                }
            }
        }
    }

    fn external(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let url = &self.page().url;
        let host = field::url(url, None).map_or_else(|| url.clone(), |u| u.hostname);
        let text = "Dunesday 7 doesn’t load other websites inside itself. You can open {{host}} in a real browser tab instead — it won’t be able to see anything on this desktop.";
        html! {
            article class="ds-ie-doc ds-ie-doc--warn" data-key="external" {
                h1 { (icon("shield", 28)) (t.s("ie-ext-heading", "This website is outside the sandbox")) }
                p { (t.with("ie-ext-text", text, &[("host", &host)])) }
                p class="ds-ie-url" { (url) }
                div class="ds-row" {
                    button type="button" class="ds-btn7" data-do=(at.act(Msg::Outside(url.clone()))) {
                        (t.s("ie-ext-open", "Open in a new browser tab"))
                    }
                    @if self.cursor > 0 {
                        button type="button" class="ds-btn7" data-do=(at.act(Msg::Step(-1))) { (t.s("ie-ext-back", "Go back")) }
                    }
                }
            }
        }
    }
}

fn sandbox(t: T) -> Html {
    html! {
        article class="ds-ie-doc" data-key="sandbox" {
            h1 { (icon("shield", 28)) (t.s("ie-sandbox-title", "About the sandbox")) }
            p { (t.s("ie-sb-1", "Dunesday 7 is a pretend computer that lives entirely in this browser tab. Its files, settings and window positions are saved in this browser only (local storage, about 3 MB) and never leave it.")) }
            p { (t.s("ie-sb-2", "The logon screen accepts any password because there is nothing to protect: the password is thrown away the moment you press Enter. Your RMH Studios account picture and name are shown if you’re signed in to the site.")) }
            p { (t.s("ie-sb-3", "This browser can show built-in pages and pages on RMH Studios. Other websites are never loaded inside it — you can choose to open them in a real browser tab instead.")) }
            p { (t.s("ie-sb-4", "The only thing that talks to a server is the marathon itself: the Messenger assistant, and the optional cloud sync, calendar feed and Discord updates in Sync Center.")) }
        }
    }
}

fn error_page(t: T, heading: &str, text: &str) -> Html {
    html! {
        article class="ds-ie-doc" data-key="error" {
            h1 { (icon("info", 28)) (heading) }
            p { (text) }
            h2 { (t.s("ie-try", "What you can try:")) }
            ul {
                li { (t.s("ie-try-1", "Retype the address, for example /blog or rmhstudios.com/news.")) }
                li { (t.s("ie-try-2", "Use the Favorites bar above.")) }
            }
        }
    }
}

impl App for Ie {
    type Msg = Msg;

    fn open(ctx: &mut Ctx<Msg>) -> Self {
        let first = classify(&ctx.param("url").unwrap_or_else(|| HOME_URL.to_owned()), &field::origin());
        let mut this = Self {
            address: String::new(),
            history: vec![first],
            cursor: 0,
            loading: false,
            title: String::new(),
            reloads: 0,
            query: String::new(),
            looking: 0,
        };
        field::watch_fields();
        this.show();
        this.look(ctx);
        this.retitle(ctx);
        this
    }

    fn update(&mut self, msg: Msg, ctx: &mut Ctx<Msg>) {
        match msg {
            Msg::Go(to) => self.go(&to, ctx),
            Msg::Step(by) => {
                let to = self.cursor as i64 + by;
                if to >= 0 && (to as usize) < self.history.len() {
                    self.cursor = to as usize;
                    self.show();
                    self.look(ctx);
                }
            }
            Msg::Typed(address) => self.address = address,
            Msg::Submit => {
                let address = self.address.clone();
                self.go(&address, ctx);
            }
            Msg::Refresh => {
                if self.loading {
                    field::stop_frame(&format!("ds-ie-frame-{}", ctx.win));
                    self.loading = false;
                } else {
                    self.reloads += 1;
                    self.look(ctx);
                }
            }
            Msg::Look(looking) => {
                if looking != self.looking || !matches!(self.page().page, Page::Site(_)) {
                    return;
                }
                ctx.tick(250.0, Msg::Look(looking));
                match field::frame(&format!("ds-ie-frame-{}", ctx.win)) {
                    Frame::Waiting => return,
                    Frame::Loaded { path, title } => self.loaded(path, title, ctx),
                    Frame::Elsewhere if !self.loading => return,
                    Frame::Elsewhere => self.loading = false,
                }
            }
            Msg::Query(query) => self.query = query,
            Msg::Find => {
                let all = ctx.desk.book.state.all_titles();
                if let Some(first) = results(&all, &self.query).first() {
                    ctx.open(AppId::Properties, params(&[("title", &first.id)]));
                }
            }
            Msg::Properties(id) => ctx.open(AppId::Properties, params(&[("title", &id)])),
            Msg::Player => ctx.open(AppId::Player, Params::new()),
            Msg::Planner => ctx.open(AppId::Planner, Params::new()),
            Msg::Outside(url) => {
                // Only what `classify` let through as a web address.
                if self.page().page == Page::External && self.page().url == url {
                    ctx.sfx(Sfx::Swoosh);
                    field::open_tab(&url);
                }
            }
        }
        self.retitle(ctx);
    }

    fn view(&self, at: &At<Msg>) -> Html {
        let t = at.t;
        let page = self.page();
        let site = match &page.page {
            Page::Site(path) => Some(path),
            _ => None,
        };
        let secure = site.is_some() && page.url.starts_with("https:");
        let address = t.s("address", "Address");
        html! {
            div class="ds-ie" {
                div class="ds-ie-bar" {
                    div class="ds-ex-navbtns" {
                        button type="button" class="ds-ex-round ds-ie-back" disabled[self.cursor == 0]
                            aria-label=(t.s("back", "Back")) data-do=(at.act(Msg::Step(-1))) { (glyph(BACK, 18)) }
                        button type="button" class="ds-ex-round" disabled[self.cursor + 1 >= self.history.len()]
                            aria-label=(t.s("forward", "Forward")) data-do=(at.act(Msg::Step(1))) { (glyph(FORWARD, 16)) }
                    }
                    form class="ds-ie-address" data-submit=(at.act(Msg::Submit)) {
                        (icon(if matches!(page.page, Page::Site(_) | Page::Home | Page::Blank | Page::Sandbox) { "ie" } else { "warning" }, 16))
                        input value=(self.address) data-input=(at.act(Msg::Typed("$value".into()))) data-pick
                            spellcheck="false" autocomplete="off" inputmode="url" aria-label=(address);
                        @if secure {
                            span class="ds-ie-lock" title=(t.s("ie-secure", "Secure connection")) { (icon("lock", 14)) }
                        }
                        button type="button" class="ds-ie-refresh"
                            aria-label=(if self.loading { t.s("ie-stop", "Stop") } else { t.s("ie-refresh", "Refresh") })
                            data-do=(at.act(Msg::Refresh)) {
                            (glyph(if self.loading { CROSS } else { AGAIN }, 14))
                        }
                    }
                    button type="button" class="ds-ie-tool" aria-label=(t.s("ie-home", "Home"))
                        data-do=(at.act(Msg::Go(HOME_URL.to_owned()))) { (glyph(HOUSE, 16)) }
                }
                nav class="ds-ie-favs" aria-label=(t.s("ie-favorites", "Favorites bar")) {
                    svg class="ds-ie-favstar" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor"
                        stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true" { path d=(STAR) {} }
                    @for (name, url) in FAVORITES {
                        button type="button" data-do=(at.act(Msg::Go(url.to_owned()))) { (icon("ie", 14)) (name) }
                    }
                    button type="button" data-do=(at.act(Msg::Go("about:sandbox".to_owned()))) {
                        (icon("shield", 14))
                        (t.s("ie-sandbox-fav", "About this sandbox"))
                    }
                }
                div class={ (if site.is_some() { "ds-ie-page ds-ie-page--frame" } else { "ds-ie-page" }) } {
                    @match &page.page {
                        Page::Site(path) => {
                            // No `allow-top-navigation`: nothing in here can take over the real tab.
                            iframe id={ "ds-ie-frame-" (at.win.id) } data-key={ "f" (self.cursor) "-" (self.reloads) }
                                src=(path) title=(self.display(t)) referrerpolicy="same-origin"
                                sandbox="allow-scripts allow-same-origin allow-forms allow-popups allow-popups-to-escape-sandbox" {}
                            @if self.loading { span class="ds-ie-loading" data-key="loading" aria-hidden="true" {} }
                        }
                        Page::Home => (self.home(at)),
                        Page::Sandbox => (sandbox(t)),
                        Page::External => (self.external(at)),
                        Page::Inside => (error_page(
                            t,
                            t.s("ie-self-heading", "You’re already here"),
                            t.s("ie-self-text", "Dunesday 7 can’t be opened inside Dunesday 7 — it would be computers all the way down. Try another page on RMH Studios."),
                        )),
                        Page::Invalid => (error_page(
                            t,
                            t.s("ie-cannot-display", "Internet Explorer cannot display the webpage"),
                            t.s("ie-invalid-text", "This sandboxed browser only opens web addresses (http:// and https://) and its own about: pages. Check the address and try again."),
                        )),
                        Page::Blank => {}
                    }
                }
                div class="ds-ie-status" aria-live="polite" {
                    span {
                        @if self.loading {
                            (t.with("ie-loading", "Waiting for {{url}}…", &[("url", &page.url)]))
                        } @else {
                            (t.s("ie-done", "Done"))
                        }
                    }
                    span class="ds-ie-zone" {
                        (icon("shield", 14))
                        @if site.is_some() {
                            (t.s("ie-zone-site", "Internet | Protected Mode: On"))
                        } @else {
                            (t.s("ie-zone-local", "Computer | Protected Mode: On"))
                        }
                    }
                }
            }
        }
    }
}
